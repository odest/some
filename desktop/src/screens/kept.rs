//! The lists the user keeps: likes, watch later, own playlists, and the songs of an album, an
//! artist, or a folder on the computer.

use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::{Dialog, Kept, SomeApp},
    dimens::*,
    library::listing,
    media::{Items, Media, Own},
    sample,
    screens::collection::{detail, video_words},
    ui::*,
    words,
};

/// What the page of `kept` says while there is nothing in it, under an icon.
fn blank(kept: Kept) -> (&'static str, &'static str) {
    match kept {
        Kept::LikedSongs => ("favorite", t("Songs you like show up here.")),
        Kept::LikedVideos => ("favorite", t("Videos you like show up here.")),
        Kept::WatchLater => ("schedule", t("Videos you save for later show up here.")),
        Kept::Songs(_) => (
            "queue_music",
            t("What you add to this playlist shows up here."),
        ),
        Kept::Videos(_) => (
            "playlist_play",
            t("What you add to this playlist shows up here."),
        ),
        Kept::Album(_) | Kept::Artist(_) | Kept::Folder(_) => {
            ("music_note", t("No music on this device."))
        }
    }
}

/// `kept` as the lists of them show it.
fn shown(app: &SomeApp, kept: Kept, items: &Items) -> Own {
    let title = match kept {
        Kept::Album(seed) => sample::collection(seed),
        Kept::Artist(seed) => sample::artist(seed),
        Kept::Folder(seed) => sample::folder(seed),
        _ => return app.library.shown(kept),
    };
    Own {
        kept,
        title: title.into(),
        details: words::songs(items.len()).into(),
        count: items.len(),
        covers: items
            .first()
            .map(|song| song.picture().map(str::to_owned))
            .into_iter()
            .collect(),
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
    let own = shown(app, kept, &items);
    let title = own.title.clone();
    let face = kept.face(&own.covers);
    let list = Media::Own(own);
    let picture = list.picture();
    let mut tools = Vec::new();
    if items.len() > 1 {
        tools.push(sort_button(app, ui, listing(kept)).into_any_element());
    }
    if matches!(kept, Kept::Songs(_) | Kept::Videos(_)) {
        tools.push(playlist_options(app, ui, kept, &title).into_any_element());
    }
    let about = Subject {
        title: title.clone(),
        picture: picture.map(str::to_owned),
        details: vec![detail(if videos {
            words::videos(items.len() as u64)
        } else {
            words::songs(items.len())
        })],
        actions: play_actions(
            !items.is_empty(),
            |shuffle| ui.play_list(&list, shuffle),
            [],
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
    detail_page(ui, "kept", about, cover, tools, |ui| {
        if items.is_empty() {
            let (symbol, message) = blank(kept);
            return empty_state(ShapeKind::SoftBurst, symbol, t("Nothing here yet"), message);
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
    let rename = item("edit", t("Rename")).on_click(ui.act(move |app, window, cx| {
        app.open_menu = None;
        let dialog = Dialog::RenamePlaylist(kept);
        app.ask_name(dialog, Items::default(), name.clone(), window, cx);
    }));
    let delete = item("delete", t("Delete playlist")).on_click(ui.act(move |app, _, _| {
        app.open_menu = None;
        app.ask(Dialog::DeletePlaylist(kept));
    }));
    menu_button(
        ui,
        KEY,
        icon("more_vert"),
        t("Options"),
        app.open_menu == Some(KEY),
        [rename, delete],
    )
}
