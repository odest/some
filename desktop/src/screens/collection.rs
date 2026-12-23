//! What YouTube has: a collection of songs, and a playlist of videos.

use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;
use some_core::{music::Collection, youtube::Playlist};

use crate::{
    actions::Action,
    app::SomeApp,
    dimens::*,
    media::{self, By, Items, Media},
    source::{About, Query},
    ui::*,
    words,
};

/// A quiet line under a page's title.
pub fn detail(words: impl Into<SharedString>) -> AnyElement {
    line(TypeRole::BodyMedium, ColorRole::ON_SURFACE_VARIANT, words).into_any_element()
}

/// What YouTube Music says about `collection`, which opens the artists it names.
fn made_by(app: &SomeApp, ui: &Ui, collection: &Collection) -> Option<AnyElement> {
    const KEY: &str = "collection-artist";
    let words = detail(collection.details.clone()?);
    let mut artists = Media::Music(collection.clone()).artists();
    let words = div().relative().min_w_0().max_w_full().child(words);
    let line = match artists.len() {
        0 => words.into_any_element(),
        1 => words
            .child(tap(
                KEY,
                t("Go to artist"),
                all(8.),
                ui.open(artists.remove(0)),
            ))
            .into_any_element(),
        _ => {
            let items = artists.into_iter().map(|page| {
                MaterialMenuItem::new(page.name().to_owned())
                    .leading(menu_icon(icon("person")))
                    .on_click(ui.act(move |app, _, _| {
                        app.open_menu = None;
                        app.open(page.clone());
                    }))
            });
            MenuPopup::new(
                (ElementId::from(KEY), "popup"),
                words.debug_selector(|| KEY.into()).cursor_pointer(),
                MaterialMenu::new((ElementId::from(KEY), "menu")).items(items),
            )
            .open(app.open_menu == Some(KEY))
            .on_open_change(ui.on(|app, open: &bool, _, _| app.open_menu = open.then_some(KEY)))
            .into_any_element()
        }
    };
    Some(row().max_w_full().child(line).into_any_element())
}

pub fn music(app: &SomeApp, ui: &Ui, collection: &Collection) -> Div {
    const BLANK: Blank = Blank {
        failed: n("Couldn't load the songs"),
        empty: (
            "music_note",
            n("Nothing here yet"),
            n("There is no song in it that can be played."),
        ),
    };
    let query = Query::Songs(collection.clone());
    let found = app.feeds.get(&query);
    let list = Media::Music(collection.clone());
    let then = Then::Rest(Some(collection.clone()));
    let queue = big_icon_button("queue-all", icon("queue_music"), t("Add to queue"))
        .w_full()
        .on_click(ui.act({
            let list = Items::new(vec![list.clone()]);
            move |app, _, cx| app.act(Action::Queue, list.clone(), cx)
        }));
    let queue = tip(queue, "queue-all", t("Add to queue"));
    let count = match found.items.len() {
        0 => None,
        count if found.more => Some(words::songs_so_far(count)),
        count => Some(words::songs(count)),
    };
    detail_page(
        ui,
        "collection",
        Subject {
            title: collection.title.clone().into(),
            picture: collection.cover.clone(),
            details: made_by(app, ui, collection)
                .into_iter()
                .chain(count.map(detail))
                .collect(),
            actions: play_actions(
                true,
                |shuffle| ui.play_list(&list, shuffle),
                [save_button(ui, &list), queue.into_any_element()],
            ),
            wide_cover: false,
        },
        |_| {
            Cover::square(Face::Picture(collection.cover.clone()))
                .corner(CONTAINER_CORNER)
                .draw(false, None)
        },
        |ui| {
            feed(ui, &query, &found, &BLANK, |songs| {
                song_rows(ui, "track", songs, Select::Songs, &then)
            })
        },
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
        .max_w_full()
        .child(
            row()
                .relative()
                .min_w_0()
                .gap(rem(8.))
                .pr(rem(12.))
                .child(picture)
                .child(name.truncate())
                .children(channel.page().map(|page| {
                    tap(
                        "playlist-channel",
                        t("Go to channel"),
                        all(16.),
                        ui.open(page),
                    )
                })),
        )
        .into_any_element()
}

pub fn videos(app: &SomeApp, ui: &Ui, playlist: &Playlist) -> Div {
    const LIST: &str = "playlist-video";
    const BLANK: Blank = Blank {
        failed: n("Couldn't load the playlist"),
        empty: (
            "video_library",
            n("Nothing here yet"),
            n("There is no video in this playlist that can be shown."),
        ),
    };
    let query = Query::Playlist(playlist.id.clone());
    let found = app.feeds.get(&query);
    // The list it was opened from may say less about it than its own page.
    let playlist = match found.about.as_deref() {
        Some(About::Playlist(playlist)) => playlist,
        _ => playlist,
    };
    let list = Media::Videos(playlist.clone());
    let count = playlist.videos.map(words::videos);
    detail_page(
        ui,
        "video-playlist",
        Subject {
            title: playlist.title.clone().into(),
            picture: playlist.thumbnail.clone(),
            details: list
                .channel()
                .map(|channel| author(ui, &channel))
                .into_iter()
                .chain(count.map(detail))
                .collect(),
            actions: play_actions(
                true,
                |shuffle| ui.play_list(&list, shuffle),
                [save_button(ui, &list)],
            ),
            wide_cover: !playlist.square,
        },
        |_| {
            let face = Face::of(&list);
            let cover = if playlist.square {
                Cover::square(face).corner(CONTAINER_CORNER)
            } else {
                Cover::wide(face).corner(COVER_CORNER)
            };
            cover.draw(false, None)
        },
        |ui| {
            feed(ui, &query, &found, &BLANK, |videos| {
                long_list(ui, LIST, videos.len(), |index, corners| {
                    let item = Item::new(LIST, index, videos).of(Select::Videos);
                    video_row(ui, &item, corners, video_words(item.media()))
                })
            })
        },
    )
}

/// What a row says about a video that isn't on its channel's page.
pub fn video_words(media: &Media) -> impl Iterator<Item = SharedString> + use<> {
    let channel = media.channel().map(|channel| channel.name);
    // A video that was kept says nothing that changes by the day.
    let details = media.video().map(media::details);
    let details = details.filter(|details| !details.is_empty());
    channel.into_iter().chain(details)
}
