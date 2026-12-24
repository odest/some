use gpui_base::input::InputState;
use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;
use some_core::{music, youtube::Search};

use crate::{
    app::{Section, SomeApp},
    dimens::*,
    feeds::Feed,
    media::{Items, Kind, Media, artists},
    source::{Query, Shelf},
    ui::*,
    words,
};

const VIDEO_FILTERS: [TextFn; 4] = [
    texts::search_all,
    texts::videos,
    texts::channels,
    texts::playlists,
];
/// What the filters of music after "All" are for.
const MUSIC_KINDS: [music::Search; 6] = [
    music::Search::Songs,
    music::Search::Videos,
    music::Search::Albums,
    music::Search::Playlists,
    music::Search::Artists,
    music::Search::Podcasts,
];

/// The keys of the results' filters: of videos, and of music.
pub const FILTERS: [&str; 2] = ["video-filters", "music-filters"];

/// The keys of the results' scroll positions, in the same order.
pub const RESULTS: [&str; 2] = ["video-results", "music-results"];

const BLANK: Blank = Blank {
    failed: texts::search_error,
    empty: (
        "search_off",
        texts::search_no_results,
        texts::search_no_results_message,
    ),
};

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
        let clear = app.query.is_some().then(|| clear_button(ui));
        row()
            .w_full()
            .px(rem(ui.inset()))
            .pt(rem(ITEM_GAP))
            .gap(rem(ITEM_GAP))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(search_field(&app.search, search_icon(), clear)),
            )
            .child(recognize_button(ui, |button| {
                button
                    .variant(IconButtonVariant::Tonal)
                    .button_size(ButtonSize::Medium)
            }))
    });
    let Some(query) = &app.query else {
        return column().size_full().children(bar).child(
            row()
                .flex_1()
                .w_full()
                .px(rem(ui.inset()))
                .child(empty_state(
                    ShapeKind::SoftBurst,
                    "search",
                    texts::empty_title(),
                    texts::search_start(),
                )),
        );
    };
    let results = match app.section {
        Section::Video => video_results(app, ui, query),
        Section::Music => music_results(app, ui, query),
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

fn clear_button(ui: &Ui) -> MaterialTooltip {
    let clear = IconButton::new("clear-search", icon("close"), texts::clear())
        .on_click(ui.act(|app, window, cx| app.clear_search(window, cx)));
    tip(clear, "clear-search", texts::clear())
}

/// Opens the dialog that listens for the music in the room, with a button in this `style`.
fn recognize_button(ui: &Ui, style: impl FnOnce(IconButton) -> IconButton) -> MaterialTooltip {
    let wide = ui.wide;
    let button = IconButton::new("recognize", icon("graphic_eq"), texts::recognition_button())
        .on_click(ui.act(move |app, window, cx| {
            // The past searches would lie over the dialog.
            if wide && app.searching {
                app.close_search(window, cx);
            }
            app.recognize(cx);
        }));
    let button = div()
        .debug_selector(|| "recognize".into())
        .child(style(button));
    tip(button, "recognize", texts::recognition_button())
}

pub fn search_field(
    state: &Entity<InputState>,
    leading: impl IntoElement,
    trailing: Option<MaterialTooltip>,
) -> SearchField {
    let field = SearchField::new(state).leading(leading);
    match trailing {
        Some(trailing) => field.trailing(trailing),
        None => field,
    }
}

/// What is searched for already, and suggestions for what is typed, unless there is neither.
fn searches(app: &SomeApp, ui: &Ui, cx: &App) -> Option<Div> {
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
    if searches.is_empty() {
        return None;
    }
    Some(segments(searches.len(), |index, corners| {
        let search = searches[index].clone();
        let is_past = index < old;
        let fill = search.clone();
        let button = if is_past {
            let (id, label) = (("forget", index), texts::search_remove_from_history());
            let forget = IconButton::new(id, icon("close"), label)
                .on_click(ui.act(move |app, _, _| app.forget_search(&fill)));
            tip(forget, id, label)
        } else {
            let (id, label) = (("fill", index), texts::search_fill());
            let edit = IconButton::new(id, icon("north_west"), label).on_click(ui.act(
                move |app, window, cx| {
                    app.search
                        .update(cx, |search, cx| search.set_value(fill.clone(), window, cx));
                    app.suggest(cx);
                },
            ));
            tip(edit, id, label)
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
    }))
}

/// The open search on a phone's layout.
fn search_view(app: &SomeApp, ui: &Ui, cx: &App) -> Div {
    let back = IconButton::new("close-search", icon("arrow_back"), texts::back())
        .on_click(ui.act(|app, window, cx| app.close_search(window, cx)));
    let back = tip(back, "close-search", texts::back());
    let end = if app.search.read(cx).value().is_empty() {
        recognize_button(ui, |button| button)
    } else {
        clear_button(ui)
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
            column().children(searches(app, ui, cx)),
        )))
}

