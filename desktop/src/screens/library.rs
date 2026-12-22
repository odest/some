use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::{Dialog, Page, Section, SomeApp},
    dimens::*,
    media::{Items, Kind, Media, artists},
    ui::*,
    views::{Listing, Sort},
    words,
};

const MUSIC_KINDS: [&str; 4] = [n("Songs"), n("Albums"), n("Artists"), n("Folders")];
pub const DEVICE_VIDEOS: Listing = Listing::new(
    "device-videos",
    &[Sort::Added, Sort::Title, Sort::Size, Sort::Length],
);
const DEVICE_SONGS: Listing = Listing::new(
    "device-songs",
    &[Sort::Added, Sort::Title, Sort::Artist, Sort::Length],
);
/// Albums, artists, and folders, by their place among the chips after the songs.
const DEVICE_GROUPS: [Listing; 3] = [
    groups("device-albums"),
    groups("device-artists"),
    groups("device-folders"),
];
const MUSIC_PLAYLISTS: Listing = lists("music-playlists");
pub const VIDEO_PLAYLISTS: Listing = lists("video-playlists");
const SAVED_MUSIC: Listing = lists("saved-music");
const SAVED_VIDEOS: Listing = lists("saved-videos");

/// Groups of songs, which start as a grid.
const fn groups(key: &'static str) -> Listing {
    Listing {
        grid: true,
        ..Listing::new(key, &[Sort::Added, Sort::Name])
    }
}

const fn lists(key: &'static str) -> Listing {
    Listing::new(key, &[Sort::Added, Sort::Title])
}

pub fn page(app: &SomeApp, ui: &Ui) -> Div {
    let video = app.section == Section::Video;
    let saved = saved(app, video);
    let content = column()
        .gap(rem(GROUP_GAP))
        .child(titled(
            t("Playlists"),
            Some(show_all("all-playlists", ui.open(Page::Playlists))),
            shelf(ui, "library-playlists", video, &playlists(app, video), true),
        ))
        .child(if saved.is_empty() {
            titled(t("Saved"), None, nothing_saved(video))
        } else {
            titled(
                t("Saved"),
                Some(show_all("all-saved", ui.open(Page::Saved))),
                shelf(ui, "library-saved", video, &saved, false),
            )
        })
        .child(on_device(app, ui));
    let key = if video {
        "library-video"
    } else {
        "library-music"
    };
    scroll_page(ui, key, FULL_WIDTH, 0., content)
}

fn playlists_listing(video: bool) -> &'static Listing {
    if video {
        &VIDEO_PLAYLISTS
    } else {
        &MUSIC_PLAYLISTS
    }
}

fn saved_listing(video: bool) -> &'static Listing {
    if video { &SAVED_VIDEOS } else { &SAVED_MUSIC }
}

/// The app's own lists, and then the user's playlists in their order.
fn playlists(app: &SomeApp, video: bool) -> Items {
    let own = app.library.playlists(video);
    let own = app.views.sorted(playlists_listing(video), &own);
    let pinned = app.library.pinned(video);
    Items::new(pinned.into_iter().chain(own.iter().cloned()).collect())
}

fn saved(app: &SomeApp, video: bool) -> Items {
    app.views
        .sorted(saved_listing(video), app.library.saved(video))
}

/// What the shelf of saved lists shows before there are any.
fn nothing_saved(video: bool) -> Div {
    let face = Face::Room("bookmark");
    let (cover, width) = if video {
        (Cover::wide(face), VIDEO_WIDTH)
    } else {
        (Cover::square(face), COLLECTION_WIDTH)
    };
    let message = t("What you save shows up here.");
    column()
        .w(rem(width))
        .gap(rem(8.))
        .child(cover.draw(false, None))
        .child(text(TypeRole::BodyMedium, ColorRole::ON_SURFACE_VARIANT, message).px(rem(4.)))
}

pub fn all_playlists(app: &SomeApp, ui: &Ui) -> Div {
    let video = app.section == Section::Video;
    let lists = playlists(app, video);
    all_page(
        app,
        ui,
        t("Playlists"),
        playlists_listing(video),
        &lists,
        true,
    )
}

pub fn all_saved(app: &SomeApp, ui: &Ui) -> Div {
    let video = app.section == Section::Video;
    let lists = saved(app, video);
    if lists.is_empty() {
        let message = t("What you save shows up here.");
        let blank = empty_state(
            ShapeKind::SoftBurst,
            "bookmark",
            t("Nothing here yet"),
            message,
        );
        let bar = page_bar(ui, t("Saved"), None, None);
        return under_bar(bar, scroll_page(ui, t("Saved"), FULL_WIDTH, 0., blank));
    }
    all_page(app, ui, t("Saved"), saved_listing(video), &lists, false)
}

/// How an item of `lists` is told apart, which the tile that makes a playlist comes before.
fn listed(lists: &Items, index: usize) -> Item {
    match lists[index].kind() {
        Kind::OwnMusic | Kind::OwnVideos => Item::new("playlist", index, lists),
        _ => Item::new("saved", index, lists).of(Select::Saved),
    }
}

