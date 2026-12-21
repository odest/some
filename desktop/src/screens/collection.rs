//! What YouTube has: a collection of songs, and a playlist of videos.

use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::{Page, Player, SomeApp},
    dimens::*,
    sample,
    ui::*,
};

pub fn music(app: &SomeApp, ui: &Ui, seed: usize) -> Div {
    const SONGS: usize = 24;
    let about = column()
        .w_full()
        .items_center()
        .gap(rem(16.))
        .child(
            div()
                .w(rem(248.))
                .child(Cover::square(Face::Art).corner(HERO_CORNER).draw(false, [])),
        )
        .child(
            column()
                .w_full()
                .items_center()
                .gap(rem(4.))
                .child(page_title(sample::collection(seed)).text_center())
                .child(
                    line(
                        TypeRole::BodyLarge,
                        ColorRole::ON_SURFACE_VARIANT,
                        sample::artist(seed),
                    )
                    .text_center(),
                )
                .child(text(
                    TypeRole::BodyMedium,
                    ColorRole::ON_SURFACE_VARIANT,
                    format!("{SONGS} songs"),
                )),
        )
        .child(play_actions(ui, Player::Music, [save_button(app, ui)]));
    let queue = IconButton::new("queue-all", icon("queue_music"), "Add to queue")
        .on_click(ui.act(|app, _, cx| app.say("Added to queue", cx)));
    let content = column().gap(rem(GROUP_GAP)).child(about).child(song_rows(
        ui,
        "track",
        SONGS,
        Kind::Song,
        Select::Songs,
    ));
    detail_page(
        ui,
        "collection",
        true,
        vec![queue.into_any_element()],
        content,
    )
}

pub fn videos(app: &SomeApp, ui: &Ui, seed: usize) -> Div {
    const VIDEOS: usize = 16;
    let about = column()
        .w_full()
        .gap(rem(16.))
        .child(Cover::wide(Face::Art).corner(HERO_CORNER).draw(false, []))
        .child(page_title(sample::collection(seed)))
        .child(
            row()
                .w_full()
                .gap(rem(12.))
                .child(
                    row()
                        .relative()
                        .min_w_0()
                        .gap(rem(12.))
                        .pr(rem(12.))
                        .child(avatar(seed, 32.))
                        .child(
                            text(
                                TypeRole::TitleSmall,
                                ColorRole::ON_SURFACE,
                                format!("by {}", sample::channel(seed)),
                            )
                            .truncate(),
                        )
                        .child(tap(
                            "playlist-channel",
                            "Go to channel",
                            all(16.),
                            ui.open(Page::Channel(seed)),
                        )),
                )
                .child(div().flex_1())
                .child(text(
                    TypeRole::BodyMedium,
                    ColorRole::ON_SURFACE_VARIANT,
                    format!("Videos: {VIDEOS}"),
                )),
        )
        .child(play_actions(ui, Player::Video, [save_button(app, ui)]));
    let rows = long_list(ui, "playlist-video", VIDEOS, |index, corners| {
        let item = Item::new("playlist-video", index, Kind::Video).of(Select::Videos, VIDEOS);
        video_row(
            ui,
            item,
            corners,
            format!(
                "{} · {}",
                sample::channel(index),
                sample::video_details(index)
            ),
        )
    });
    let content = column().gap(rem(GROUP_GAP)).child(about).child(rows);
    detail_page(ui, "video-playlist", true, vec![], content)
}
