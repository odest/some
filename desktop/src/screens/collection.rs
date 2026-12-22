//! What YouTube has: a collection of songs, and a playlist of videos.

use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;
use some_core::{music::Collection, youtube::Playlist};

use crate::{
    actions::Action,
    app::SomeApp,
    dimens::*,
    media::{self, By, Items, Media},
    sample,
    ui::*,
    words,
};

/// A quiet line under a page's title.
pub fn detail(words: impl Into<SharedString>) -> AnyElement {
    line(TypeRole::BodyMedium, ColorRole::ON_SURFACE_VARIANT, words).into_any_element()
}

pub fn music(app: &SomeApp, ui: &Ui, collection: &Collection) -> Div {
    let songs = sample::songs(24);
    let then = Then::Rest(Some(collection.clone()));
    let queue =
        IconButton::new("queue-all", icon("queue_music"), "Add to queue").on_click(ui.act({
            let list = Items::new(vec![Media::Music(collection.clone())]);
            move |app, _, cx| app.act(Action::Queue, list.clone(), cx)
        }));
    detail_page(
        ui,
        "collection",
        About {
            title: collection.title.clone().into(),
            picture: collection.cover.clone(),
            details: collection
                .details
                .clone()
                .into_iter()
                .chain([words::songs(songs.len())])
                .map(detail)
                .collect(),
            actions: play_actions(ui, &songs, [save_button(app, ui)]),
            wide_cover: false,
        },
        |_| {
            Cover::square(Face::Picture(collection.cover.clone()))
                .corner(CONTAINER_CORNER)
                .draw(false, None)
        },
        vec![tip(queue, "queue-all", "Add to queue").into_any_element()],
        |ui| song_rows(ui, "track", &songs, Select::Songs, &then),
    )
}

/// Who a playlist is by, which opens the channel.
fn author(ui: &Ui, channel: &By) -> AnyElement {
    let picture = avatar(channel.picture.as_deref(), channel.seed(), 32.);
    let name = text(
        TypeRole::TitleSmall,
        ColorRole::ON_SURFACE,
        channel.name.clone(),
    );
    row()
        .child(
            row()
                .relative()
                .min_w_0()
                .gap(rem(8.))
                .pr(rem(12.))
                .child(picture)
                .child(name.truncate())
                .children(
                    channel.page().map(|page| {
                        tap("playlist-channel", "Go to channel", all(16.), ui.open(page))
                    }),
                ),
        )
        .into_any_element()
}

pub fn videos(app: &SomeApp, ui: &Ui, playlist: &Playlist) -> Div {
    const LIST: &str = "playlist-video";
    let videos = sample::videos(16);
    let channel = Media::Videos(playlist.clone()).channel();
    detail_page(
        ui,
        "video-playlist",
        About {
            title: playlist.title.clone().into(),
            picture: playlist.thumbnail.clone(),
            details: channel
                .map(|channel| author(ui, &channel))
                .into_iter()
                .chain([detail(words::videos(videos.len() as u64))])
                .collect(),
            actions: play_actions(ui, &videos, [save_button(app, ui)]),
            wide_cover: true,
        },
        |_| {
            Cover::wide(Face::Picture(playlist.thumbnail.clone()))
                .corner(COVER_CORNER)
                .draw(false, None)
        },
        vec![],
        |ui| {
            long_list(ui, LIST, videos.len(), |index, corners| {
                let item = Item::new(LIST, index, &videos).of(Select::Videos);
                video_row(ui, &item, corners, video_words(item.media()))
            })
        },
    )
}

/// What a row says about a video that isn't on its channel's page.
pub fn video_words(media: &Media) -> impl Iterator<Item = SharedString> + use<> {
    let channel = media.channel().map(|channel| channel.name);
    channel.into_iter().chain(media.video().map(media::details))
}
