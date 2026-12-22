use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::{Dialog, SomeApp},
    dimens::*,
    sample,
    ui::*,
    words,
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
        Some(Dialog::NewPlaylist) => name("New playlist", "Create"),
        Some(Dialog::RenamePlaylist) => name("Rename playlist", "Save"),
        Some(Dialog::DeletePlaylist) => confirm(
            ui,
            "delete",
            format!("Delete {}?", sample::collection(0)),
            "Only the playlist is deleted. What was in it stays where it was.",
            "Delete",
            |app, _| app.back(),
        ),
        Some(Dialog::DeleteFiles) => confirm(
            ui,
            "delete",
            format!("Delete {}?", sample::song(0)),
            "The file is permanently deleted from this device.",
            "Delete",
            |_, _| {},
        ),
        Some(Dialog::Unsubscribe) => {
            let channels = app.subject.clone();
            let (title, message) = match channels.as_slice() {
                [channel] => (
                    format!("Unsubscribe from {}?", channel.title()),
                    "Its videos leave your Home feed.",
                ),
                _ => (
                    format!("Unsubscribe from {}?", words::channels(channels.len())),
                    "Their videos leave your Home feed.",
                ),
            };
            confirm(
                ui,
                "person_remove",
                title,
                message,
                "Unsubscribe",
                move |app, cx| app.unsubscribe(&channels, cx),
            )
        }
        Some(Dialog::RemoveSubscriptions) => {
            let message = match app.subscriptions.len() {
                1 => "The channel you're subscribed to and its saved videos are removed from this device.".into(),
                count => format!(
                    "The {count} channels you're subscribed to and their saved videos are removed from this device."
                ),
            };
            confirm(
                ui,
                "delete",
                "Remove subscriptions?".into(),
                message,
                "Remove",
                SomeApp::remove_subscriptions,
            )
        }
        Some(Dialog::ClearHistory) => confirm(
            ui,
            "history",
            "Clear search history?".into(),
            "Your past searches are removed from this device.",
            "Clear",
            |app, _| app.forget_searches(),
        ),
        Some(Dialog::AddToPlaylist) => base
            .width(400.)
            .headline("Add to playlist")
            .content(body(playlists(app, ui))),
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
        .child("Cancel")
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
            cover(Some(sample::PICTURE), 12.).size(rem(ROW_COVER)),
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
