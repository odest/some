//! What YouTube has: a collection of songs, and a playlist of videos.

use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::{Page, Player, SomeApp},
    dimens::*,
    sample,
    ui::*,
};

/// A quiet line under a page's title.
pub fn detail(words: impl Into<SharedString>) -> AnyElement {
    line(TypeRole::BodyMedium, ColorRole::ON_SURFACE_VARIANT, words).into_any_element()
}

pub fn music(app: &SomeApp, ui: &Ui, seed: usize) -> Div {
    const SONGS: usize = 24;
    let queue = IconButton::new("queue-all", icon("queue_music"), "Add to queue")
        .on_click(ui.act(|app, _, cx| app.say("Added to queue", cx)));
    detail_page(
        ui,
        "collection",
        About {
            title: sample::collection(seed).into(),
            details: vec![
                detail(sample::artist(seed)),
                detail(format!("{SONGS} songs")),
            ],
            actions: play_actions(ui, Player::Music, [save_button(app, ui)]),
            wide_cover: false,
        },
        |_| {
            Cover::square(Face::Art)
                .corner(CONTAINER_CORNER)
                .draw(false, [])
        },
        vec![tip(queue, "queue-all", "Add to queue").into_any_element()],
        |ui| song_rows(ui, "track", SONGS, Kind::Song, Select::Songs),
    )
}

/// Who a playlist is by, which opens the channel.
fn author(ui: &Ui, seed: usize) -> AnyElement {
    let name = sample::channel(seed);
    row()
        .child(
            row()
                .relative()
                .min_w_0()
                .gap(rem(8.))
                .pr(rem(12.))
                .child(avatar(seed, 32.))
                .child(text(TypeRole::TitleSmall, ColorRole::ON_SURFACE, name).truncate())
                .child(tap(
                    "playlist-channel",
                    "Go to channel",
                    all(16.),
                    ui.open(Page::Channel(seed)),
                )),
        )
        .into_any_element()
}

pub fn videos(app: &SomeApp, ui: &Ui, seed: usize) -> Div {
    const VIDEOS: usize = 16;
    detail_page(
        ui,
        "video-playlist",
        About {
            title: sample::collection(seed).into(),
            details: vec![author(ui, seed), detail(format!("{VIDEOS} videos"))],
            actions: play_actions(ui, Player::Video, [save_button(app, ui)]),
            wide_cover: true,
        },
        |_| Cover::wide(Face::Art).corner(COVER_CORNER).draw(false, []),
        vec![],
        |ui| {
            long_list(ui, "playlist-video", VIDEOS, |index, corners| {
                let item =
                    Item::new("playlist-video", index, Kind::Video).of(Select::Videos, VIDEOS);
                let details = [sample::channel(index), sample::video_details(index)];
                video_row(ui, item, corners, details.map(SharedString::from))
            })
        },
    )
}
