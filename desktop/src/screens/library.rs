use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::{Dialog, Page, Section, SomeApp},
    dimens::*,
    media::{Items, Kind, Media, artists},
    sample,
    ui::*,
    views::{Listing, Sort},
    words,
};

const MUSIC_KINDS: [&str; 4] = ["Songs", "Albums", "Artists", "Folders"];
const COUNT: usize = 18;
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
    let content = column()
        .gap(rem(GROUP_GAP))
        .child(titled(
            "Playlists",
            Some(show_all("all-playlists", ui.open(Page::Playlists))),
            shelf(ui, "library-playlists", video, &own(video, 9), true),
        ))
        .child(titled(
            "Saved",
            Some(show_all("all-saved", ui.open(Page::Saved))),
            shelf(ui, "library-saved", video, &saved(video, 8), false),
        ))
        .child(on_device(app, ui));
    let key = if video {
        "library-video"
    } else {
        "library-music"
    };
    scroll_page(ui, key, FULL_WIDTH, 0., content)
}

fn own(video: bool, count: usize) -> Items {
    sample::own(video, count)
}

fn saved(video: bool, count: usize) -> Items {
    if video {
        sample::playlists(1, count)
    } else {
        sample::collections(1, count)
    }
}

pub fn all_playlists(app: &SomeApp, ui: &Ui) -> Div {
    let video = app.section == Section::Video;
    let order = if video {
        &VIDEO_PLAYLISTS
    } else {
        &MUSIC_PLAYLISTS
    };
    all_page(app, ui, "Playlists", order, &own(video, COUNT - 1), true)
}

pub fn all_saved(app: &SomeApp, ui: &Ui) -> Div {
    let video = app.section == Section::Video;
    let order = if video { &SAVED_VIDEOS } else { &SAVED_MUSIC };
    all_page(app, ui, "Saved", order, &saved(video, COUNT), false)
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
        Media::Own(own) if own.videos => (Some(own.count as u64), None),
        Media::Own(own) => (None, Some(own.details.to_string())),
        Media::Videos(playlist) => (playlist.videos, playlist.channel.clone()),
        Media::Music(collection) => (None, collection.details.clone()),
        _ => (None, None),
    };
    let badge = videos.map(count_badge);
    cover_tile(ui, item, cover, badge, details.map(Into::into))
}

const CREATE: &str = "Create playlist";

/// The tile that makes a playlist.
fn create_tile(ui: &Ui, video: bool) -> Div {
    let cover = if video {
        // In line with the covers beside it.
        Cover {
            below_stack: true,
            ..Cover::wide(Face::Create)
        }
    } else {
        Cover::square(Face::Create)
    };
    column()
        .relative()
        .min_w_0()
        .gap(rem(8.))
        .pb(rem(4.))
        .child(cover.draw(false, None))
        .child(line(TypeRole::TitleSmall, ColorRole::ON_SURFACE, CREATE).px(rem(4.)))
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
                .child(text(TypeRole::TitleMedium, ColorRole::ON_SURFACE, CREATE)),
        )
        .child(create_tap(ui, corner))
}

fn create_tap(ui: &Ui, corner: f32) -> impl IntoElement {
    tap(
        "create-playlist",
        CREATE,
        all(corner),
        ui.act(|app, _, _| app.ask(Dialog::NewPlaylist)),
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
    let title = header("On this device").child(header_action(
        row()
            .gap(rem(ITEM_GAP))
            .child(sort_button(app, ui, list))
            .child(
                IconButton::new(
                    "layout",
                    icon(if grid { "view_list" } else { "grid_view" }),
                    if grid { "Show as list" } else { "Show as grid" },
                )
                .on_click(ui.act(move |app, _, _| app.toggle_grid(list))),
            ),
    ));
    let items = match app.section {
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
                MUSIC_KINDS,
            )))
        })
        .child(items)
}

fn device_videos(app: &SomeApp, ui: &Ui, grid: bool) -> Div {
    const LIST: &str = "device-video";
    let videos = app
        .views
        .sorted(&DEVICE_VIDEOS, &sample::device_videos(COUNT));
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
    let songs = app
        .views
        .sorted(&DEVICE_SONGS, &sample::device_songs(COUNT));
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
    let groups = sample::device_groups(kind, if kind == 3 { 3 } else { COUNT });
    let groups = app.views.sorted(&DEVICE_GROUPS[kind - 1], &groups);
    // Artists have the shape their pictures have everywhere.
    let is_artist = kind == 2;
    if !grid {
        return long_list(ui, list, groups.len(), |index, corners| {
            let Media::Own(group) = &groups[index] else {
                return div();
            };
            let leading = match group.kept.face(group.cover.as_deref()) {
                _ if is_artist => avatar(group.cover.as_deref(), &group.title, DENSE_COVER),
                Face::Picture(url) => cover(url.as_deref(), 12.).size(rem(DENSE_COVER)),
                _ => row()
                    .size(rem(DENSE_COVER))
                    .flex_shrink_0()
                    .justify_center()
                    .rounded(rem(12.))
                    .bg(color(ColorRole::PRIMARY_CONTAINER))
                    .child(glyph(icon("folder"), 24., ColorRole::ON_PRIMARY_CONTAINER)),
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
                .child(avatar(group.cover.as_deref(), &group.title, side))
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
