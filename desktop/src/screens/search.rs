use gpui_base::input::InputState;
use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::{Dialog, Page, Section, SomeApp},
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

pub fn page(app: &SomeApp, ui: &Ui, window: &mut Window, cx: &mut App) -> Div {
    if app.searching && !ui.wide {
        return search_view(app, ui, cx);
    }
    // A wide window has the search in its own bar.
    let bar = (!ui.wide).then(|| {
        row()
            .w_full()
            .px(rem(ui.inset()))
            .pt(rem(ITEM_GAP))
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
            )
    });
    let Some(query) = &app.query else {
        return column()
            .size_full()
            .children(bar)
            .child(row().flex_1().w_full().px(rem(ui.inset())).child(empty_state(
                ShapeKind::SoftBurst,
                "search",
                "Nothing here yet",
                "Search for videos, channels, and playlists on YouTube, and for songs on YouTube Music.",
            )));
    };
    let results = match app.section {
        Section::Video => video_results(app, ui),
        Section::Music => music_results(app, ui),
    };
    let title = format!("“{query}”");
    let switcher = section_switcher(ui, app.section, window, cx);
    under_bar(
        column()
            .w_full()
            .children(bar)
            .child(page_bar(ui, title, Some(switcher), None)),
        scroll_page(ui, results_key(app), FULL_WIDTH, 0., results),
    )
}

fn search_icon() -> impl IntoElement {
    glyph(icon("search"), 24., ColorRole::ON_SURFACE_VARIANT)
}

fn clear_button(ui: &Ui) -> IconButton {
    IconButton::new("clear-search", icon("close"), "Clear")
        .on_click(ui.act(|app, window, cx| app.clear_search(window, cx)))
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

/// What is searched for already, and suggestions for what is typed.
fn searches(app: &SomeApp, ui: &Ui, cx: &App) -> Div {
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
    segments(searches.len(), |index, corners| {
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
    })
}

/// The open search on a phone's layout.
fn search_view(app: &SomeApp, ui: &Ui, cx: &App) -> Div {
    let back = IconButton::new("close-search", icon("arrow_back"), "Back")
        .on_click(ui.act(|app, window, cx| app.close_search(window, cx)));
    let end = if app.search.read(cx).value().is_empty() {
        recognize_button(ui).into_any_element()
    } else {
        clear_button(ui).into_any_element()
    };
    column()
        .size_full()
        .bg(color(ColorRole::SURFACE_CONTAINER_HIGH))
        .child(
            div()
                .px(rem(ui.inset()))
                .py(rem(ITEM_GAP))
                .border_b_1()
                .border_color(color(ColorRole::OUTLINE))
                .child(search_field(&app.search, back, Some(end))),
        )
        .child(div().flex_1().min_h_0().child(scroll_page(
            ui,
            "searches",
            LIST_MAX_WIDTH,
            16.,
            column().child(searches(app, ui, cx)),
        )))
}

fn recognize_button(ui: &Ui) -> IconButton {
    IconButton::new("recognize", icon("graphic_eq"), "Identify music")
        .on_click(ui.act(|app, _, _| app.ask(Dialog::Recognition)))
}

/// The search in a wide window's own bar, `width` dp wide. While it is open the past searches
/// and suggestions lie under it.
pub fn bar(app: &SomeApp, ui: &Ui, width: f32, cx: &App) -> Div {
    const LIST_MIN_WIDTH: f32 = 360.;
    let clear =
        (!app.search.read(cx).value().is_empty()).then(|| clear_button(ui).into_any_element());
    let shut = ui.on(|app, event: &MouseDownEvent, window, cx| {
        // The field over it is a part of the open search.
        if f32::from(event.position.y) > TOP_BAR {
            app.close_search(window, cx);
        }
    });
    // Wider than a narrow window's field, which would cut the searches short.
    let list_width = width.max(LIST_MIN_WIDTH);
    let list = app.searching.then(|| {
        deferred(
            div()
                .absolute()
                .top(rem(48.))
                .left(rem((width - list_width) / 2.))
                .w(rem(list_width))
                .occlude()
                .max_h(rem(ui.height - TOP_BAR))
                .overflow_hidden()
                .p(rem(ITEM_GAP))
                .rounded(rem(CONTAINER_CORNER))
                .shadow_lg()
                .bg(color(ColorRole::SURFACE_CONTAINER_HIGH))
                .on_mouse_down_out(shut)
                .child(searches(app, ui, cx)),
        )
        .with_priority(1)
    });
    row()
        .gap(rem(4.))
        .child(
            title_bar_control(div())
                .relative()
                .w(rem(width))
                .child(
                    search_field(&app.search, search_icon(), clear)
                        .density(SearchFieldDensity::Dense),
                )
                .children(list),
        )
        .child(title_bar_control(div()).child(tip(
            recognize_button(ui),
            "recognize",
            "Identify music",
        )))
}

fn video_results(app: &SomeApp, ui: &Ui) -> Div {
    let filter = app.picked("video-results").unwrap_or(0);
    let channel = |index: usize| channel_card(app, ui, index);
    let playlist = |index: usize| {
        playlist_card(
            ui,
            Item::new("found-playlist", index, Kind::Videos).of(Select::Saved, 12),
            Face::Art,
            12 + 5 * index,
            CardText::new(
                sample::collection(index),
                format!("Playlist · {}", sample::channel(index)),
            ),
            Page::VideoPlaylist(index),
        )
    };
    let grid = |list: &'static str, min: f32, count: usize, draw: &dyn Fn(usize) -> Div| {
        cover_card_grid(ui, list, min, count, draw)
    };
    column()
        .w_full()
        .gap(rem(16.))
        .child(chips(ui, "video-results", Some(filter), &VIDEO_FILTERS))
        .child(match filter {
            1 => video_grid(ui, "found-videos", 18),
            2 => column()
                .w_full()
                .gap(rem(ITEM_GAP))
                .children((0..12).map(channel)),
            3 => grid(
                "found-playlist",
                two_at_least(ui, VIDEO_CARD_MIN),
                12,
                &playlist,
            ),
            // The channel of that name first, and then the rest in one grid.
            _ => column()
                .w_full()
                .gap(rem(if ui.wide { GROUP_GAP } else { ITEM_GAP }))
                .child(channel(0))
                .child(grid("found", VIDEO_CARD_MIN, 18, &|index| match index {
                    3 | 8 | 13 => playlist(index),
                    _ => video_card(ui, Item::new("found", index, Kind::Video), false),
                })),
        })
}

