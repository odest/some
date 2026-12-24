use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::{Dialog, SomeApp},
    dimens::*,
    media::Media,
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
        Some(Dialog::Recognition) => base
            .label(t("Identify music"))
            .content(body(recognition(app, ui))),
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

/// Listening to the music in the room, and what it turned out to be. Nothing listens yet: pressing
/// the shape goes on to the next state, and the song is a stand-in.
fn recognition(app: &SomeApp, ui: &Ui) -> Div {
    let state = app.picked("recognition").unwrap_or(0) % 4;
    let shape = |id: &'static str, shape, symbol| {
        shaped_icon(id, shape, symbol, 160.).child(tap(
            "recognition-shape",
            t("Identify music"),
            all(80.),
            ui.act(move |app, _, _| app.pick("recognition", state + 1)),
        ))
    };
    let (art, title, details) = match state {
        0 => (
            shape("listening", ShapeKind::Cookie9Sided, "graphic_eq"),
            t("Listening…"),
            t("Keep your microphone near the music."),
        ),
        1 => (
            shape("identifying", ShapeKind::Cookie9Sided, "graphic_eq"),
            t("Identifying…"),
            t("Looking for a match."),
        ),
        2 => (art(None, "found", "music_note", 160.), "Song", "Artist"),
        _ => (
            shape("not-found", ShapeKind::SoftBurst, "music_off"),
            t("No match found"),
            t("Move closer to the music and try again."),
        ),
    };
    let button = |id: &'static str, variant, symbol, label: &'static str| {
        material_button(id, variant)
            .button_size(ButtonSize::Medium)
            .w_full()
            .icon(icon(symbol))
            .child(label)
    };
    let choice = |id, variant, symbol, label| {
        button(id, variant, symbol, label).on_click(ui.act(|app, _, _| app.dialog = None))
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
        .when(state == 2, |sheet| {
            sheet.child(
                column()
                    .w_full()
                    .gap(rem(ITEM_GAP))
                    .child(choice(
                        "play-found",
                        ButtonVariant::Filled,
                        "play_arrow",
                        t("Play"),
                    ))
                    .child(choice(
                        "download-found",
                        ButtonVariant::Tonal,
                        "music_note",
                        t("Download as music"),
                    ))
                    .child(choice(
                        "search-found",
                        ButtonVariant::Tonal,
                        "search",
                        t("Search for it"),
                    )),
            )
        })
        .when(state == 3, |sheet| {
            sheet.child(
                button("retry", ButtonVariant::Filled, "refresh", t("Retry"))
                    .on_click(ui.act(|app, _, _| app.pick("recognition", 0))),
            )
        })
}
