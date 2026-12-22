use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::{Page, Section, SomeApp},
    dimens::*,
    media::Media,
    sample,
    source::{About, Query, Shelf},
    ui::*,
};

/// The chips of moods.
const MOODS: &str = "mood-filter";

pub fn page(app: &SomeApp, ui: &Ui) -> Div {
    let (key, content) = match app.section {
        Section::Video if app.is_on("no-subscriptions") => ("home-live", live_streams(app, ui)),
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
fn live_streams(app: &SomeApp, ui: &Ui) -> Div {
    const BLANK: Blank = Blank {
        failed: "Couldn't load live streams",
        empty: (
            "live_tv",
            "Nothing here yet",
            "What is live on YouTube shows up here.",
        ),
    };
    let found = app.feeds.get(&Query::Live);
    feed(ui, &Query::Live, &found, &BLANK, |streams| {
        video_grid(ui, "live", streams)
    })
}

/// What YouTube Music shows anyone: shelves for every mood, or for the picked one.
fn music(app: &SomeApp, ui: &Ui) -> Div {
    const BLANK: Blank = Blank {
        failed: "Couldn't load music",
        empty: (
            "music_note",
            "Nothing here yet",
            "What YouTube Music suggests shows up here.",
        ),
    };
    let whole = Query::MusicHome(None);
    let start = app.feeds.get(&whole);
    // The page for every mood says which there are.
    let moods = match start.about.as_deref() {
        Some(About::Moods(moods)) => moods.as_slice(),
        _ => &[],
    };
    let mood = app.picked(MOODS).filter(|mood| *mood < moods.len());
    let (query, found, key) = match mood {
        Some(mood) => {
            let query = Query::MusicHome(Some(moods[mood].key.clone()));
            let found = app.feeds.get(&query);
            (query, found, nth("mood-shelf", mood))
        }
        None => (whole, start.clone(), "music-shelf"),
    };
    let titles = moods.iter().map(|mood| mood.title.clone());
    column()
        .gap(rem(GROUP_GAP))
        .children((!moods.is_empty()).then(|| chips(ui, MOODS, mood, titles)))
        .child(feed(ui, &query, &found, &BLANK, |_| {
            let shelves = found.shelves.iter().enumerate();
            column()
                .w_full()
                .gap(rem(GROUP_GAP))
                .children(shelves.map(|(index, shelf)| music_group(ui, nth(key, index), shelf)))
        }))
}

/// A shelf under its title. Songs can be played one after the other.
fn music_group(ui: &Ui, key: &'static str, shelf: &Shelf) -> Div {
    let songs = matches!(shelf.items.first(), Some(Media::Song(_)));
    let play = songs.then(|| {
        material_button((ElementId::from(key), "play"), ButtonVariant::Text)
            .icon(filled("play_arrow"))
            .child("Play all")
            .on_click(ui.play_all(&shelf.items, false))
            .into_any_element()
    });
    let tiles = music_shelf(ui, key, &shelf.items, &Then::Radio);
    titled(shelf.title.clone(), play, tiles)
}
