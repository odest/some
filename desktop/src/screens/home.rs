use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::{Page, Player, Section, SomeApp},
    dimens::*,
    ui::*,
};

const MOODS: [&str; 10] = [
    "Podcasts",
    "Relax",
    "Sleep",
    "Romance",
    "Sad",
    "Energize",
    "Feel good",
    "Party",
    "Workout",
    "Focus",
];

pub fn page(app: &SomeApp, ui: &Ui) -> Div {
    match app.section {
        Section::Video => scroll_page(ui, "home-video", f32::MAX / 4., SWITCHER_AREA, videos(ui)),
        Section::Music => scroll_page(
            ui,
            "home-music",
            f32::MAX / 4.,
            SWITCHER_AREA,
            music(app, ui),
        ),
    }
}

fn videos(ui: &Ui) -> Div {
    column()
        .gap(rem(GROUP_GAP))
        .child(shelf(
            ui,
            "subscriptions-strip",
            header("Subscriptions").child(
                IconButton::new("all-subscriptions", icon("arrow_forward"), "Show all")
                    .on_click(ui.open(Page::Subscriptions)),
            ),
            8.,
            (0..16).map(|index| {
                artist_tile(ui, "strip", index, 72., Page::Channel(index)).into_any_element()
            }),
        ))
        .child(shorts_shelf(ui, "home-shorts"))
        .child(video_grid(ui, "home-videos", 18))
}

fn music(app: &SomeApp, ui: &Ui) -> Div {
    column()
        .gap(rem(GROUP_GAP))
        .child(chips(ui, "mood-filter", app.picked("mood-filter"), &MOODS))
        .child(collection_shelf(ui, "listen-again", "Listen again", 0))
        .child(song_shelf(
            ui,
            "song-mixes",
            header("Song mixes").child(
                IconButton::new("play-mixes", filled("play_arrow"), "Play all")
                    .on_click(ui.play(Player::Music)),
            ),
        ))
        .child(collection_shelf(ui, "albums-for-you", "Albums for you", 2))
        .child(video_shelf(ui, "music-videos", "Music videos for you", 0))
        .child(artist_shelf(ui, "similar-artists", "Similar artists"))
        .child(collection_shelf(ui, "charts", "Charts", 4))
}
