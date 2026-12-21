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
const PAST: [&str; 6] = [
    "example search",
    "another search",
    "example artist",
    "sample channel",
    "a longer example search",
    "song title",
];

pub fn page(app: &SomeApp, ui: &Ui, window: &mut Window, cx: &mut App) -> Div {
    let typed = !app.search.read(cx).value().is_empty() || app.is_on("search-results");
    let max = if typed { f32::MAX / 4. } else { LIST_MAX_WIDTH };
    let content = column()
        .gap(rem(GROUP_GAP))
        .child(bar(
            app,
            ui,
            typed,
            section_switcher(ui, app.section, window, cx),
        ))
        .child(if typed { results(app, ui) } else { history(ui) });
    let key = match app.section {
        Section::Video => "search-video",
        Section::Music => "search-music",
    };
    scroll_page(ui, key, max, 16., content)
}

/// The search field with the song recognition button, over the choice of what to search.
fn bar(app: &SomeApp, ui: &Ui, typed: bool, switcher: Div) -> Div {
    let field = row()
        .flex_1()
        .min_w_0()
        .max_w(rem(LIST_MAX_WIDTH))
        .gap(rem(ITEM_GAP))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(search_field(ui, &app.search, None, typed)),
        )
        .child(
            IconButton::new("recognize", icon("graphic_eq"), "Identify music")
                .variant(IconButtonVariant::Tonal)
                .button_size(ButtonSize::Medium)
                .on_click(ui.act(|app, _, _| app.ask(Dialog::Recognition))),
        );
    // One line where both fit, as on a desktop toolbar.
    if ui.width >= EXPANDED && typed {
        row()
            .w_full()
            .justify_between()
            .gap(rem(16.))
            .child(field)
            .child(switcher)
    } else {
        column()
            .w_full()
            .items_center()
            .gap(rem(16.))
            .child(row().w_full().justify_center().child(field))
            .child(switcher)
    }
}

/// A search bar, with `leading` in place of the search icon.
pub fn search_field(
    ui: &Ui,
    state: &Entity<InputState>,
    leading: Option<AnyElement>,
    typed: bool,
) -> SearchField {
    let field = SearchField::new(state).leading(leading.unwrap_or_else(|| {
        glyph(icon("search"), 24., ColorRole::ON_SURFACE_VARIANT).into_any_element()
    }));
    if !typed {
        return field;
    }
    let state = state.clone();
    field.trailing(
        IconButton::new("clear-search", icon("close"), "Clear").on_click(ui.act(
            move |app, window, cx| {
                state.update(cx, |state, cx| state.set_value("", window, cx));
                if app.is_on("search-results") {
                    app.toggle("search-results");
                }
            },
        )),
    )
}

fn history(ui: &Ui) -> Div {
    segments(PAST.len(), 1, |index, corners| {
        let search = PAST[index];
        icon_row(("past", index), "history", search)
            .corners(corners)
            .trailing(
                row()
                    .child(
                        IconButton::new(("forget", index), icon("close"), "Remove from history")
                            .on_click(ui.act(|app, _, cx| app.say("Removed from history", cx))),
                    )
                    .child(
                        IconButton::new(("fill", index), icon("north_west"), "Edit search")
                            .on_click(ui.act(move |app, window, cx| {
                                app.search
                                    .update(cx, |state, cx| state.set_value(search, window, cx))
                            })),
                    ),
            )
            .on_click(ui.act(move |app, window, cx| {
                app.search
                    .update(cx, |state, cx| state.set_value(search, window, cx))
            }))
    })
}

fn results(app: &SomeApp, ui: &Ui) -> Div {
    match app.section {
        Section::Video => video_results(app, ui),
        Section::Music => music_results(app, ui),
    }
}

fn video_results(app: &SomeApp, ui: &Ui) -> Div {
    let filter = app.picked("video-results").unwrap_or(0);
    let channels = |count: usize| {
        let columns = card_columns(ui.content(), 440.);
        card_grid(columns).children((0..count).map(|index| channel_card(app, ui, index)))
    };
    let playlists = |count: usize| {
        card_grid(card_columns(ui.content(), 220.)).children((0..count).map(|index| {
            collection_tile(
                ("found-playlist", index),
                CoverKind::Stack("24"),
                16. / 9.,
                sample::collection(index),
                sample::channel(index),
                ui.open(Page::VideoPlaylist(index)),
            )
        }))
    };
    let page = column().w_full().gap(rem(16.)).child(chips(
        ui,
        "video-results",
        Some(filter),
        &VIDEO_FILTERS,
    ));
    match filter {
        1 => page.child(video_grid(ui, "found-videos", 12)),
        2 => page.child(channels(8)),
        3 => page.child(playlists(12)),
        _ => page
            .child(channels(2))
            .child(video_grid(ui, "found-videos", 6))
            .child(playlists(4)),
    }
}

