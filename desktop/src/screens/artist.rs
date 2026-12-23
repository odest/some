use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;
use some_core::music::{Artist, ArtistPage, Biography, Collection, Link, TopSongs, Watch};

use crate::{
    app::{Page, SomeApp},
    dimens::*,
    media::Items,
    source::{About, Query},
    ui::*,
};

const BLANK: Blank = Blank {
    failed: n("Couldn't load music"),
    empty: (
        "music_note",
        n("Nothing here yet"),
        n("YouTube Music has nothing by this artist."),
    ),
};

pub fn page(app: &SomeApp, ui: &Ui, artist: &Artist) -> Div {
    let query = Query::Artist(artist.id.clone());
    let found = app.feeds.get(&query);
    let page = match found.about.as_deref() {
        Some(About::Artist(page)) => Some(page),
        _ => None,
    };
    // What it was opened from may know less about them than their page.
    let artist = page.map_or(artist, |page| &page.artist);
    let content = column()
        .gap(rem(GROUP_GAP))
        .child(head(ui, artist, page))
        .child(feed(ui, &query, &found, &BLANK, |songs| {
            let shelves = found.shelves.iter().enumerate();
            column()
                .w_full()
                .gap(rem(GROUP_GAP))
                .children(page.map(|page| songs_and_words(app, ui, page, songs)))
                .children(shelves.map(|(index, shelf)| {
                    let key = nth("artist-shelf", index);
                    let tiles = music_shelf(ui, key, &shelf.items, &Then::Sound);
                    titled(shelf.title.clone(), None, tiles)
                }))
        }));
    div()
        .relative()
        .size_full()
        .child(backdrop(artist.picture.as_deref(), ui.width, ui.height))
        .child(scroll_page(ui, "artist", FULL_WIDTH, 24., content))
}

/// Who the artist is, and what plays their songs and others like them.
fn head(ui: &Ui, artist: &Artist, page: Option<&ArtistPage>) -> Div {
    // Over the page's middle where the page of an album is too.
    let centered = ui.width < TWO_PANES;
    let role = if ui.width >= MEDIUM {
        TypeRole::DisplaySmall
    } else {
        TypeRole::HeadlineLarge
    };
    let start = |button: MaterialButton, watch: Option<&Watch>| match watch.cloned() {
        Some(watch) => button.on_click(ui.act(move |app, _, cx| app.play_watch(watch.clone(), cx))),
        None => button.disabled(true),
    };
    let shuffle = primary_button("shuffle-artist", ButtonVariant::Filled)
        .icon(icon("shuffle"))
        .child(t("Shuffle"));
    let mix = primary_button("mix-artist", ButtonVariant::Tonal)
        .icon(icon("radio"))
        .child(t("Mix"));
    let mix = page
        .and_then(|page| page.mix.as_ref())
        .map(|watch| start(mix, Some(watch)));
    let shuffle = start(shuffle, page.and_then(|page| page.shuffle.as_ref()));
    let buttons = row().gap(rem(ITEM_GAP));
    let buttons = if centered {
        let wide = |button: MaterialButton| column().flex_1().child(button.w_full());
        buttons
            .w(rem(ui.content().min(HEAD_WIDTH)))
            .child(wide(shuffle))
            .children(mix.map(wide))
    } else {
        buttons.child(shuffle).children(mix)
    };
    let name = text(role, ColorRole::ON_SURFACE, artist.name.clone())
        .w_full()
        .line_clamp(2)
        .text_ellipsis();
    let details = artist
        .details
        .clone()
        .map(|details| text(TypeRole::BodyLarge, ColorRole::ON_SURFACE_VARIANT, details));
    let picture = avatar(artist.picture.as_deref(), &artist.id, 160.);
    if centered {
        return column()
            .w_full()
            .items_center()
            .text_center()
            .child(picture)
            .child(name.pt(rem(16.)))
            .children(details)
            .child(buttons.pt(rem(20.)));
    }
    row().w_full().gap(rem(24.)).child(picture).child(
        column()
            .flex_1()
            .min_w_0()
            .child(name)
            .children(details)
            .child(buttons.pt(rem(16.))),
    )
}

/// The most played `songs`, and what is said about the artist beside them or under them.
fn songs_and_words(app: &SomeApp, ui: &Ui, page: &ArtistPage, songs: &Items) -> Div {
    /// The width from which they lie beside each other.
    const BESIDE: f32 = 840.;
    const ABOUT: f32 = 320.;
    let top = page.songs.as_ref().filter(|_| !songs.is_empty());
    let two = ui.content() >= BESIDE && top.is_some() && page.about.is_some();
    let list = if two {
        ui.sized(ui.width - ABOUT - 24., ui.height)
    } else {
        ui.clone()
    };
    let songs = top.map(|top| {
        let all = top.list.clone().map(|list| {
            let all = all_songs(&page.artist, top, list);
            show_all("all-top-songs", ui.open(Page::Collection(all)))
        });
        let rows = segments(songs.len(), |index, corners| {
            let item = Item::new("artist-song", index, songs).then(Then::Rest(None));
            song_row(&list, &item, corners)
        });
        titled(top.title.clone(), all, rows)
    });
    let words = page.about.as_ref().map(|about| {
        let lines = if two { 9 } else { 4 };
        titled(about.title.clone(), None, biography(app, ui, about, lines))
    });
    if two {
        return row()
            .w_full()
            .items_start()
            .gap(rem(24.))
            .children(songs.map(|songs| songs.flex_1().min_w_0()))
            .children(words.map(|words| words.w(rem(ABOUT)).flex_shrink_0()));
    }
    column()
        .w_full()
        .gap(rem(GROUP_GAP))
        .children(songs)
        .children(words)
}

/// The playlist with all of the artist's `top` songs.
fn all_songs(artist: &Artist, top: &TopSongs, list: String) -> Collection {
    Collection {
        id: list,
        title: top.title.clone(),
        details: Some(artist.name.clone()),
        cover: artist.picture.clone(),
        artists: vec![Link {
            id: Some(artist.id.clone()),
            name: artist.name.clone(),
        }],
    }
}

/// Cut off after `lines` lines until it is pressed.
fn biography(app: &SomeApp, ui: &Ui, about: &Biography, lines: usize) -> Div {
    column()
        .relative()
        .w_full()
        .p(rem(16.))
        .gap(rem(8.))
        .rounded(rem(CONTAINER_CORNER))
        .bg(color(ColorRole::SURFACE_CONTAINER))
        .children(
            about
                .views
                .clone()
                .map(|views| text(TypeRole::TitleMedium, ColorRole::ON_SURFACE, views)),
        )
        .child(
            text(
                TypeRole::BodyMedium,
                ColorRole::ON_SURFACE_VARIANT,
                about.text.clone(),
            )
            .when(!app.is_on("biography"), |words| {
                words.line_clamp(lines).text_ellipsis()
            }),
        )
        .child(tap(
            "biography",
            about.title.clone(),
            all(CONTAINER_CORNER),
            ui.act(|app, _, _| app.toggle("biography")),
        ))
}
