use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::{Page, Section, SomeApp},
    dimens::*,
    sample,
    ui::*,
};

const MOODS: [&str; 9] = [
    "Energize",
    "Relax",
    "Sad",
    "Sleep",
    "Romance",
    "Feel good",
    "Focus",
    "Workout",
    "Party",
];

pub fn page(app: &SomeApp, ui: &Ui) -> Div {
    let (key, content) = match app.section {
        Section::Video if app.is_on("no-subscriptions") => ("home-live", live_streams(ui)),
        Section::Video => ("home-video", videos(ui)),
        Section::Music => ("home-music", music(app, ui)),
    };
    scroll_page(ui, key, FULL_WIDTH, 0., content)
}

/// The newest videos of the subscriptions.
fn videos(ui: &Ui) -> Div {
    let strip = artist_shelf(
        ui,
        "subscriptions-strip",
        "strip",
        72.,
        &sample::channels(12),
    );
    column()
        .gap(rem(16.))
        .child(titled(
            "Subscriptions",
            Some(show_all("all-subscriptions", ui.open(Page::Subscriptions))),
            strip,
        ))
        .child(shorts_shelf(ui, "home-shorts", &sample::shorts(16)))
        .child(video_grid(ui, "home-videos", &sample::videos(18)))
}

/// What Home shows while there are no subscriptions.
fn live_streams(ui: &Ui) -> Div {
    column().child(video_grid(ui, "live", &sample::streams(18)))
}

fn music(app: &SomeApp, ui: &Ui) -> Div {
    let mood = app.picked("mood-filter");
    // Another mood brings other shelves.
    let seed = mood.map_or(0, |mood| mood + 1);
    let picks = sample::songs(20);
    column()
        .gap(rem(GROUP_GAP))
        .child(chips(ui, "mood-filter", mood, &MOODS))
        .child(titled(
            "Quick picks",
            Some(
                material_button("play-picks", ButtonVariant::Text)
                    .icon(filled("play_arrow"))
                    .child("Play all")
                    .on_click(ui.play_all(&picks, false))
                    .into_any_element(),
            ),
            song_shelf(ui, "quick-picks", &picks),
        ))
        .children(
            [
                ("example-hits", "Example hits"),
                ("cosy-examples", "Cosy examples"),
                ("new-albums", "New albums & singles"),
                ("example-charts", "Example charts"),
            ]
            .into_iter()
            .enumerate()
            .map(|(index, (key, title))| {
                let list = sample::collections(seed + 2 * index, 12);
                titled(title, None, collection_shelf(ui, key, &list))
            }),
        )
}
