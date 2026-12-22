//! The lists the user keeps: likes, watch later, own playlists, and the songs of an album, an
//! artist, or a folder on the computer.

use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::{Dialog, Kept, SomeApp},
    dimens::*,
    media::Media,
    sample,
    screens::collection::{detail, video_words},
    ui::*,
    views::{Listing, Order, Sort},
    words,
};

const SONG_SORTS: &[Sort] = &[Sort::Added, Sort::Title, Sort::Artist, Sort::Length];
const VIDEO_SORTS: &[Sort] = &[Sort::Added, Sort::Title, Sort::Channel, Sort::Length];
const LIKED_SONGS: Listing = Listing::new("liked-songs", SONG_SORTS);
const LIKED_VIDEOS: Listing = Listing::new("liked-videos", VIDEO_SORTS);
const WATCH_LATER: Listing = Listing::new("watch-later", VIDEO_SORTS);
/// A playlist starts with what was added to it first.
const PLAYLIST_SONGS: Listing = Listing {
    order: Order::by(Sort::Added).turned(),
    ..Listing::new("playlist-songs", SONG_SORTS)
};
const PLAYLIST_VIDEOS: Listing = Listing {
    order: Order::by(Sort::Added).turned(),
    ..Listing::new("playlist-videos", VIDEO_SORTS)
};
/// The songs of an album, an artist, or a folder on the computer.
const GROUP_SONGS: Listing = Listing {
    order: Order::by(Sort::Title),
    ..Listing::new("device-group-songs", SONG_SORTS)
};

/// How the songs or the videos of `kept` are put in order.
fn listing(kept: Kept) -> &'static Listing {
    match kept {
        Kept::LikedSongs => &LIKED_SONGS,
        Kept::LikedVideos => &LIKED_VIDEOS,
        Kept::WatchLater => &WATCH_LATER,
        Kept::Songs(_) => &PLAYLIST_SONGS,
        Kept::Videos(_) => &PLAYLIST_VIDEOS,
        Kept::Album(_) | Kept::Artist(_) | Kept::Folder(_) => &GROUP_SONGS,
    }
}

const COUNT: usize = 16;

pub fn page(app: &SomeApp, ui: &Ui, kept: Kept) -> Div {
    let (title, select) = match kept {
        Kept::LikedSongs => ("Liked songs", Select::LikedSongs),
        Kept::LikedVideos => ("Liked videos", Select::LikedVideos),
        Kept::WatchLater => ("Watch later", Select::WatchLater),
        Kept::Songs(seed) => (sample::collection(seed), Select::PlaylistSongs),
        Kept::Videos(seed) => (sample::collection(seed), Select::PlaylistVideos),
        Kept::Album(seed) => (sample::collection(seed), Select::DeviceSongs),
        Kept::Artist(seed) => (sample::artist(seed), Select::DeviceSongs),
        Kept::Folder(seed) => (sample::folder(seed), Select::DeviceSongs),
    };
    let videos = matches!(kept, Kept::LikedVideos | Kept::WatchLater | Kept::Videos(_));
    let items = match select {
        _ if videos => sample::videos(COUNT),
        Select::DeviceSongs => sample::device_songs(COUNT),
        _ => sample::songs(COUNT),
    };
    let picture = items.first().and_then(Media::picture);
    let list = listing(kept);
    let items = app.views.sorted(list, &items);
    let mut tools = vec![sort_button(app, ui, list).into_any_element()];
    if matches!(kept, Kept::Songs(_) | Kept::Videos(_)) {
        tools.push(playlist_options(app, ui).into_any_element());
    }
    let about = Subject {
        title: title.into(),
        picture: picture.map(str::to_owned),
        details: vec![detail(if videos {
            words::videos(items.len() as u64)
        } else {
            words::songs(items.len())
        })],
        actions: play_actions(|shuffle| ui.play_all(&items, shuffle), []),
        wide_cover: videos,
    };
    let cover = |width: f32| match (kept, kept.face(picture)) {
        (Kept::Artist(_), _) => avatar(picture, title, width),
        (_, face) if videos => Cover::wide(face).corner(COVER_CORNER).draw(false, None),
        (_, face) => Cover::square(face)
            .corner(CONTAINER_CORNER)
            .draw(false, None),
    };
    detail_page(ui, title, about, cover, tools, |ui| {
        if !videos {
            return song_rows(ui, "kept-song", &items, select, &Then::Rest(None));
        }
        long_list(ui, "kept-video", items.len(), |index, corners| {
            let item = Item::new("kept-video", index, &items).of(select);
            video_row(ui, &item, corners, video_words(item.media()))
        })
    })
}

fn playlist_options(app: &SomeApp, ui: &Ui) -> MenuPopup {
    let item = |symbol: &'static str, label: &'static str, dialog: Dialog| {
        MaterialMenuItem::new(label)
            .leading(menu_icon(icon(symbol)))
            .on_click(ui.act(move |app, _, _| app.ask(dialog)))
    };
    menu_button(
        ui,
        "playlist-options",
        icon("more_vert"),
        "Options",
        app.open_menu == Some("playlist-options"),
        [
            item("edit", "Rename", Dialog::RenamePlaylist),
            item("delete", "Delete playlist", Dialog::DeletePlaylist),
        ],
    )
}
