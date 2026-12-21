use gpui_base::input::InputState;
use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::{Dialog, Page, Player, Section, SomeApp},
    dimens::*,
    sample,
    ui::*,
};

const VIDEO_FILTERS: [&str; 4] = ["All", "Videos", "Channels", "Playlists"];
const MUSIC_FILTERS: [&str; 7] = [
    "All",
    "Songs",
    "Videos",
    "Albums",
    "Playlists",
    "Artists",
    "Podcasts",
];
const PAST: [&str; 5] = [
    "example search",
    "another search",
    "example artist",
    "a longer example search",
    "song title",
];

/// The keys of the results' scroll positions: of videos, and of music.
pub const RESULTS: [&str; 2] = ["search-video", "search-music"];

pub fn results_key(app: &SomeApp) -> &'static str {
    match app.section {
        Section::Video => RESULTS[0],
        Section::Music => RESULTS[1],
    }
}

pub fn page(app: &SomeApp, ui: &Ui, _: &mut Window, cx: &mut App) -> Div {
    if app.searching {
        return search_view(app, ui, cx);
    }
    let bar = row()
        .w_full()
        .gap(rem(ITEM_GAP))
        .child(
            div().flex_1().min_w_0().child(search_field(
                &app.search,
                search_icon(),
                app.query
                    .is_some()
                    .then(|| clear_button(ui).into_any_element()),
            )),
        )
        .child(
            IconButton::new("recognize", icon("graphic_eq"), "Identify music")
                .variant(IconButtonVariant::Tonal)
                .button_size(ButtonSize::Medium)
                .on_click(ui.act(|app, _, _| app.ask(Dialog::Recognition))),
        );
    if app.query.is_none() {
        return column()
            .size_full()
            .p(rem(ui.inset()))
            .pt(rem(16.))
            .child(bar)
            .child(row().flex_1().w_full().pb(rem(SWITCHER_AREA)).child(empty_state(
                ShapeKind::SoftBurst,
                "search",
                "Nothing here yet",
                "Search for videos, channels, and playlists on YouTube, and for songs on YouTube Music.",
            )));
    }
    let content = column()
        .gap(rem(16.))
        .child(bar)
        // The section switcher's place, which floats over the page.
        .child(div().h(rem(52.)).flex_shrink_0())
        .child(match app.section {
            Section::Video => video_results(app, ui),
            Section::Music => music_results(app, ui),
        });
    scroll_page(ui, results_key(app), FULL_WIDTH, 16., content)
}

fn search_icon() -> impl IntoElement {
    glyph(icon("search"), 24., ColorRole::ON_SURFACE_VARIANT)
}

fn clear_button(ui: &Ui) -> IconButton {
    IconButton::new("clear-search", icon("close"), "Clear")
        .on_click(ui.act(|app, window, cx| app.search_for("", window, cx)))
}

pub fn search_field(
    state: &Entity<InputState>,
    leading: impl IntoElement,
    trailing: Option<AnyElement>,
) -> SearchField {
    let field = SearchField::new(state).leading(leading);
    match trailing {
        Some(trailing) => field.trailing(trailing),
        None => field,
    }
}

