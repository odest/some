use std::time::Duration;

use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;
use some_core::{Saving, recognition::Recognized};

use crate::{
    app::{Dialog, SomeApp},
    dimens::*,
    media::{Items, Media},
    microphone::Failure,
    recognition::{Match, Recognition, words as words_of},
    ui::*,
    words,
};

/// The open dialog, if one is.
pub fn dialog(app: &SomeApp, ui: &Ui, cx: &App) -> MaterialDialog {
    let close = ui.on(|app, _: &(), _, _| app.dialog = None);
    let base = MaterialDialog::new("dialog")
        .modal(app.dialog.is_some())
        .on_dismiss(move |window, cx| close(&(), window, cx));
    let button = |id: &'static str, label: &'static str| {
        material_button(id, ButtonVariant::Text)
            .child(label)
            .on_click(ui.act(|app, _, _| app.dialog = None))
    };
    let name = |title: &'static str, action: &'static str| {
        MaterialDialog::new("dialog")
            .modal(true)
            .on_dismiss({
                let close = ui.on(|app, _: &(), _, _| app.dialog = None);
                move |window, cx| close(&(), window, cx)
            })
            .headline(title)
            .content(body(
                TextField::new("playlist-name", &app.name_input)
                    .label(t("Name"))
                    .w_full(),
            ))
            .action(button("cancel", t("Cancel")))
            .action(
                material_button("name-done", ButtonVariant::Text)
                    .child(action)
                    .disabled(app.typed_name(cx).is_none())
                    .on_click(ui.act(|app, _, cx| app.finish_name(cx))),
            )
    };
    match app.dialog {
        None => base,
        Some(Dialog::NewPlaylist { .. }) => name(t("New playlist"), t("Create")),
        Some(Dialog::RenamePlaylist(_)) => name(t("Rename playlist"), t("Save")),
        Some(Dialog::DeletePlaylist(kept)) => confirm(
            ui,
            "delete",
            phrase("Delete {}?", app.library.title(kept)),
            t("Only the playlist is deleted. What was in it stays where it was."),
            t("Delete"),
            move |app, _| app.delete_playlist(kept),
        ),
        Some(Dialog::DeleteFiles) => {
            let files = app.subject.clone();
            let (title, message) = match files.as_slice() {
                [file] => (
                    phrase("Delete {}?", file.title()),
                    t("The file is permanently deleted from this device."),
                ),
                _ => (
                    phrase("Delete {} files?", files.len().to_string()),
                    t("The files are permanently deleted from this device."),
                ),
            };
            confirm(ui, "delete", title, message, t("Delete"), move |app, cx| {
                app.delete_files(files.clone(), cx)
            })
        }
        Some(Dialog::Unsubscribe) => {
            let channels = app.subject.clone();
            let (title, message) = match channels.as_slice() {
                [channel] => (
                    phrase("Unsubscribe from {}?", channel.title()),
                    t("Its videos leave your Home feed."),
                ),
                _ => (
                    phrase("Unsubscribe from {} channels?", channels.len().to_string()),
                    t("Their videos leave your Home feed."),
                ),
            };
            confirm(
                ui,
                "person_remove",
                title,
                message,
                t("Unsubscribe"),
                move |app, cx| app.unsubscribe(&channels, cx),
            )
        }
        Some(Dialog::RemoveSubscriptions) => {
            let message = match app.subscriptions.len() {
                1 => t("The channel you're subscribed to and its saved videos are removed from this device.").into(),
                count => phrase(
                    "The {} channels you're subscribed to and their saved videos are removed from this device.",
                    count.to_string(),
                ),
            };
            confirm(
                ui,
                "delete",
                t("Remove subscriptions?").into(),
                message,
                t("Remove"),
                SomeApp::remove_subscriptions,
            )
        }
        Some(Dialog::ClearHistory) => confirm(
            ui,
            "history",
            t("Clear search history?").into(),
            t("Your past searches are removed from this device."),
            t("Clear"),
            |app, _| app.forget_searches(),
        ),
        Some(Dialog::AddToPlaylist) => base
            .width(400.)
            .headline(t("Add to playlist"))
            .content(body(playlists(app, ui))),
        Some(Dialog::Recognition) => base.label(t("Identify music")).content(body(
            app.recognition()
                .map_or_else(div, |state| recognition(state, ui)),
        )),
    }
}