/// A found channel, across the page.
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
        .on_click(ui.act(move |app, _, _| app.toggle(switch)));
    let name = row()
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
        ));
    let quiet = |words| line(TypeRole::BodyMedium, ColorRole::ON_SURFACE_VARIANT, words);
    row()
        .relative()
        .w_full()
        .p(rem(16.))
        .gap(rem(ROW_LEADING_GAP))
        .rounded(rem(CONTAINER_CORNER))
        .bg(color(ColorRole::SURFACE_CONTAINER))
        .child(tap(
            ("found-channel", index),
            sample::channel(index),
            all(CONTAINER_CORNER),
            ui.open(Page::Channel(index)),
        ))
        .child(avatar(index, 64.))
        .child(
            column()
                .flex_1()
                .min_w_0()
                .child(name)
                .child(quiet("1.2M subscribers"))
                .when(ui.width >= MEDIUM, |words| {
                    words.child(quiet(
                        "An example channel description, which says in a sentence what it is about.",
                    ))
                }),
        )
        .child(actions().child(subscribe))
}

fn music_results(app: &SomeApp, ui: &Ui) -> Div {
    const GROUP: &str = "music-results";
    let filter = app.picked(GROUP).unwrap_or(0);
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
        5 => card_grid(ui, "found-artist", 128., 24, |index, side| {
            row().justify_center().child(artist_tile(
                ui,
                "found-artist",
                index,
                side,
                Page::Artist(index),
            ))
        }),
        6 => collections("found-podcast", 4),
        _ => column()
            .w_full()
            .gap(rem(GROUP_GAP))
            .child(best_results(ui, show("more-songs", 1)))
            .child(titled(
                "Albums",
                Some(show("more-albums", 3)),
                collection_shelf(ui, "result-albums", 2),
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
    column()
        .w_full()
        .gap(rem(16.))
        .child(chips(ui, GROUP, Some(filter), &MUSIC_FILTERS))
        .child(results)
}

/// The best match, and the songs beside it or under it.
fn best_results(ui: &Ui, all_songs: AnyElement) -> Div {
    /// The width from which they lie beside each other.
    const BESIDE: f32 = 760.;
    const TOP: f32 = 320.;
    let item = Item::new("top-result", 1, Kind::Song);
    let details = format!("Song • {}", sample::artist(1));
    let two = ui.content() >= BESIDE;
    let list = if two {
        ui.sized(ui.width - TOP - 24., ui.height)
    } else {
        ui.clone()
    };
    let songs = titled(
        "Songs",
        Some(all_songs),
        segments(5, |index, corners| {
            song_row(
                &list,
                Item::new("result-song", index + 1, Kind::Song),
                corners,
            )
        }),
    );
    if !two {
        let top = Row::new(item.id(), sample::song(1), avatar(1, 80.))
            .title_role(TypeRole::TitleLarge)
            .details(details)
            .on_click(ui.press(item, move |app, cx| app.play_song(item, cx)))
            .child(item_menu(ui, item));
        return column()
            .w_full()
            .gap(rem(GROUP_GAP))
            .child(titled("Top result", None, top))
            .child(songs);
    }
    let top = column()
        .relative()
        .w_full()
        // As high as the songs beside it.
        .h(rem(5. * (DENSE_COVER + 12.) + 4. * SEGMENT_GAP))
        .justify_between()
        .p(rem(20.))
        .rounded(rem(CONTAINER_CORNER))
        .bg(color(ColorRole::SURFACE_CONTAINER))
        .child(tap(
            item.id(),
            sample::song(1),
            all(CONTAINER_CORNER),
            ui.press(item, move |app, cx| app.play_song(item, cx)),
        ))
        .child(avatar(1, 128.))
        .child(
            column()
                .w_full()
                .child(line(
                    TypeRole::HeadlineSmall,
                    ColorRole::ON_SURFACE,
                    sample::song(1),
                ))
                .child(line(
                    TypeRole::BodyMedium,
                    ColorRole::ON_SURFACE_VARIANT,
                    details,
                )),
        )
        .child(item_menu(ui, item));
    row()
        .w_full()
        .items_start()
        .gap(rem(24.))
        .child(titled("Top result", None, top).w(rem(TOP)).flex_shrink_0())
        .child(songs.flex_1().min_w_0())
}