/// The open search: the past searches, and suggestions for what is typed.
fn search_view(app: &SomeApp, ui: &Ui, cx: &App) -> Div {
    let typed = app.search.read(cx).value();
    let past: Vec<SharedString> = PAST
        .iter()
        .filter(|past| past.starts_with(&typed.to_lowercase()))
        .map(|past| SharedString::from(*past))
        .collect();
    let suggested: Vec<SharedString> = if typed.is_empty() {
        vec![]
    } else {
        ["", " example", " live", " playlist", " remix"]
            .iter()
            .map(|end| format!("{typed}{end}").into())
            .collect()
    };
    let old = past.len();
    let searches: Vec<SharedString> = past.into_iter().chain(suggested).collect();
    let close = |app: &mut SomeApp, window: &mut Window, cx: &mut Context<SomeApp>| {
        let query = app.query.clone().unwrap_or_default();
        app.search_for(query, window, cx);
    };
    let back = IconButton::new("close-search", icon("arrow_back"), "Back").on_click(ui.act(close));
    let end = if typed.is_empty() {
        IconButton::new("recognize", icon("graphic_eq"), "Identify music")
            .on_click(ui.act(|app, _, _| app.ask(Dialog::Recognition)))
    } else {
        IconButton::new("clear-typed", icon("close"), "Clear").on_click(ui.act(
            |app, window, cx| {
                app.search
                    .update(cx, |search, cx| search.set_value("", window, cx))
            },
        ))
    };
    let rows = segments(searches.len(), |index, corners| {
        let search = searches[index].clone();
        let is_past = index < old;
        let fill = search.clone();
        let button = if is_past {
            IconButton::new(("forget", index), icon("close"), "Remove from history")
                .on_click(ui.act(|app, _, cx| app.say("Removed from history", cx)))
        } else {
            IconButton::new(("fill", index), icon("north_west"), "Edit search").on_click(ui.act(
                move |app, window, cx| {
                    app.search
                        .update(cx, |search, cx| search.set_value(fill.clone(), window, cx))
                },
            ))
        };
        icon_row(
            ("search", index),
            if is_past { "history" } else { "search" },
            search.clone(),
        )
        .title_role(TypeRole::BodyLarge)
        .corners(corners)
        .trailing(button)
        .on_click(ui.act(move |app, window, cx| app.search_for(search.clone(), window, cx)))
    });
    let escape = ui.on(move |app, event: &KeyDownEvent, window, cx| {
        if event.keystroke.key == "escape" {
            close(app, window, cx);
            cx.stop_propagation();
        }
    });
    column()
        .size_full()
        .bg(color(ColorRole::SURFACE_CONTAINER_HIGH))
        .capture_key_down(escape)
        .child(
            div()
                .px(rem(ui.inset()))
                .py(rem(ITEM_GAP))
                .border_b_1()
                .border_color(color(ColorRole::OUTLINE))
                .child(search_field(
                    &app.search,
                    back,
                    Some(end.into_any_element()),
                )),
        )
        .child(div().flex_1().min_h_0().child(scroll_page(
            ui,
            "searches",
            LIST_MAX_WIDTH,
            16.,
            column().child(rows),
        )))
}

fn video_results(app: &SomeApp, ui: &Ui) -> Div {
    let filter = app.picked("video-results").unwrap_or(0);
    let channel = |index: usize| channel_card(app, ui, index);
    let playlist = |index: usize, columns: usize| {
        playlist_card(
            ui,
            Item::new("found-playlist", index, Kind::Videos).of(Select::Saved, 12),
            columns,
            Face::Art,
            12 + 5 * index,
            CardText::new(
                sample::collection(index),
                format!("Playlist · {}", sample::channel(index)),
            ),
            Page::VideoPlaylist(index),
        )
    };
    let grid = |list: &'static str, count: usize, draw: &dyn Fn(usize, usize) -> Div| {
        card_grid(ui, list, VIDEO_CARD_MIN, count, draw)
    };
    column()
        .w_full()
        .gap(rem(16.))
        .child(chips(ui, "video-results", Some(filter), &VIDEO_FILTERS))
        .child(match filter {
            1 => video_grid(ui, "found-videos", 18),
            2 => grid("found-channel", 12, &|index, _| channel(index)),
            3 => grid("found-playlist", 12, &playlist),
            // Every kind in one grid, in the order YouTube finds them.
            _ => grid("found", 18, &|index, columns| match index {
                0 => channel(index),
                4 | 9 | 14 => playlist(index, columns),
                _ => video_card(ui, Item::new("found", index, Kind::Video), columns, false),
            }),
        })
}