/// Asks before `action`, which runs `done`.
fn confirm(
    ui: &Ui,
    symbol: &'static str,
    title: String,
    message: impl Into<SharedString>,
    action: &'static str,
    done: impl Fn(&mut SomeApp, &mut Context<SomeApp>) + 'static,
) -> MaterialDialog {
    let close = ui.on(|app, _: &(), _, _| app.dialog = None);
    let cancel = material_button("cancel", ButtonVariant::Text)
        .child(t("Cancel"))
        .on_click(ui.act(|app, _, _| app.dialog = None));
    let confirm = material_button("confirm", ButtonVariant::Text)
        .child(action)
        .on_click(ui.act(move |app, _, cx| {
            app.dialog = None;
            done(app, cx);
        }));
    MaterialDialog::new("dialog")
        .modal(true)
        .on_dismiss(move |window, cx| close(&(), window, cx))
        .icon(icon(symbol))
        .headline(title)
        .supporting_text(message)
        .action(cancel)
        .action(confirm)
}

/// Lines a dialog's content up with its headline.
fn body(content: impl IntoElement) -> Div {
    div().w_full().px(rem(24.)).child(content)
}

/// The playlists the items asked about can be put in, or taken out of.
fn playlists(app: &SomeApp, ui: &Ui) -> Div {
    let videos = matches!(app.subject.first(), Some(Media::Video(_)));
    let lists = app.library.playlists(videos);
    // The latest first, as in the library.
    let lists: Vec<&Media> = lists.iter().rev().collect();
    segments(lists.len() + 1, |index, corners| {
        let Some(at) = index.checked_sub(1) else {
            let new = icon_row("new-playlist", "add", t("Create playlist")).corners(corners);
            return new.on_click(ui.act(move |app, window, cx| {
                let items = app.subject.clone();
                app.ask_name(Dialog::NewPlaylist { videos }, items, "".into(), window, cx);
            }));
        };
        let Media::Own(own) = lists[at] else {
            return div();
        };
        let kept = own.kept;
        let has_all = app.library.holds(kept, &app.subject);
        let count = if videos {
            words::videos(own.count as u64)
        } else {
            own.details.to_string()
        };
        let row = Row::new(
            ("into-playlist", at),
            own.title.clone(),
            row_cover(&Face::of(lists[at]), ROW_COVER),
        )
        .details(count)
        .corners(corners)
        .selected(has_all);
        match ending(has_all, false, None) {
            Some(check) => row.ending(check),
            None => row,
        }
        .on_click(ui.act(move |app, _, _| {
            app.dialog = None;
            let items = std::mem::take(&mut app.subject);
            app.keep(kept, &items, !has_all);
        }))
    })
}

/// Listening to the music in the room, and what it turned out to be.
fn recognition(state: &Recognition, ui: &Ui) -> Div {
    const SIDE: f32 = 160.;
    let failed = |symbol| shaped_icon("recognition-failed", ShapeKind::SoftBurst, symbol, SIDE);
    let retry = || {
        choice("retry", ButtonVariant::Filled, "refresh", t("Retry"))
            .on_click(ui.act(|app, _, cx| app.recognize(cx)))
    };
    let (picture, title, details, choices) = match state {
        Recognition::Listening => (
            listening(SIDE),
            t("Listening…").into(),
            t("Keep your microphone near the music.").into(),
            Vec::new(),
        ),
        Recognition::Identifying => (
            row().size(rem(SIDE)).justify_center().child(
                LoadingIndicator::new("identifying", t("Identifying…"))
                    .contained(true)
                    .size(SIDE * 0.75),
            ),
            t("Identifying…").into(),
            t("Looking for a match.").into(),
            Vec::new(),
        ),
        Recognition::Found(song, on_music) => (
            art(song.cover.as_deref(), &song.title, "music_note", SIDE),
            SharedString::from(&song.title),
            SharedString::from(&song.artist),
            song_choices(song, on_music, ui),
        ),
        Recognition::Unknown => (
            failed("music_off"),
            t("No match found").into(),
            t("Move closer to the music and try again.").into(),
            vec![retry()],
        ),
        Recognition::Unheard(Failure::Missing) => (
            failed("mic_off"),
            t("No microphone found").into(),
            t("Connect one and try again.").into(),
            vec![retry()],
        ),
        Recognition::Unheard(Failure::Forbidden) => (
            failed("mic_off"),
            t("Couldn't use the microphone").into(),
            t("Let desktop apps use it in the settings of Windows.").into(),
            vec![
                retry(),
                choice(
                    "microphone-settings",
                    ButtonVariant::Tonal,
                    "settings",
                    t("Open settings"),
                )
                .on_click(|_, _, cx| cx.open_url("ms-settings:privacy-microphone")),
            ],
        ),
        Recognition::Unheard(Failure::Other) => (
            failed("mic_off"),
            t("Couldn't use the microphone").into(),
            t("Another app may be using it.").into(),
            vec![retry()],
        ),
        Recognition::Failed => (
            failed("error"),
            t("Couldn't identify the song").into(),
            t("Check your connection and try again.").into(),
            vec![retry()],
        ),
    };
    let choices = (!choices.is_empty()).then(|| {
        let choices = column().w_full().gap(rem(ITEM_GAP)).children(choices);
        // The dialog cuts its content off where it ends, and the last button's shadow with it.
        choices.pb(rem(8.))
    });
    column()
        .w_full()
        .items_center()
        .gap(rem(24.))
        .child(picture)
        .child(
            column()
                .w_full()
                .items_center()
                .gap(rem(4.))
                .child(text(TypeRole::TitleLarge, ColorRole::ON_SURFACE, title).text_center())
                .child(
                    text(TypeRole::BodyMedium, ColorRole::ON_SURFACE_VARIANT, details)
                        .text_center(),
                ),
        )
        .children(choices)
}

