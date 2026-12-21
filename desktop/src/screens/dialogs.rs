use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use super::settings::{LANGUAGES, QUALITIES};
use crate::{
    app::{Dialog, Player, SomeApp},
    art::Art,
    dimens::*,
    sample,
    ui::*,
};

/// The open dialog, if one is.
pub fn dialog(app: &SomeApp, ui: &Ui) -> MaterialDialog {
    let close = ui.on(|app, _: &(), _, _| app.dialog = None);
    let base = MaterialDialog::new("dialog")
        .modal(app.dialog.is_some())
        .on_dismiss(move |window, cx| close(&(), window, cx));
    let button = |id: &'static str, label: &'static str| {
        material_button(id, ButtonVariant::Text)
            .child(label)
            .on_click(ui.act(|app, _, _| app.dialog = None))
    };
    // Asks before `action`, which runs `done`.
    let confirm = |symbol: &'static str,
                   title: String,
                   message: &'static str,
                   action: &'static str,
                   done: fn(&mut SomeApp)| {
        MaterialDialog::new("dialog")
            .modal(true)
            .on_dismiss({
                let close = ui.on(|app, _: &(), _, _| app.dialog = None);
                move |window, cx| close(&(), window, cx)
            })
            .icon(icon(symbol))
            .headline(title)
            .supporting_text(message)
            .action(button("cancel", "Cancel"))
            .action(
                material_button("confirm", ButtonVariant::Text)
                    .child(action)
                    .on_click(ui.act(move |app, _, _| {
                        app.dialog = None;
                        done(app);
                    })),
            )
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
                    .label("Name")
                    .w_full(),
            ))
            .action(button("cancel", "Cancel"))
            .action(button("name-done", action))
    };
    match app.dialog {
        None => base,
        Some(Dialog::Language) => base
            .headline("Language")
            .content(body(choices(app, ui, "language", &LANGUAGES))),
        Some(Dialog::Quality) => base
            .width(400.)
            .headline("Default video quality")
            .content(body(choices(app, ui, "quality", &QUALITIES))),
        Some(Dialog::NewPlaylist) => name("New playlist", "Create"),
        Some(Dialog::RenamePlaylist) => name("Rename playlist", "Save"),
        Some(Dialog::DeletePlaylist) => confirm(
            "delete",
            format!("Delete {}?", sample::collection(0)),
            "Only the playlist is deleted. What was in it stays where it was.",
            "Delete",
            |app| app.back(),
        ),
        Some(Dialog::DeleteFiles) => confirm(
            "delete",
            format!("Delete {}?", sample::song(0)),
            "The file is permanently deleted from this device.",
            "Delete",
            |_| {},
        ),
        Some(Dialog::Unsubscribe) => confirm(
            "person_remove",
            format!("Unsubscribe from {}?", sample::channel(1)),
            "Its videos leave your Home feed.",
            "Unsubscribe",
            |app| {
                if app.is_on("channel-subscribed") {
                    app.toggle("channel-subscribed");
                }
            },
        ),
        Some(Dialog::RemoveSubscriptions) => confirm(
            "delete",
            "Remove subscriptions?".into(),
            "The 24 channels you're subscribed to and their saved videos are removed from this device.",
            "Remove",
            |app| {
                if !app.is_on("no-subscriptions") {
                    app.toggle("no-subscriptions");
                }
            },
        ),
        Some(Dialog::ClearHistory) => confirm(
            "history",
            "Clear search history?".into(),
            "Your past searches are removed from this device.",
            "Clear",
            |_| {},
        ),
        Some(Dialog::AddToPlaylist) => base
            .width(400.)
            .headline("Add to playlist")
            .content(body(playlists(app, ui))),
        Some(Dialog::Recognition) => base
            .label("Identify music")
            .content(body(recognition(app, ui))),
    }
}

/// Lines a dialog's content up with its headline.
fn body(content: impl IntoElement) -> Div {
    div().w_full().px(rem(24.)).child(content)
}