fn channel_card(app: &SomeApp, ui: &Ui, index: usize) -> Div {
    const SUBSCRIBED: [&str; 4] = ["sub-0", "sub-1", "sub-2", "sub-3"];
    let switch = SUBSCRIBED[index % SUBSCRIBED.len()];
    let (variant, label) = if app.is_on(switch) {
        (ButtonVariant::Tonal, "Unsubscribe")
    } else {
        (ButtonVariant::Filled, "Subscribe")
    };
    let subscribe = material_button(("subscribe", index), variant)
        .child(label)
        .w_full()
        .on_click(ui.act(move |app, _, _| app.toggle(switch)));
    column()
        .relative()
        .p(rem(16.))
        .gap(rem(12.))
        .rounded(rem(CONTAINER_CORNER))
        .bg(color(ColorRole::SURFACE_CONTAINER))
        .child(tap(
            ("found-channel", index),
            sample::channel(index),
            all(CONTAINER_CORNER),
            ui.open(Page::Channel(index)),
        ))
        .child(
            row()
                .gap(rem(ROW_LEADING_GAP))
                .child(avatar(index, 64.))
                .child(
                    column()
                        .flex_1()
                        .min_w_0()
                        .child(
                            row()
                                .gap(rem(4.))
                                .child(
                                    text(
                                        TypeRole::TitleMedium,
                                        ColorRole::ON_SURFACE,
                                        sample::channel(index),
                                    )
                                    .truncate(),
                                )
                                .child(glyph(
                                    filled("verified"),
                                    16.,
                                    ColorRole::ON_SURFACE_VARIANT,
                                )),
                        )
                        .child(line(
                            TypeRole::BodyMedium,
                            ColorRole::ON_SURFACE_VARIANT,
                            "1.2M subscribers",
                        )),
                ),
        )
        .child(
            text(
                TypeRole::BodyMedium,
                ColorRole::ON_SURFACE_VARIANT,
                "An example channel description. It says in a sentence or two what the channel is about, and is cut off after two lines.",
            )
            .line_clamp(2)
            .text_ellipsis(),
        )
        .child(div().flex_1())
        .child(actions().w_full().child(subscribe))
}

fn music_results(app: &SomeApp, page: &Ui) -> Div {
    const GROUP: &str = "music-results";
    let filter = app.picked(GROUP).unwrap_or(0);
    // All and Songs are lists, and the others grids as wide as the page.
    let ui = &if filter < 2 {
        page.column()
    } else {
        page.clone()
    };
    let show = |id: &'static str, filter: usize| {
        show_all(id, ui.act(move |app, _, _| app.pick(GROUP, filter)))
    };
    let collections = |list: &'static str, seed: usize| {
        card_grid(ui, list, COLLECTION_GRID_MIN, 24, |index, _| {
            collection_tile(ui, list, index, seed)
        })
    };
    let results = match filter {
        1 => song_rows(ui, "found-song", 24, Kind::Song, Select::Songs),
        2 => video_grid(ui, "found-music-video", 18),
        3 => collections("found-album", 2),
        4 => collections("found-list", 0),
        5 => {
            let columns = card_columns(ui.content(), 128.) as f32;
            let side = ((ui.content() + ITEM_GAP) / columns - ITEM_GAP).min(160.);
            card_grid(ui, "found-artist", 128., 24, |index, _| {
                row().justify_center().child(artist_tile(
                    ui,
                    "found-artist",
                    index,
                    side,
                    Page::Artist(index),
                ))
            })
        }
        6 => collections("found-podcast", 4),
        _ => column()
            .w_full()
            .gap(rem(GROUP_GAP))
            .child(titled("Top result", None, top_result(ui)))
            .child(titled(
                "Albums",
                Some(show("more-albums", 3)),
                collection_shelf(ui, "result-albums", 2),
            ))
            .child(titled(
                "Songs",
                Some(show("more-songs", 1)),
                segments(5, |index, corners| {
                    song_row(ui, Item::new("result-song", index + 1, Kind::Song), corners)
                }),
            ))
            .child(titled(
                "Videos",
                Some(show("more-videos", 2)),
                video_shelf(ui, "result-videos"),
            ))
            .child(titled(
                "Artists",
                Some(show("more-artists", 5)),
                artist_shelf(ui, "result-artists"),
            ))
            .child(titled(
                "Playlists",
                Some(show("more-playlists", 4)),
                collection_shelf(ui, "result-playlists", 0),
            ))
            .child(titled(
                "Podcasts",
                Some(show("more-podcasts", 6)),
                collection_shelf(ui, "result-podcasts", 4),
            )),
    };
    row().w_full().justify_center().items_start().child(
        column()
            .w(rem(ui.content()))
            .gap(rem(16.))
            .child(chips(ui, GROUP, Some(filter), &MUSIC_FILTERS))
            .child(results),
    )
}

/// The best match, larger than the songs under it.
fn top_result(ui: &Ui) -> Div {
    let item = Item::new("top-result", 1, Kind::Song);
    Row::new(item.id(), sample::song(1), avatar(1, 80.))
        .title_role(TypeRole::TitleLarge)
        .details(format!("Song • {}", sample::artist(1)))
        .on_click(ui.press(item, |app, cx| app.play(Player::Music, cx)))
        .child(item_menu(ui, item))
}