/// The search in a wide window's own bar, `width` dp wide. While it is open the past searches
/// and suggestions lie under it, if there are any.
pub fn bar(app: &SomeApp, ui: &Ui, width: f32, cx: &App) -> Div {
    const LIST_MIN_WIDTH: f32 = 360.;
    let clear = (!app.search.read(cx).value().is_empty()).then(|| clear_button(ui));
    let shut = || {
        ui.on(|app, event: &MouseDownEvent, window, cx| {
            // The field over it is a part of the open search.
            if f32::from(event.position.y) > TOP_BAR {
                app.close_search(window, cx);
            }
        })
    };
    // Wider than a narrow window's field, which would cut the searches short.
    let list_width = width.max(LIST_MIN_WIDTH);
    let found = app.searching.then(|| searches(app, ui, cx)).flatten();
    let alone = app.searching && found.is_none();
    let list = found.map(|found| {
        deferred(
            div()
                .absolute()
                .top(rem(48.))
                .left(rem((width - list_width) / 2.))
                .w(rem(list_width))
                .occlude()
                .id("searches")
                .debug_selector(|| "searches".into())
                .max_h(rem(ui.height - TOP_BAR))
                .overflow_y_scroll()
                .p(rem(ITEM_GAP))
                .rounded(rem(CONTAINER_CORNER))
                .shadow_lg()
                .bg(color(ColorRole::SURFACE_CONTAINER_HIGH))
                .on_mouse_down_out(shut())
                .child(found),
        )
        .with_priority(1)
    });
    let field = title_bar_control(div())
        .relative()
        .w(rem(width))
        // With a list a press on that would be one beside the bar.
        .when(alone, |bar| bar.on_mouse_down_out(shut()))
        .child(search_field(&app.search, search_icon(), clear).density(SearchFieldDensity::Dense))
        .children(list);
    row()
        .gap(rem(4.))
        .child(field)
        .child(title_bar_control(div()).child(recognize_button(ui, |button| button)))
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
        .child(chips(
            ui,
            FILTERS[0],
            Some(filter),
            VIDEO_FILTERS.map(|filter| filter()),
        ))
        .child(feed(ui, &query, &found, &BLANK, |found| match filter {
            1 => video_grid(ui, "found-videos", found),
            2 => channel_cards(app, ui, found),
            3 => {
                let min = two_at_least(ui, VIDEO_CARD_MIN);
                cover_card_grid(ui, "found-playlist", min, 0..found.len(), |index| {
                    let item = Item::new("found-playlist", index, found);
                    playlist_card(ui, &item.of(Select::Lists))
                })
            }
            _ => everything(app, ui, found),
        }))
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
    let item = Item::new(list, index, found);
    let Media::Channel(channel) = item.media() else {
        return div();
    };
    let subscribed = app.subscriptions.holds(&channel.id);
    let (variant, label) = if subscribed {
        (ButtonVariant::Tonal, texts::subscriptions_unsubscribe())
    } else {
        (ButtonVariant::Filled, texts::channel_subscribe())
    };
    let itself = channel.clone();
    let subscribe = material_button(("subscribe", index), variant)
        .child(label)
        .on_click(ui.act(move |app, _, cx| {
            if subscribed {
                app.unsubscribe(&[Media::Channel(itself.clone())], cx);
            } else {
                app.subscribe(&itself, cx);
            }
        }));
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

fn music_results(app: &SomeApp, ui: &Ui, words: &str) -> Div {
    let filter = app.picked(FILTERS[1]).unwrap_or(0);
    let labels: Vec<&str> = [texts::search_all()]
        .into_iter()
        .chain(MUSIC_KINDS.map(words::kind))
        .collect();
    let kind = filter.checked_sub(1).map(|index| MUSIC_KINDS[index]);
    let query = match kind {
        Some(kind) => Query::Music(words.to_owned(), kind),
        None => Query::AllMusic(words.to_owned()),
    };
    let found = app.feeds.get(&query);
    column()
        .w_full()
        .gap(rem(16.))
        .child(chips(ui, FILTERS[1], Some(filter), labels))
        .child(feed(ui, &query, &found, &BLANK, |items| match kind {
            Some(kind) => music_of(ui, kind, items),
            None => all_music(ui, &found),
        }))
}

/// All that was found of one `kind`.
fn music_of(ui: &Ui, kind: music::Search, found: &Items) -> Div {
    use music::Search;
    let covers = |list: &'static str| {
        card_grid(ui, list, COLLECTION_GRID_MIN, found.len(), |index, _| {
            collection_tile(ui, &Item::new(list, index, found))
        })
    };
    match kind {
        Search::Songs => song_rows(ui, "found-song", found, Select::Songs, &Then::Radio),
        Search::Videos => video_grid(ui, "found-music-video", found),
        Search::Albums => covers("found-album"),
        Search::Playlists => covers("found-list"),
        Search::Podcasts => covers("found-podcast"),
        Search::Artists => card_grid(ui, "found-artist", 128., found.len(), |index, side| {
            let item = Item::new("found-artist", index, found);
            row().justify_center().child(artist_tile(ui, &item, side))
        }),
    }
}

