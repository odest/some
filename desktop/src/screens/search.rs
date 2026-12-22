use gpui_base::input::InputState;
use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;
use some_core::youtube::Search;

use crate::{
    app::{Dialog, Section, SomeApp},
    dimens::*,
    media::{Items, Kind, Media, artists},
    sample,
    source::Query,
    ui::*,
    words,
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

/// The keys of the results' filters: of videos, and of music.
pub const FILTERS: [&str; 2] = ["video-filters", "music-filters"];

/// The keys of the results' scroll positions, in the same order.
pub const RESULTS: [&str; 2] = ["video-results", "music-results"];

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
        Section::Video => video_results(app, ui, query),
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
    let words = typed.trim().to_lowercase();
    let past: Vec<&String> = app
        .searches
        .iter()
        .filter(|past| past.to_lowercase().contains(&words))
        .collect();
    let suggested = app.suggestions.iter().filter(|suggestion| {
        let suggestion = suggestion.to_lowercase();
        !words.is_empty() && !past.iter().any(|past| past.to_lowercase() == suggestion)
    });
    let old = past.len();
    let searches: Vec<SharedString> = past
        .iter()
        .copied()
        .chain(suggested)
        .map(|search| search.clone().into())
        .collect();
    segments(searches.len(), |index, corners| {
        let search = searches[index].clone();
        let is_past = index < old;
        let fill = search.clone();
        let button = if is_past {
            IconButton::new(("forget", index), icon("close"), "Remove from history")
                .on_click(ui.act(move |app, _, _| app.forget_search(&fill)))
        } else {
            IconButton::new(("fill", index), icon("north_west"), "Edit search").on_click(ui.act(
                move |app, window, cx| {
                    app.search
                        .update(cx, |search, cx| search.set_value(fill.clone(), window, cx));
                    app.suggest(cx);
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
                .id("searches")
                .max_h(rem(ui.height - TOP_BAR))
                .overflow_y_scroll()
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

fn video_results(app: &SomeApp, ui: &Ui, words: &str) -> Div {
    const KINDS: [Search; 4] = [
        Search::All,
        Search::Videos,
        Search::Channels,
        Search::Playlists,
    ];
    let filter = app.picked(FILTERS[0]).unwrap_or(0);
    let query = Query::Videos(words.to_owned(), KINDS[filter]);
    let found = app.feeds.get(&query);
    column()
        .w_full()
        .gap(rem(16.))
        .child(chips(ui, FILTERS[0], Some(filter), &VIDEO_FILTERS))
        .child(feed(
            ui,
            &query,
            &found,
            "Couldn't search",
            |found| match filter {
                1 => video_grid(ui, "found-videos", found),
                2 => channel_cards(app, ui, found),
                3 => {
                    let min = two_at_least(ui, VIDEO_CARD_MIN);
                    cover_card_grid(ui, "found-playlist", min, 0..found.len(), |index| {
                        let item = Item::new("found-playlist", index, found);
                        playlist_card(ui, &item.of(Select::Saved))
                    })
                }
                _ => everything(app, ui, found),
            },
        ))
}

/// Channels across the page, one under the other.
fn channel_cards(app: &SomeApp, ui: &Ui, channels: &Items) -> Div {
    column().w_full().gap(rem(ITEM_GAP)).children(
        (0..channels.len()).map(|index| channel_card(app, ui, "found-channel", index, channels)),
    )
}

/// Everything that was found, in YouTube's order: channels across the page, and what is between
/// them in grids.
fn everything(app: &SomeApp, ui: &Ui, found: &Items) -> Div {
    let is_channel = |media: &Media| media.kind() == Kind::Channel;
    let mut groups = column()
        .w_full()
        .gap(rem(if ui.wide { GROUP_GAP } else { ITEM_GAP }));
    let mut start = 0;
    while start < found.len() {
        if is_channel(&found[start]) {
            groups = groups.child(channel_card(app, ui, "found", start, found));
            start += 1;
            continue;
        }
        let rest = &found[start..];
        let count = rest.iter().position(is_channel).unwrap_or(rest.len());
        groups = groups.child(cover_card_grid(
            ui,
            "found",
            VIDEO_CARD_MIN,
            start..start + count,
            |index| {
                let item = Item::new("found", index, found);
                match item.media() {
                    Media::Videos(_) => playlist_card(ui, &item),
                    _ => video_card(ui, &item, true),
                }
            },
        ));
        start += count;
    }
    groups
}

/// A found channel, across the page.
fn channel_card(app: &SomeApp, ui: &Ui, list: &'static str, index: usize, found: &Items) -> Div {
    const SUBSCRIBED: [&str; 4] = ["sub-0", "sub-1", "sub-2", "sub-3"];
    let item = Item::new(list, index, found);
    let Media::Channel(channel) = item.media() else {
        return div();
    };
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
                channel.name.clone(),
            )
            .truncate(),
        )
        .when(channel.verified, |name| {
            name.child(glyph(
                filled("verified"),
                16.,
                ColorRole::ON_SURFACE_VARIANT,
            ))
        });
    let quiet = |words: String| line(TypeRole::BodyMedium, ColorRole::ON_SURFACE_VARIANT, words);
    let about = channel.about.clone().filter(|_| ui.width >= MEDIUM);
    row()
        .relative()
        .w_full()
        .p(rem(16.))
        .gap(rem(ROW_LEADING_GAP))
        .rounded(rem(CONTAINER_CORNER))
        .bg(color(ColorRole::SURFACE_CONTAINER))
        .child(tap(
            item.id(),
            channel.name.clone(),
            all(CONTAINER_CORNER),
            ui.press(&item),
        ))
        .child(shaped(item.media(), 64.))
        .child(
            column()
                .flex_1()
                .min_w_0()
                .child(name)
                .children(channel.subscribers.map(words::subscribers).map(quiet))
                .children(about.map(quiet)),
        )
        .child(actions().child(subscribe))
}

fn music_results(app: &SomeApp, ui: &Ui) -> Div {
    const GROUP: &str = FILTERS[1];
    let filter = app.picked(GROUP).unwrap_or(0);
    let show = |id: &'static str, filter: usize| {
        show_all(id, ui.act(move |app, _, _| app.pick(GROUP, filter)))
    };
    let collections = |list: &'static str, seed: usize| {
        let found = sample::collections(seed, 24);
        card_grid(ui, list, COLLECTION_GRID_MIN, found.len(), |index, _| {
            collection_tile(ui, &Item::new(list, index, &found))
        })
    };
    let results = match filter {
        1 => song_rows(ui, "found-song", &sample::songs(24), Select::Songs),
        2 => video_grid(ui, "found-music-video", &sample::videos(18)),
        3 => collections("found-album", 2),
        4 => collections("found-list", 0),
        5 => {
            let found = sample::artists(24);
            card_grid(ui, "found-artist", 128., found.len(), |index, side| {
                let item = Item::new("found-artist", index, &found);
                row().justify_center().child(artist_tile(ui, &item, side))
            })
        }
        6 => collections("found-podcast", 4),
        _ => column()
            .w_full()
            .gap(rem(GROUP_GAP))
            .child(best_results(ui, show("more-songs", 1)))
            .child(titled(
                "Albums",
                Some(show("more-albums", 3)),
                collection_shelf(ui, "result-albums", &sample::collections(2, 12)),
            ))
            .child(titled(
                "Videos",
                Some(show("more-videos", 2)),
                video_shelf(ui, "result-videos", &sample::videos(8)),
            ))
            .child(titled(
                "Artists",
                Some(show("more-artists", 5)),
                artist_shelf(
                    ui,
                    "result-artists",
                    "result-artists",
                    128.,
                    &sample::artists(10),
                ),
            ))
            .child(titled(
                "Playlists",
                Some(show("more-playlists", 4)),
                collection_shelf(ui, "result-playlists", &sample::collections(0, 12)),
            ))
            .child(titled(
                "Podcasts",
                Some(show("more-podcasts", 6)),
                collection_shelf(ui, "result-podcasts", &sample::collections(4, 12)),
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
    let songs = sample::songs(6);
    let item = Item::new("top-result", 1, &songs);
    let media = item.media();
    let details = media.song().map(artists).unwrap_or_default();
    let details = format!("Song • {details}");
    let two = ui.content() >= BESIDE;
    let list = if two {
        ui.sized(ui.width - TOP - 24., ui.height)
    } else {
        ui.clone()
    };
    let beside = titled(
        "Songs",
        Some(all_songs),
        segments(5, |index, corners| {
            song_row(&list, &Item::new("result-song", index + 1, &songs), corners)
        }),
    );
    if !two {
        let top = Row::new(item.id(), media.title(), shaped(media, 80.))
            .title_role(TypeRole::TitleLarge)
            .details(details)
            .on_click(ui.press(&item))
            .child(item_menu(ui, &item));
        return column()
            .w_full()
            .gap(rem(GROUP_GAP))
            .child(titled("Top result", None, top))
            .child(beside);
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
            media.title(),
            all(CONTAINER_CORNER),
            ui.press(&item),
        ))
        .child(shaped(media, 128.))
        .child(
            column()
                .w_full()
                .child(line(
                    TypeRole::HeadlineSmall,
                    ColorRole::ON_SURFACE,
                    media.title(),
                ))
                .child(line(
                    TypeRole::BodyMedium,
                    ColorRole::ON_SURFACE_VARIANT,
                    details,
                )),
        )
        .child(item_menu(ui, &item));
    row()
        .w_full()
        .items_start()
        .gap(rem(24.))
        .child(titled("Top result", None, top).w(rem(TOP)).flex_shrink_0())
        .child(beside.flex_1().min_w_0())
}
