use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::{Dialog, Page, Player, Section, SomeApp},
    dimens::*,
    sample,
    ui::*,
};

const MUSIC_KINDS: [&str; 4] = ["Songs", "Albums", "Artists", "Folders"];
const VIDEO_SORTS: [&str; 4] = ["Date added", "Title", "Length", "Size"];
const MUSIC_SORTS: [&str; 4] = ["Date added", "Title", "Artist", "Length"];
const SIZES: [&str; 5] = ["124 MB", "1.2 GB", "86 MB", "640 MB", "2.4 GB"];

pub fn page(app: &SomeApp, ui: &Ui) -> Div {
    let content = column()
        .gap(rem(GROUP_GAP))
        .child(playlist_shelf(
            ui,
            "library-playlists",
            header("Playlists").child(show_all(ui, "all-playlists", Page::Playlists)),
            playlists(app.section, ui, 8),
            shelf_width(app.section),
        ))
        .child(playlist_shelf(
            ui,
            "library-saved",
            header("Saved").child(show_all(ui, "all-saved", Page::Saved)),
            saved(app.section, ui, 8),
            shelf_width(app.section),
        ))
        .child(on_device(app, ui));
    let key = if app.section == Section::Video {
        "library-video"
    } else {
        "library-music"
    };
    scroll_page(ui, key, f32::MAX / 4., SWITCHER_AREA, content)
}

pub fn all_playlists(app: &SomeApp, ui: &Ui) -> Div {
    all_page(app.section, ui, "Playlists", playlists(app.section, ui, 16))
}

pub fn all_saved(app: &SomeApp, ui: &Ui) -> Div {
    all_page(app.section, ui, "Saved", saved(app.section, ui, 16))
}

fn all_page(section: Section, ui: &Ui, title: &'static str, tiles: Vec<Div>) -> Div {
    let columns = card_columns(
        ui.content(),
        if section == Section::Video {
            220.
        } else {
            COLLECTION_GRID_MIN
        },
    );
    let content = column()
        .child(page_header(ui, title))
        .child(card_grid(columns).children(tiles));
    scroll_page(ui, title, f32::MAX / 4., 8., content)
}

fn show_all(ui: &Ui, id: &'static str, page: Page) -> IconButton {
    IconButton::new(id, icon("arrow_forward"), "Show all").on_click(ui.open(page))
}

/// Videos have wide covers and music square ones.
fn aspect(section: Section) -> f32 {
    if section == Section::Video {
        16. / 9.
    } else {
        1.
    }
}

fn shelf_width(section: Section) -> f32 {
    if section == Section::Video {
        256.
    } else {
        152.
    }
}

fn page_of(section: Section, seed: usize) -> Page {
    match section {
        Section::Video => Page::VideoPlaylist(seed),
        Section::Music => Page::Collection(seed),
    }
}

/// The tile that makes a playlist, the app's own playlists, and `count` of the user's.
fn playlists(section: Section, ui: &Ui, count: usize) -> Vec<Div> {
    let aspect = aspect(section);
    let own: &[(&str, &str, &str)] = match section {
        Section::Video => &[
            ("favorite", "Liked videos", "12 videos"),
            ("schedule", "Watch later", "8 videos"),
        ],
        Section::Music => &[("favorite", "Liked songs", "48 songs")],
    };
    let mut tiles = vec![collection_tile(
        "create-playlist",
        CoverKind::Create,
        aspect,
        "Create playlist",
        "",
        ui.act(|app, _, _| app.ask(Dialog::NewPlaylist)),
    )];
    tiles.extend(
        own.iter()
            .enumerate()
            .map(|(index, (symbol, title, details))| {
                collection_tile(
                    ("own-playlist", index),
                    CoverKind::Icon(symbol),
                    aspect,
                    *title,
                    *details,
                    ui.open(page_of(section, index)),
                )
            }),
    );
    tiles.extend((0..count).map(|index| tile(section, ui, "playlist", index, "Playlist")));
    tiles
}

fn saved(section: Section, ui: &Ui, count: usize) -> Vec<Div> {
    (0..count)
        .map(|index| tile(section, ui, "saved", index + 2, sample::channel(index)))
        .collect()
}

fn tile(section: Section, ui: &Ui, id: &'static str, index: usize, details: &'static str) -> Div {
    let kind = match section {
        Section::Video => CoverKind::Stack("16"),
        Section::Music => CoverKind::Album,
    };
    collection_tile(
        (id, index),
        kind,
        aspect(section),
        sample::collection(index),
        details,
        ui.open(page_of(section, index)),
    )
    .child(media_menu(ui, (id, index), Kind::Collection))
}