fn channel_card(app: &SomeApp, ui: &Ui, index: usize) -> Div {
    const SUBSCRIBED: [&str; 8] = [
        "sub-0", "sub-1", "sub-2", "sub-3", "sub-4", "sub-5", "sub-6", "sub-7",
    ];
    let switch = SUBSCRIBED[index % SUBSCRIBED.len()];
    let subscribed = app.is_on(switch);
    column()
        .relative()
        .min_w_0()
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
                                    text(TypeRole::TitleMedium, ColorRole::ON_SURFACE, sample::channel(index))
                                        .truncate(),
                                )
                                .child(glyph(filled("verified"), 16., ColorRole::ON_SURFACE_VARIANT)),
                        )
                        .child(line(
                            TypeRole::BodyMedium,
                            ColorRole::ON_SURFACE_VARIANT,
                            "1.2M subscribers",
                        )),
                )
                .child(actions().child(subscribe_button(ui, ("subscribe", index), switch, subscribed, ButtonSize::Small))),
        )
        .child(
            text(
                TypeRole::BodyMedium,
                ColorRole::ON_SURFACE_VARIANT,
                "An example channel description. It says in a sentence or two what the channel is about, and is cut off after two lines.",
            )
            .line_clamp(2).text_ellipsis(),
        )
}

/// Subscribes, or unsubscribes when `subscribed`.
pub fn subscribe_button(
    ui: &Ui,
    id: impl Into<ElementId>,
    switch: &'static str,
    subscribed: bool,
    size: ButtonSize,
) -> MaterialButton {
    let (variant, symbol, label) = if subscribed {
        (ButtonVariant::Tonal, "person_remove", "Unsubscribe")
    } else {
        (ButtonVariant::Filled, "person_add", "Subscribe")
    };
    material_button(id, variant)
        .button_size(size)
        .icon(icon(symbol))
        .child(label)
        .on_click(ui.act(move |app, _, _| app.toggle(switch)))
}

fn music_results(app: &SomeApp, ui: &Ui) -> Div {
    let filter = app.picked("music-results").unwrap_or(0);
    let columns = row_columns(ui.content());
    let songs = |count| {
        segments(count, columns, |index, corners| {
            song_row(ui, "found-song", index, corners)
        })
    };
    let collections = |key: &'static str, count: usize| {
        card_grid(card_columns(ui.content(), COLLECTION_GRID_MIN)).children((0..count).map(
            |index| {
                collection_tile(
                    (key, index),
                    CoverKind::Album,
                    1.,
                    sample::collection(index),
                    sample::artist(index),
                    ui.open(Page::Collection(index)),
                )
            },
        ))
    };
    let page = column().w_full().gap(rem(16.)).child(chips(
        ui,
        "music-results",
        Some(filter),
        &MUSIC_FILTERS,
    ));
    match filter {
        1 => page.child(songs(24)),
        2 => page.child(video_grid(ui, "found-music-videos", 12)),
        3 => page.child(collections("found-albums", 24)),
        4 => page.child(collections("found-playlists", 24)),
        5 => page.child(
            div()
                .w_full()
                .flex()
                .flex_wrap()
                .gap(rem(ITEM_GAP))
                .children((0..18).map(|index| {
                    artist_tile(ui, "found-artists", index, 128., Page::Artist(index))
                })),
        ),
        6 => page.child(collections("found-podcasts", 12)),
        _ => page
            .child(top_result(ui, columns > 1))
            .child(collection_shelf(ui, "result-albums", "Albums", 1))
            .child(video_shelf(ui, "result-videos", "Videos", 1))
            .child(artist_shelf(ui, "result-artists", "Artists"))
            .child(collection_shelf(ui, "result-playlists", "Playlists", 3)),
    }
}

/// The best match, beside the songs where there is room for both.
fn top_result(ui: &Ui, wide: bool) -> Div {
    let best = column()
        .relative()
        .w_full()
        .flex_1()
        .p(rem(16.))
        .gap(rem(16.))
        .rounded(rem(CONTAINER_CORNER))
        .bg(color(ColorRole::SURFACE_CONTAINER))
        .child(tap(
            "top-result",
            sample::artist(0),
            all(CONTAINER_CORNER),
            ui.open(Page::Artist(0)),
        ))
        .child(if wide {
            avatar(0, 128.)
        } else {
            avatar(0, 80.)
        })
        .child(
            column()
                .w_full()
                .child(line(
                    TypeRole::HeadlineSmall,
                    ColorRole::ON_SURFACE,
                    sample::artist(0),
                ))
                .child(line(
                    TypeRole::BodyMedium,
                    ColorRole::ON_SURFACE_VARIANT,
                    "Artist · 2.4M subscribers",
                )),
        )
        .child(
            row().gap(rem(ITEM_GAP)).child(
                actions()
                    .gap(rem(ITEM_GAP))
                    .child(
                        material_button("top-shuffle", ButtonVariant::Filled)
                            .icon(icon("shuffle"))
                            .child("Shuffle")
                            .on_click(ui.play(Player::Music)),
                    )
                    .child(
                        material_button("top-mix", ButtonVariant::Tonal)
                            .icon(icon("radio"))
                            .child("Mix")
                            .on_click(ui.play(Player::Music)),
                    ),
            ),
        );
    let songs = segments(4, 1, |index, corners| {
        song_row(ui, "top-songs", index, corners)
    });
    let titled = |title: &'static str, body: Div| {
        column()
            .flex_1()
            .min_w_0()
            .gap(rem(4.))
            .child(header(title))
            .child(body)
    };
    let both = [titled("Top result", best), titled("Songs", songs)];
    if wide {
        div().w_full().flex().gap(rem(16.)).children(both)
    } else {
        column()
            .w_full()
            .gap(rem(16.))
            .children(both.map(|part| part.flex_none().w_full()))
    }
}