/// One of `labels`, picked by pressing it.
fn choices(app: &SomeApp, ui: &Ui, group: &'static str, labels: &'static [&'static str]) -> Div {
    let picked = app.picked(group).unwrap_or(0);
    segments(labels.len(), |index, corners| {
        let selected = index == picked;
        icon_row(
            (group, index),
            if selected {
                "radio_button_checked"
            } else {
                "radio_button_unchecked"
            },
            labels[index],
        )
        .title_role(TypeRole::BodyLarge)
        .corners(corners)
        .selected(selected)
        .on_click(ui.act(move |app, _, _| {
            app.pick(group, index);
            app.dialog = None;
        }))
    })
}

fn playlists(app: &SomeApp, ui: &Ui) -> Div {
    const PLAYLISTS: [&str; 4] = ["in-0", "in-1", "in-2", "in-3"];
    segments(PLAYLISTS.len() + 1, |index, corners| {
        let Some(at) = index.checked_sub(1) else {
            return icon_row("new-playlist", "add", "Create playlist")
                .corners(corners)
                .on_click(ui.act(|app, _, _| app.ask(Dialog::NewPlaylist)));
        };
        let playlist = PLAYLISTS[at];
        let added = app.is_on(playlist);
        let row = Row::new(
            playlist,
            sample::collection(at),
            cover(Art::Square, 12.).size(rem(ROW_COVER)),
        )
        .details("24 songs")
        .corners(corners)
        .selected(added);
        match ending(added, false, None) {
            Some(check) => row.ending(check),
            None => row,
        }
        .on_click(ui.act(move |app, _, _| app.toggle(playlist)))
    })
}

/// Listening to the music in the room, and what it turned out to be. Pressing the shape goes on
/// to the next state.
fn recognition(app: &SomeApp, ui: &Ui) -> Div {
    let state = app.picked("recognition").unwrap_or(0) % 4;
    let shape = |id: &'static str, shape, symbol| {
        shaped_icon(id, shape, symbol, 160.).child(tap(
            "recognition-shape",
            "Identify music",
            all(80.),
            ui.act(move |app, _, _| app.pick("recognition", state + 1)),
        ))
    };
    let (art, title, details) = match state {
        0 => (
            shape("listening", ShapeKind::Cookie9Sided, "graphic_eq"),
            "Listening…",
            "Keep your microphone near the music.",
        ),
        1 => (
            shape("identifying", ShapeKind::Cookie9Sided, "graphic_eq"),
            "Identifying…",
            "Looking for a match.",
        ),
        2 => (avatar(1, 128.), sample::song(1), sample::artist(1)),
        _ => (
            shape("not-found", ShapeKind::SoftBurst, "music_off"),
            "No match found",
            "Move closer to the music and try again.",
        ),
    };
    let button = |id: &'static str, variant, symbol, label: &'static str| {
        material_button(id, variant)
            .button_size(ButtonSize::Medium)
            .w_full()
            .icon(icon(symbol))
            .child(label)
    };
    let found = || {
        column()
            .w_full()
            .gap(rem(ITEM_GAP))
            .child(
                button("play-found", ButtonVariant::Filled, "play_arrow", "Play")
                    .on_click(ui.play(Player::Music)),
            )
            .child(
                button(
                    "download-found",
                    ButtonVariant::Tonal,
                    "music_note",
                    "Download as music",
                )
                .on_click(ui.act(|app, _, cx| {
                    app.dialog = None;
                    app.say("Downloading", cx);
                })),
            )
            .child(
                button(
                    "search-found",
                    ButtonVariant::Tonal,
                    "search",
                    "Search for it",
                )
                .on_click(ui.act(|app, window, cx| {
                    app.dialog = None;
                    app.search_for(sample::song(1), window, cx);
                })),
            )
    };
    column()
        .w_full()
        .items_center()
        .gap(rem(24.))
        .child(art)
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
        .when(state == 2, |sheet| sheet.child(found()))
        .when(state == 3, |sheet| {
            sheet.child(
                button("retry", ButtonVariant::Filled, "refresh", "Retry")
                    .on_click(ui.act(|app, _, _| app.pick("recognition", 0))),
            )
        })
}
