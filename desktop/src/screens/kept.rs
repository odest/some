//! The lists the user keeps: likes, watch later, own playlists, and the songs of an album, an
//! artist, or a folder on the computer.

use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::{Dialog, Kept, SomeApp},
    dimens::*,
    library::listing,
    media::{Items, Media},
    screens::collection::{detail, video_words},
    ui::*,
};

/// What the page of `kept` says while there is nothing in it, under an icon.
fn blank(kept: Kept) -> (&'static str, &'static str) {
    match kept {
        Kept::LikedSongs => ("favorite", texts::library_liked_empty()),
        Kept::LikedVideos => ("favorite", texts::library_liked_videos_empty()),
        Kept::WatchLater => ("schedule", texts::library_watch_later_empty()),
        Kept::Songs(_) => ("queue_music", texts::playlist_empty()),
        Kept::Videos(_) => ("playlist_play", texts::playlist_empty()),
        Kept::Album(_) | Kept::Artist(_) | Kept::Folder(_) => {
            ("music_note", texts::library_no_music())
        }
    }
}

pub fn page(app: &SomeApp, ui: &Ui, kept: Kept) -> Div {
    let select = match kept {
        Kept::LikedSongs => Select::LikedSongs,
        Kept::LikedVideos => Select::LikedVideos,
        Kept::WatchLater => Select::WatchLater,
        Kept::Songs(_) => Select::PlaylistSongs,
        Kept::Videos(_) => Select::PlaylistVideos,
        Kept::Album(_) | Kept::Artist(_) | Kept::Folder(_) => Select::DeviceSongs,
    };
    let videos = kept.holds_videos();
    let items = app.kept_items(kept);
    let own = app.device.shown(kept);
    let own = own.unwrap_or_else(|| app.library.shown(kept));
    let title = own.title.clone();
    let face = kept.face(&own.covers);
    let list = Media::Own(own);
    let picture = list.picture();
    let mut tools = Vec::new();
    if items.len() > 1 {
        tools.push(wide_sort_button(app, ui, listing(kept)).into_any_element());
    }
    if matches!(kept, Kept::Songs(_) | Kept::Videos(_)) {
        tools.push(playlist_options(app, ui, kept, &title).into_any_element());
    }
    let about = Subject {
        title: title.clone(),
        picture: picture.map(str::to_owned),
        details: vec![detail(if videos {
            texts::video_count(items.len() as u64)
        } else {
            texts::song_count(items.len() as u64)
        })],
        actions: play_actions(
            !items.is_empty(),
            |shuffle| ui.play_list(&list, shuffle),
            tools,
        ),
        wide_cover: videos,
    };
    let cover = |width: f32| match kept {
        Kept::Artist(_) => avatar(picture, &title, width),
        _ if videos => Cover::wide(face.clone())
            .corner(COVER_CORNER)
            .draw(false, None),
        _ => Cover::square(face.clone())
            .corner(CONTAINER_CORNER)
            .draw(false, None),
    };
    detail_page(ui, "kept", about, cover, |ui| {
        if items.is_empty() {
            let (symbol, message) = blank(kept);
            return empty_state(ShapeKind::SoftBurst, symbol, texts::empty_title(), message);
        }
        if !videos {
            return song_rows(ui, "kept-song", &items, select, &Then::Rest(None));
        }
        long_list(ui, "kept-video", items.len(), |index, corners| {
            let item = Item::new("kept-video", index, &items).of(select);
            video_row(ui, &item, corners, video_words(item.media()))
        })
    })
}

fn playlist_options(app: &SomeApp, ui: &Ui, kept: Kept, name: &SharedString) -> MenuPopup {
    const KEY: &str = "playlist-options";
    let item = |symbol: &'static str, label: &'static str| {
        MaterialMenuItem::new(label).leading(menu_icon(icon(symbol)))
    };
    let name = name.clone();
    let rename = item("edit", texts::playlist_rename()).on_click(ui.act(move |app, window, cx| {
        app.open_menu = None;
        let dialog = Dialog::RenamePlaylist(kept);
        app.ask_name(dialog, Items::default(), name.clone(), window, cx);
    }));
    let delete = item("delete", texts::playlist_delete()).on_click(ui.act(move |app, _, _| {
        app.open_menu = None;
        app.ask(Dialog::DeletePlaylist(kept));
    }));
    button_menu(
        ui,
        KEY,
        big_icon_button(KEY, icon("more_vert"), texts::options()).w_full(),
        texts::options(),
        app.open_menu == Some(KEY),
        [rename, delete],
    )
}