/// The `lists` side by side, after the tile that makes one where `create` asks for it.
fn shelf(ui: &Ui, key: &'static str, video: bool, lists: &Items, create: bool) -> Div {
    let width = if video { VIDEO_WIDTH } else { COLLECTION_WIDTH };
    let first = usize::from(create);
    tile_shelf(ui, key, width, lists.len() + first, |index| {
        match index.checked_sub(first) {
            None => create_tile(ui, video),
            Some(index) => list_tile(ui, &listed(lists, index), video),
        }
    })
}

fn all_page(
    app: &SomeApp,
    ui: &Ui,
    title: &'static str,
    order: &'static Listing,
    lists: &Items,
    create: bool,
) -> Div {
    let bar = page_bar(
        ui,
        title,
        None,
        Some(sort_button(app, ui, order).into_any_element()),
    );
    let video = app.section == Section::Video;
    let first = usize::from(create);
    let count = lists.len() + first;
    let content = column().child(if video {
        let min = two_at_least(ui, VIDEO_CARD_MIN);
        cover_card_grid(ui, title, min, 0..count, |index| {
            match index.checked_sub(first) {
                None => create_card(ui),
                Some(index) => playlist_card(ui, &listed(lists, index)),
            }
        })
    } else {
        card_grid(
            ui,
            title,
            COLLECTION_GRID_MIN,
            count,
            |index, _| match index.checked_sub(first) {
                None => create_tile(ui, false),
                Some(index) => list_tile(ui, &listed(lists, index), false),
            },
        )
    });
    under_bar(bar, scroll_page(ui, title, FULL_WIDTH, 0., content))
}

/// A playlist, or something saved: its cover over its title.
fn list_tile(ui: &Ui, item: &Item, video: bool) -> Div {
    let face = Face::of(item.media());
    let cover = if video {
        Cover::stack(face)
    } else {
        Cover::square(face)
    };
    let (videos, details) = match item.media() {
        Media::Own(own) if own.kept.holds_videos() => (Some(own.count as u64), None),
        Media::Own(own) => (None, Some(own.details.to_string())),
        Media::Videos(playlist) => (playlist.videos, playlist.channel.clone()),
        Media::Music(collection) => (None, collection.details.clone()),
        _ => (None, None),
    };
    let badge = videos.map(count_badge);
    cover_tile(ui, item, cover, badge, details.map(Into::into))
}

const CREATE: &str = n("Create playlist");

/// The tile that makes a playlist.
fn create_tile(ui: &Ui, video: bool) -> Div {
    let cover = if video {
        // In line with the covers beside it.
        Cover {
            below_stack: true,
            ..Cover::wide(Face::Room("add"))
        }
    } else {
        Cover::square(Face::Room("add"))
    };
    column()
        .relative()
        .min_w_0()
        .gap(rem(8.))
        .pb(rem(4.))
        .child(cover.draw(false, None))
        .child(line(TypeRole::TitleSmall, ColorRole::ON_SURFACE, t(CREATE)).px(rem(4.)))
        .child(create_tap(ui, COVER_CORNER))
}

/// The same among cards.
fn create_card(ui: &Ui) -> Div {
    let corner = if ui.wide {
        COVER_CORNER
    } else {
        CONTAINER_CORNER
    };
    row()
        .relative()
        .map(|card| {
            if ui.wide {
                // As high as the covers beside it.
                card.aspect_ratio(16. / 9.).mt(rem(ITEM_GAP))
            } else {
                // As high as the card beside it.
                card.size_full()
            }
        })
        .justify_center()
        .child(dashed_outline(corner))
        .child(
            column()
                .items_center()
                .gap(rem(8.))
                .child(glyph(icon("add"), 24., ColorRole::ON_SURFACE_VARIANT))
                .child(text(
                    TypeRole::TitleMedium,
                    ColorRole::ON_SURFACE,
                    t(CREATE),
                )),
        )
        .child(create_tap(ui, corner))
}

fn create_tap(ui: &Ui, corner: f32) -> impl IntoElement {
    tap(
        "create-playlist",
        t(CREATE),
        all(corner),
        ui.act(|app, window, cx| {
            let dialog = Dialog::NewPlaylist {
                videos: app.section == Section::Video,
            };
            app.ask_name(dialog, Items::default(), "".into(), window, cx);
        }),
    )
}