/// The best match with the songs, and a shelf of each other kind.
fn all_music(ui: &Ui, found: &Feed) -> Div {
    const KEYS: [&str; 6] = [
        "result-songs",
        "result-videos",
        "result-albums",
        "result-playlists",
        "result-artists",
        "result-podcasts",
    ];
    let show = |filter: usize| {
        let id = ("more-music", filter);
        show_all(id, ui.act(move |app, _, _| app.pick(FILTERS[1], filter)))
    };
    let is_songs = |shelf: &&Shelf| shelf.title == words::kind(music::Search::Songs);
    let songs = found.shelves.iter().find(is_songs);
    let others = found.shelves.iter().filter(|shelf| !is_songs(shelf));
    column()
        .w_full()
        .gap(rem(GROUP_GAP))
        .child(best_results(
            ui,
            &found.items,
            songs.map(|shelf| &shelf.items),
            show(1),
        ))
        .children(others.filter_map(|shelf| {
            let kind = MUSIC_KINDS
                .iter()
                .position(|kind| words::kind(*kind) == shelf.title)?;
            let (key, items) = (KEYS[kind], &shelf.items);
            let tiles = music_shelf(ui, key, items, &Then::Radio);
            Some(titled(shelf.title.clone(), Some(show(kind + 1)), tiles))
        }))
}

/// What the best match is, and what YouTube Music says about it.
fn about_best(media: &Media) -> String {
    let (kind, details) = match media {
        Media::Song(song) => (texts::song(), Some(artists(song).to_string())),
        Media::Video(video) => (texts::video(), video.channel.clone()),
        Media::Artist(artist) => (texts::artist(), artist.details.clone()),
        Media::Videos(podcast) => (texts::podcast(), podcast.channel.clone()),
        // It says itself whether it is an album or a playlist.
        Media::Music(collection) => return collection.details.clone().unwrap_or_default(),
        _ => return String::new(),
    };
    let parts: Vec<&str> = [Some(kind), details.as_deref()]
        .into_iter()
        .flatten()
        .collect();
    parts.join(" • ")
}

/// The best match, and the songs beside it or under it.
fn best_results(ui: &Ui, best: &Items, songs: Option<&Items>, all_songs: AnyElement) -> Div {
    /// The width from which they lie beside each other.
    const BESIDE: f32 = 760.;
    const TOP: f32 = 320.;
    const SONGS: usize = 5;
    let two = ui.content() >= BESIDE && !best.is_empty();
    let list = if two {
        ui.sized(ui.width - TOP - 24., ui.height)
    } else {
        ui.clone()
    };
    let beside = songs.map(|songs| {
        let rows = segments(songs.len().min(SONGS), |index, corners| {
            song_row(&list, &Item::new("result-song", index, songs), corners)
        });
        titled(texts::songs(), Some(all_songs), rows)
    });
    let Some(media) = best.first() else {
        return div().children(beside);
    };
    let item = Item::new("top-result", 0, best);
    let details = about_best(media);
    if !two || beside.is_none() {
        let top = Row::new(item.id(), media.title(), song_cover(ui, &item, 80.))
            .title_role(TypeRole::TitleLarge)
            .details(details)
            .on_click(ui.press(&item))
            .child(item_menu(ui, &item));
        return column()
            .w_full()
            .gap(rem(GROUP_GAP))
            .child(titled(texts::search_top_result(), None, top))
            .children(beside);
    }
    let top = column()
        .relative()
        .w_full()
        // As high as the songs beside it.
        .h(rem(
            SONGS as f32 * (DENSE_COVER + 12.) + (SONGS - 1) as f32 * SEGMENT_GAP
        ))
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
        .child(song_cover(ui, &item, 128.))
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
        .child(
            titled(texts::search_top_result(), None, top)
                .w(rem(TOP))
                .flex_shrink_0(),
        )
        .children(beside.map(|beside| beside.flex_1().min_w_0()))
}
