use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use super::settings::{LANGUAGES, QUALITIES};
use crate::{
    app::{Dialog, SomeApp},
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
    let confirm = |base: MaterialDialog,
                   symbol,
                   title: &'static str,
                   message: &'static str,
                   action: &'static str| {
        base.icon(icon(symbol))
            .headline(title)
            .supporting_text(message)
            .action(button("cancel", "Cancel"))
            .action(button("confirm", action))
    };
    match app.dialog {
        None => base,
        Some(Dialog::Language) => base
            .headline("Language")
            .content(body(choices(app, ui, "language", &LANGUAGES)))
            .action(button("cancel", "Cancel")),
        Some(Dialog::Quality) => base
            .headline("Default video quality")
            .content(body(choices(app, ui, "quality", &QUALITIES)))
            .action(button("cancel", "Cancel")),
        Some(Dialog::NewPlaylist) => base
            .headline("New playlist")
            .content(body(TextField::new("playlist-name", &app.name_input).label("Name").w_full()))
            .action(button("cancel", "Cancel"))
            .action(button("create", "Create")),
        Some(Dialog::AssistantKey) => base
            .icon(icon("auto_awesome"))
            .headline("Gemini API key")
            .content(body(TextField::new("api-key", &app.name_input).label("API key").w_full()))
            .action(button("cancel", "Cancel"))
            .action(
                material_button("turn-on", ButtonVariant::Text).child("Turn on").on_click(ui.act(
                    |app, _, _| {
                        app.toggle("assistant");
                        app.dialog = None;
                    },
                )),
            ),
        Some(Dialog::AssistantOff) => base
            .icon(icon("auto_awesome"))
            .headline("Turn off the assistant?")
            .supporting_text(
                "Your API key is removed from this device. To turn the assistant on again, you'll need to enter it again.",
            )
            .action(button("cancel", "Cancel"))
            .action(
                material_button("turn-off", ButtonVariant::Text).child("Turn off").on_click(ui.act(
                    |app, _, _| {
                        app.toggle("assistant");
                        app.dialog = None;
                    },
                )),
            ),
        Some(Dialog::RemoveSubscriptions) => {
            confirm(base, "delete", "Remove subscriptions?", "Home shows live streams again.", "Remove")
        }
        Some(Dialog::ClearHistory) => confirm(
            base,
            "history",
            "Clear search history?",
            "Your past searches are removed from this device.",
            "Clear",
        ),
        Some(Dialog::AddToPlaylist) => {
            base.headline("Add to playlist").content(body(playlists(app, ui))).action(button("done", "Close"))
        }
        Some(Dialog::Recognition) => base.label("Identify music").content(body(recognition())).action(button("cancel", "Cancel")),
    }
}

/// Lines a dialog's content up with its headline.
fn body(content: impl IntoElement) -> Div {
    div().w_full().px(rem(24.)).child(content)
}

fn choices(
    app: &SomeApp,
    ui: &Ui,
    group: &'static str,
    labels: &[&'static str],
) -> impl IntoElement {
    labels
        .iter()
        .fold(MaterialRadioGroup::new(group, group), |radios, label| {
            radios.option(*label, true)
        })
        .selected(Some(app.picked(group).unwrap_or(0)))
        .on_change(ui.on(move |app, index: &usize, _, _| {
            app.pick(group, *index);
            app.dialog = None;
        }))
}

fn playlists(app: &SomeApp, ui: &Ui) -> Div {
    const PLAYLISTS: [&str; 4] = ["in-0", "in-1", "in-2", "in-3"];
    segments(PLAYLISTS.len() + 1, 1, |index, corners| {
        let Some(at) = index.checked_sub(1) else {
            return icon_row("new-playlist", "add", "New playlist")
                .corners(corners)
                .on_click(ui.act(|app, _, _| app.ask(Dialog::NewPlaylist)));
        };
        let playlist = PLAYLISTS[at];
        let added = app.is_on(playlist);
        Row::new(
            playlist,
            sample::collection(at),
            cover(Art::Square, 12.).size(rem(ROW_COVER)),
        )
        .details(if added {
            "In this playlist"
        } else {
            "24 songs"
        })
        .corners(corners)
        .selected(added)
        .on_click(ui.act(move |app, _, _| app.toggle(playlist)))
    })
}

/// Listening to the music in the room.
fn recognition() -> Div {
    column()
        .w_full()
        .items_center()
        .gap(rem(8.))
        .child(
            div()
                .relative()
                .size(rem(160.))
                .mb(rem(16.))
                .child(
                    MaterialShape::new("listening", ShapeKind::Cookie9Sided)
                        .size(160.)
                        .color(ColorRole::PRIMARY),
                )
                .child(row().absolute().inset_0().justify_center().child(glyph(
                    icon("graphic_eq"),
                    56.,
                    ColorRole::ON_PRIMARY,
                ))),
        )
        .child(text(
            TypeRole::HeadlineSmall,
            ColorRole::ON_SURFACE,
            "Listening…",
        ))
        .child(
            text(
                TypeRole::BodyLarge,
                ColorRole::ON_SURFACE_VARIANT,
                "Hold your microphone near the music.",
            )
            .text_center(),
        )
}