/// A shape that breathes and slowly turns while the microphone listens.
fn listening(side: f32) -> Div {
    const BREATH: Duration = Duration::from_millis(1800);
    const TURN: Duration = Duration::from_secs(12);
    let shape = move |breath: f32, turn: f32| {
        MaterialShape::new("listening", ShapeKind::Cookie9Sided)
            .size(side * breath)
            .rotation(turn * 360.)
            .color(ColorRole::PRIMARY_CONTAINER)
    };
    let breathe = pulsating_between(0.88, 1.);
    let breaths = TURN.as_secs_f32() / BREATH.as_secs_f32();
    let shape = shape(1., 0.).with_animation(
        "listening-turn",
        Animation::new(TURN).repeat(),
        move |_, turn| shape(breathe((turn * breaths.round()).fract()), turn),
    );
    row()
        .relative()
        .size(rem(side))
        .flex_shrink_0()
        .justify_center()
        .child(shape)
        .child(row().absolute().inset_0().justify_center().child(glyph(
            icon("graphic_eq"),
            side * 0.375,
            ColorRole::ON_PRIMARY_CONTAINER,
        )))
}

/// A button as wide as the dialog's content.
fn choice(
    id: &'static str,
    variant: ButtonVariant,
    symbol: &'static str,
    label: &'static str,
) -> MaterialButton {
    material_button(id, variant)
        .button_size(ButtonSize::Medium)
        .w_full()
        .icon(icon(symbol))
        .child(label)
}

/// What can be done with the song that was heard. Playing and downloading wait until it is found on
/// YouTube Music, and are left out if it isn't there.
fn song_choices(song: &Recognized, on_music: &Match, ui: &Ui) -> Vec<MaterialButton> {
    let search = {
        let words = words_of(song);
        choice(
            "search-found",
            ButtonVariant::Tonal,
            "search",
            t("Search for it"),
        )
        .on_click(ui.act(move |app, window, cx| {
            app.dialog = None;
            app.search_for(words.clone(), window, cx);
        }))
    };
    let play = choice("play-found", ButtonVariant::Filled, "play_arrow", t("Play"));
    let download = choice(
        "download-found",
        ButtonVariant::Tonal,
        "music_note",
        t("Download as music"),
    );
    match on_music {
        Match::Missing => vec![search],
        Match::Searching => vec![play.disabled(true), download.disabled(true), search],
        Match::Found(found) => {
            let (played, saved) = (found.clone(), found.clone());
            let play =
                play.on_click(ui.act(move |app, _, cx| app.play_song((*played).clone(), cx)));
            let download = download.on_click(ui.act(move |app, _, cx| {
                app.dialog = None;
                let song = Items::new(vec![Media::Song((*saved).clone())]);
                app.download(&song, Saving::Sound, cx);
            }));
            vec![play, download, search]
        }
    }
}
