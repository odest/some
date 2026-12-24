use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::{Page, Section, SomeApp},
    dimens::*,
    media::{Items, Media},
    source::{About, Query, Shelf},
    subscriptions::State,
    ui::*,
};

/// The chips of moods.
const MOODS: &str = "mood-filter";

pub fn page(app: &SomeApp, ui: &Ui) -> Div {
    let (key, content) = match app.section {
        Section::Video if app.subscriptions.is_empty() => ("home-live", live_streams(app, ui)),
        Section::Video => ("home-video", newest(app, ui)),
        Section::Music => ("home-music", music(app, ui)),
    };
    // The page has its own room at the top, in place of what it holds.
    scroll_page(ui, key, FULL_WIDTH, 0., column().child(content))
}

/// The newest videos of the subscriptions.
fn newest(app: &SomeApp, ui: &Ui) -> Div {
    /// How many channels are over the videos.
    const CHANNELS: usize = 12;
    let list = &app.subscriptions;
    list.draw();
    match list.state {
        State::Loading(None) => return loading(),
        State::Loading(Some(share)) => return progress(share),
        State::Failed => {
            return failed(
                texts::home_feed_error(),
                ui.act(|app, _, cx| app.update_subscriptions(cx)),
            );
        }
        State::Ready { .. } => {}
    }
    if list.videos.is_empty() && list.shorts.is_empty() {
        return empty_state(
            ShapeKind::SoftBurst,
            "smart_display",
            texts::empty_title(),
            texts::home_feed_empty(),
        );
    }
    let channels = list.channels.iter().take(CHANNELS).cloned().collect();
    let strip = artist_shelf(
        ui,
        "subscriptions-strip",
        "strip",
        72.,
        &Items::new(channels),
    );
    let shorts = &list.shorts;
    column()
        .gap(rem(16.))
        .child(titled(
            texts::subscriptions(),
            Some(show_all("all-subscriptions", ui.open(Page::Subscriptions))),
            strip,
        ))
        .children((!shorts.is_empty()).then(|| shorts_shelf(ui, "home-shorts", shorts)))
        .child(video_grid(ui, "home-videos", &list.videos))
}

/// Which `share` of the channels answered so far.
fn progress(share: f32) -> Div {
    const SIDE: f32 = 72.;
    let percent = format!("{}%", (share * 100.) as u32);
    row().w_full().justify_center().py(rem(96.)).child(
        row()
            .relative()
            .size(rem(SIDE))
            .justify_center()
            .child(
                div().absolute().inset_0().child(
                    CircularProgress::new("subscriptions-progress", texts::loading())
                        .value(Some(share))
                        .wavy()
                        .size(SIDE),
                ),
            )
            .child(text(TypeRole::LabelLarge, ColorRole::PRIMARY, percent)),
    )
}

/// What Home shows while there are no subscriptions.
fn live_streams(app: &SomeApp, ui: &Ui) -> Div {
    const BLANK: Blank = Blank {
        failed: texts::live_load_error,
        empty: ("live_tv", texts::empty_title, texts::live_empty),
    };
    let found = app.feeds.get(&Query::Live);
    feed(ui, &Query::Live, &found, &BLANK, |streams| {
        video_grid(ui, "live", streams)
    })
}

/// What YouTube Music shows anyone: shelves for every mood, or for the picked one.
fn music(app: &SomeApp, ui: &Ui) -> Div {
    const BLANK: Blank = Blank {
        failed: texts::home_music_error_title,
        empty: ("music_note", texts::empty_title, texts::home_music_empty),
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
            .child(texts::play_all())
            .on_click(ui.play_all(&shelf.items, false))
            .into_any_element()
    });
    let tiles = music_shelf(ui, key, &shelf.items, &Then::Radio);
    titled(shelf.title.clone(), play, tiles)
}