/// What is on the computer, in the order and the layout picked for it.
fn on_device(app: &SomeApp, ui: &Ui) -> Div {
    let kind = app.picked("library-kind").unwrap_or(0);
    let list = match (app.section, kind) {
        (Section::Video, _) => &DEVICE_VIDEOS,
        (Section::Music, 0) => &DEVICE_SONGS,
        (Section::Music, _) => &DEVICE_GROUPS[kind - 1],
    };
    let grid = app.views.is_grid(list);
    let title = header(t("On this device")).child(header_action(
        row()
            .gap(rem(ITEM_GAP))
            .child(sort_button(app, ui, list))
            .child(
                IconButton::new(
                    "layout",
                    icon(if grid { "view_list" } else { "grid_view" }),
                    if grid {
                        t("Show as list")
                    } else {
                        t("Show as grid")
                    },
                )
                .on_click(ui.act(move |app, _, _| app.toggle_grid(list))),
            ),
    ));
    let items = match app.section {
        _ if !app.device.is_known() => loading(),
        Section::Video if app.device.videos.is_empty() => {
            nothing("video_library", t("No videos on this device."))
        }
        Section::Music if app.device.songs.is_empty() => {
            nothing("library_music", t("No music on this device."))
        }
        Section::Video => device_videos(app, ui, grid),
        Section::Music if kind == 0 => device_songs(app, ui, grid),
        Section::Music => device_groups(app, ui, kind, grid),
    };
    column()
        .w_full()
        .child(title)
        .when(app.section == Section::Music, |group| {
            group.child(div().w_full().pb(rem(16.)).child(chips(
                ui,
                "library-kind",
                Some(kind),
                MUSIC_KINDS.map(t),
            )))
        })
        .child(items)
}

/// What shows in place of what is on the computer when there is nothing.
fn nothing(symbol: &'static str, message: &'static str) -> Div {
    empty_state(ShapeKind::SoftBurst, symbol, t("Nothing here yet"), message)
}

fn device_videos(app: &SomeApp, ui: &Ui, grid: bool) -> Div {
    const LIST: &str = "device-video";
    let videos = app.views.sorted(&DEVICE_VIDEOS, &app.device.videos);
    let item = |index| Item::new(LIST, index, &videos).of(Select::DeviceVideos);
    let size = |index: usize| {
        let file = videos[index].video().and_then(|video| video.file.as_ref());
        file.map_or_else(String::new, |file| words::size(file.size))
    };
    if !grid {
        return long_list(ui, LIST, videos.len(), |index, corners| {
            video_row(ui, &item(index), corners, [size(index).into()])
        });
    }
    cover_card_grid(ui, LIST, VIDEO_CARD_MIN, 0..videos.len(), |index| {
        let media = &videos[index];
        cover_card(
            ui,
            &item(index),
            Cover::wide(Face::of(media)),
            media.video().and_then(video_badge),
            CardText::new(media.title(), size(index)),
        )
    })
}

fn device_songs(app: &SomeApp, ui: &Ui, grid: bool) -> Div {
    const LIST: &str = "device-song";
    let songs = app.views.sorted(&DEVICE_SONGS, &app.device.songs);
    if !grid {
        return song_rows(ui, LIST, &songs, Select::DeviceSongs, &Then::Rest(None));
    }
    card_grid(ui, LIST, COLLECTION_GRID_MIN, songs.len(), |index, _| {
        let media = &songs[index];
        cover_tile(
            ui,
            &Item::new(LIST, index, &songs)
                .of(Select::DeviceSongs)
                .then(Then::Rest(None)),
            Cover::square(Face::of(media)),
            None,
            media.song().map(artists),
        )
    })
}

/// Albums, artists, or folders, by their place among the chips.
fn device_groups(app: &SomeApp, ui: &Ui, kind: usize, grid: bool) -> Div {
    let list = ["", "device-album", "device-artist", "device-folder"][kind];
    let groups = app
        .views
        .sorted(&DEVICE_GROUPS[kind - 1], app.device.groups(kind - 1));
    // Artists have the shape their pictures have everywhere.
    let is_artist = kind == 2;
    if !grid {
        return long_list(ui, list, groups.len(), |index, corners| {
            let Media::Own(group) = &groups[index] else {
                return div();
            };
            let leading = if is_artist {
                avatar(groups[index].picture(), &group.title, DENSE_COVER)
            } else {
                row_cover(&Face::of(&groups[index]), DENSE_COVER)
            };
            Row::new((list, index), group.title.clone(), leading)
                .details(group.details.clone())
                .dense(true)
                .corners(corners)
                .on_click(ui.open(Page::Kept(group.kept)))
        });
    }
    card_grid(
        ui,
        list,
        COLLECTION_GRID_MIN,
        groups.len(),
        |index, side| {
            let item = Item::new(list, index, &groups);
            let Media::Own(group) = &groups[index] else {
                return div();
            };
            if !is_artist {
                return list_tile(ui, &item, false);
            }
            column()
                .relative()
                .items_center()
                .gap(rem(8.))
                .pb(rem(4.))
                .child(avatar(groups[index].picture(), &group.title, side))
                .child(
                    column()
                        .w_full()
                        .child(
                            line(
                                TypeRole::TitleSmall,
                                ColorRole::ON_SURFACE,
                                group.title.clone(),
                            )
                            .text_center(),
                        )
                        .child(
                            line(
                                TypeRole::BodySmall,
                                ColorRole::ON_SURFACE_VARIANT,
                                group.details.clone(),
                            )
                            .text_center(),
                        ),
                )
                .child(tap(
                    item.id(),
                    group.title.clone(),
                    all(COVER_CORNER),
                    ui.press(&item),
                ))
        },
    )
}