/// What is on the computer, sorted and laid out the way the user likes.
fn on_device(app: &SomeApp, ui: &Ui) -> Div {
    let grid = app.is_on("library-layout");
    let kind = app.picked("library-kind").unwrap_or(0);
    let title = header("On this device")
        .child(div().flex_1())
        .child(sort_menu(app, ui))
        .child(
            IconButton::new(
                "layout",
                icon(if grid { "view_list" } else { "grid_view" }),
                if grid { "Show as list" } else { "Show as grid" },
            )
            .on_click(ui.act(|app, _, _| app.toggle("library-layout"))),
        );
    let columns = row_columns(ui.content());
    let squares = |id: &'static str, details: &'static str| {
        card_grid(card_columns(ui.content(), COLLECTION_GRID_MIN)).children((0..18).map(|index| {
            collection_tile(
                (id, index),
                CoverKind::Album,
                1.,
                sample::collection(index),
                details,
                ui.open(Page::Collection(index)),
            )
        }))
    };
    let items = match (app.section, kind) {
        (Section::Video, _) if grid => {
            card_grid(card_columns(ui.content(), 220.)).children((0..15).map(|index| {
                collection_tile(
                    ("device-video", index),
                    CoverKind::Album,
                    16. / 9.,
                    sample::video(index),
                    SIZES[index % SIZES.len()],
                    ui.play(Player::Video),
                )
                .child(media_menu(ui, ("device-video", index), Kind::Video))
            }))
        }
        (Section::Video, _) => segments(12, columns.min(2), |index, corners| {
            video_row(
                ui,
                "device-video",
                index,
                corners,
                SIZES[index % SIZES.len()].into(),
            )
        }),
        (Section::Music, 1) => squares("device-album", "Example Artist"),
        (Section::Music, 2) => {
            div()
                .w_full()
                .flex()
                .flex_wrap()
                .gap(rem(ITEM_GAP))
                .children((0..18).map(|index| {
                    artist_tile(ui, "device-artist", index, 128., Page::Artist(index))
                }))
        }
        (Section::Music, 3) => segments(6, columns, |index, corners| {
            icon_row(
                ("folder", index),
                "folder",
                ["Downloads", "Music", "Example folder"][index % 3],
            )
            .details("24 songs")
            .corners(corners)
            .on_click(ui.open(Page::Collection(index)))
        }),
        (Section::Music, _) if grid => squares("device-song", "Example Artist"),
        (Section::Music, _) => segments(24, columns, |index, corners| {
            song_row(ui, "device-song", index, corners)
        }),
    };
    column()
        .w_full()
        .gap(rem(8.))
        .child(title)
        .when(app.section == Section::Music, |group| {
            group.child(div().w_full().pb(rem(8.)).child(chips(
                ui,
                "library-kind",
                Some(kind),
                &MUSIC_KINDS,
            )))
        })
        .child(items)
}

fn sort_menu(app: &SomeApp, ui: &Ui) -> impl IntoElement + use<> {
    let picked = app.picked("sort").unwrap_or(0);
    let descending = !app.is_on("sort-ascending");
    let options = if app.section == Section::Video {
        VIDEO_SORTS
    } else {
        MUSIC_SORTS
    };
    let arrow = if descending {
        "arrow_downward"
    } else {
        "arrow_upward"
    };
    MenuPopup::new(
        "sort-popup",
        IconButton::new("sort", icon("sort"), "Sort by").on_click(ui.act(|app, _, _| {
            app.open_menu = if app.open_menu.is_some() {
                None
            } else {
                Some("sort")
            }
        })),
        MaterialMenu::new("sort-menu").items(options.into_iter().enumerate().map(
            |(index, label)| {
                let selected = index == picked;
                let item = MaterialMenuItem::new(label)
                    .selected(selected)
                    .on_click(ui.act(move |app, _, _| {
                        // The picked order again turns it around.
                        if app.picked("sort").unwrap_or(0) == index {
                            app.toggle("sort-ascending");
                        }
                        app.pick("sort", index);
                        app.open_menu = None;
                    }));
                if selected {
                    item.trailing(menu_icon(icon(arrow)))
                } else {
                    item
                }
            },
        )),
    )
    .anchor(Anchor::TopRight)
    .open(app.open_menu == Some("sort"))
    .on_open_change(ui.on(|app, open: &bool, _, _| app.open_menu = open.then_some("sort")))
}
