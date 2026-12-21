//! The lists the user keeps: likes, watch later, own playlists, and the songs of an album, an
//! artist, or a folder on the computer.

use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::{Dialog, Kept, Player, SomeApp},
    dimens::*,
    sample,
    ui::*,
};

const SONG_SORT: Sort = Sort {
    key: "kept-song-sort",
    turned: "kept-song-turned",
    options: &["Date added", "Title", "Artist", "Length"],
};
const VIDEO_SORT: Sort = Sort {
    key: "kept-video-sort",
    turned: "kept-video-turned",
    options: &["Date added", "Title", "Channel", "Length"],
};
const COUNT: usize = 16;

pub fn page(app: &SomeApp, ui: &Ui, kept: Kept) -> Div {
    let (title, face, select, kind) = match kept {
        Kept::LikedSongs => (
            "Liked songs",
            Face::Icon("favorite"),
            Select::LikedSongs,
            Kind::Song,
        ),
        Kept::LikedVideos => (
            "Liked videos",
            Face::Icon("favorite"),
            Select::LikedVideos,
            Kind::Video,
        ),
        Kept::WatchLater => (
            "Watch later",
            Face::Icon("schedule"),
            Select::WatchLater,
            Kind::Video,
        ),
        Kept::Songs(seed) => (
            sample::collection(seed),
            Face::Art,
            Select::PlaylistSongs,
            Kind::Song,
        ),
        Kept::Videos(seed) => (
            sample::collection(seed),
            Face::Art,
            Select::PlaylistVideos,
            Kind::Video,
        ),
        Kept::Album(seed) => (
            sample::collection(seed),
            Face::Art,
            Select::DeviceSongs,
            Kind::LocalSong,
        ),
        Kept::Artist(seed) => (
            sample::artist(seed),
            Face::Art,
            Select::DeviceSongs,
            Kind::LocalSong,
        ),
        Kept::Folder(seed) => (
            sample::folder(seed),
            Face::Icon("folder"),
            Select::DeviceSongs,
            Kind::LocalSong,
        ),
    };
    let videos = kind == Kind::Video;
    let art = match kept {
        Kept::Artist(seed) => avatar(seed, 248.),
        _ if videos => Cover::wide(face).corner(HERO_CORNER).draw(false, []),
        _ => div()
            .w(rem(248.))
            .child(Cover::square(face).corner(HERO_CORNER).draw(false, [])),
    };
    let player = if videos { Player::Video } else { Player::Music };
    let count = if videos {
        format!("{COUNT} videos")
    } else {
        format!("{COUNT} songs")
    };
    let rows = if videos {
        long_list(ui, "kept-video", COUNT, |index, corners| {
            let item = Item::new("kept-video", index, kind).of(select, COUNT);
            let details = format!(
                "{} · {}",
                sample::channel(index),
                sample::video_details(index)
            );
            video_row(ui, item, corners, details)
        })
    } else {
        song_rows(ui, "kept-song", COUNT, kind, select)
    };
    let content = column()
        .gap(rem(GROUP_GAP))
        .child(
            column()
                .w_full()
                .items_center()
                .gap(rem(16.))
                .child(art)
                .child(
                    column()
                        .w_full()
                        .items_center()
                        .gap(rem(4.))
                        .child(page_title(title).text_center())
                        .child(text(
                            TypeRole::BodyMedium,
                            ColorRole::ON_SURFACE_VARIANT,
                            count,
                        )),
                )
                .child(play_actions(ui, player, [])),
        )
        .child(rows);
    let sort = if videos { &VIDEO_SORT } else { &SONG_SORT };
    let mut actions = vec![sort_button(app, ui, sort).into_any_element()];
    if matches!(kept, Kept::Songs(_) | Kept::Videos(_)) {
        actions.push(playlist_options(app, ui).into_any_element());
    }
    detail_page(ui, title, true, actions, content)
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
