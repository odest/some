use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::{Dialog, SomeApp},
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
            SomeApp::forget_searches,
        ),
        Some(Dialog::AddToPlaylist) => base
            .width(400.)
            .headline("Add to playlist")
            .content(body(playlists(app, ui))),
    }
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
