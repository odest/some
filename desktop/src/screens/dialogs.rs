use std::time::Duration;

use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;
use some_core::{Saving, recognition::Recognized};

use crate::{
    app::{Dialog, SomeApp},
    dimens::*,
    downloads::Asking,
    logging,
    media::{Items, Media, artists},
    microphone::Failure,
    recognition::{Match, Recognition, words as words_of},
    ui::*,
    updates, words,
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
                    .label(texts::name())
                    .w_full(),
            ))
            .action(button("cancel", texts::cancel()))
            .action(
                material_button("name-done", ButtonVariant::Text)
                    .child(action)
                    .disabled(app.typed_name(cx).is_none())
                    .on_click(ui.act(|app, _, cx| app.finish_name(cx))),
            )
    };
    match app.dialog {
        None => base,
        Some(Dialog::NewPlaylist { .. }) => name(texts::library_new_playlist(), texts::create()),
        Some(Dialog::RenamePlaylist(_)) => name(
            texts::playlist_rename_title(),
            texts::playlist_rename_save(),
        ),
        Some(Dialog::DeletePlaylist(kept)) => confirm(
            ui,
            "delete",
            texts::delete_title(app.library.title(kept)),
            texts::playlist_delete_message(),
            texts::delete(),
            move |app, _| app.delete_playlist(kept),
        ),
        Some(Dialog::DeleteFiles) => {
            let files = app.subject.clone();
            let (title, message) = match files.as_slice() {
                [file] => (
                    texts::delete_title(file.title()),
                    texts::delete_file_message(),
                ),
                _ => (
                    texts::delete_files_title(files.len() as u64),
                    texts::delete_files_message(),
                ),
            };
            confirm(
                ui,
                "delete",
                title,
                message,
                texts::delete(),
                move |app, cx| app.delete_files(files.clone(), cx),
            )
        }
        Some(Dialog::Unsubscribe) => {
            let channels = app.subject.clone();
            let count = channels.len() as u64;
            let (title, message) = match channels.as_slice() {
                [channel] => (
                    texts::subscriptions_unsubscribe_title(channel.title()),
                    texts::subscriptions_unsubscribe_message(),
                ),
                _ => (
                    texts::subscriptions_unsubscribe_channels_title(count),
                    texts::subscriptions_unsubscribe_channels_message(count),
                ),
            };
            confirm(
                ui,
                "person_remove",
                title,
                message,
                texts::subscriptions_unsubscribe(),
                move |app, cx| app.unsubscribe(&channels, cx),
            )
        }
        Some(Dialog::RemoveSubscriptions) => confirm(
            ui,
            "delete",
            texts::settings_remove_subscriptions_title().into(),
            texts::settings_remove_subscriptions_message(app.subscriptions.len() as u64),
            texts::remove(),
            SomeApp::remove_subscriptions,
        ),
        Some(Dialog::ClearHistory) => confirm(
            ui,
            "history",
            texts::settings_clear_search_history_title().into(),
            texts::settings_clear_search_history_message(),
            texts::clear(),
            |app, _| app.forget_searches(),
        ),
        Some(Dialog::Unpair) => {
            let name = app.sync.leaving.as_ref().map(|device| device.name.as_str());
            confirm(
                ui,
                "link_off",
                texts::sync_unpair_title().into(),
                texts::sync_unpair_message(name.unwrap_or_default()),
                texts::remove(),
                |app, _| app.unpair(),
            )
        }
        Some(Dialog::DiscardDetails) => confirm(
            ui,
            "edit_note",
            texts::media_discard_title().into(),
            app.bench
                .desk
                .sheet
                .as_ref()
                .map_or_else(String::new, |sheet| {
                    texts::media_discard_message(&sheet.name)
                }),
            texts::media_discard(),
            SomeApp::discard_details,
        ),
        Some(Dialog::AddToPlaylist) => base
            .width(400.)
            .headline(texts::playlist_add())
            .content(body(playlists(app, ui))),
        Some(Dialog::Quality) => base
            .width(480.)
            .headline(texts::track_download_video())
            .content(body(
                app.asking.as_ref().map_or_else(div, |it| qualities(it, ui)),
            ))
            .action(button("cancel", texts::cancel()))
            .action(
                material_button("quality-done", ButtonVariant::Text)
                    .child(texts::download())
                    .disabled(app.asking.as_ref().is_none_or(|it| it.choices.is_none()))
                    .on_click(ui.act(|app, _, cx| app.download_asked(cx))),
            ),
        Some(Dialog::AddFiles) => base
            .width(480.)
            .headline(texts::transfer_add_title())
            .supporting_text(texts::transfer_add_message())
            .content(body(super::transfer::choices(ui, "add")))
            .action(button("close-dialog", texts::close())),
        Some(Dialog::WriteText(_)) => base
            .width(480.)
            .headline(texts::transfer_write_title())
            .content(body(
                TextField::multi_line("written-text", &app.text_input)
                    .label(texts::transfer_write_label())
                    .w_full(),
            ))
            .action(button("cancel", texts::cancel()))
            .action(
                material_button("text-done", ButtonVariant::Text)
                    .child(texts::transfer_write_done())
                    .disabled(app.text_input.read(cx).value().trim().is_empty())
                    .on_click(ui.act(|app, _, cx| app.finish_text(cx))),
            ),
        Some(Dialog::StopTransfer(id)) => ask(
            ui,
            "cancel",
            texts::transfer_stop_title().into(),
            texts::transfer_stop_message(),
            [texts::transfer_stop_continue(), texts::transfer_stop()],
            move |app, _| app.finish_transfer(id),
        ),
        Some(Dialog::WhyFailed(failure)) => base
            .headline(texts::transfer_error())
            .supporting_text(super::transfer::reason(failure))
            .action(button("close-dialog", texts::close())),
        Some(Dialog::OpenReceived { id, index }) => {
            let path = app.transfers.saved(id, index).map(|saved| saved.path);
            let open = material_button("open-received", ButtonVariant::Text)
                .child(texts::transfer_open())
                .on_click(ui.act(move |app, _, cx| {
                    app.dialog = None;
                    app.open_received(id, index, cx);
                }));
            let show = material_button("show-received", ButtonVariant::Text)
                .child(texts::media_show_in_folder())
                .on_click(ui.act(move |app, _, cx| {
                    app.dialog = None;
                    if let Some(path) = &path {
                        cx.reveal_path(path);
                    }
                }));
            base.headline(texts::transfer_open_title())
                .supporting_text(texts::transfer_open_message())
                .action(open)
                .action(show)
                .action(button("close-dialog", texts::close()))
        }
        Some(Dialog::Report) => {
            let show = material_button("show-log", ButtonVariant::Text)
                .child(texts::about_show_log())
                .on_click(ui.act(|app, _, cx| {
                    app.dialog = None;
                    if let Some(log) = logging::file() {
                        cx.reveal_path(&log);
                    }
                }));
            let open = material_button("open-reports", ButtonVariant::Text)
                .child(texts::update_open())
                .on_click(ui.act(|app, _, cx| {
                    app.dialog = None;
                    cx.open_url(updates::REPORTS);
                }));
            base.width(480.)
                .icon(icon("bug_report"))
                .headline(texts::about_report())
                .supporting_text(texts::about_report_message())
                .action(button("cancel", texts::cancel()))
                .action(show)
                .action(open)
        }
        Some(Dialog::Recognition) => base.label(texts::recognition_button()).content(body(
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
    ask(ui, symbol, title, message, [texts::cancel(), action], done)
}

/// The same with what both buttons say, first the one that leaves everything as it is.
fn ask(
    ui: &Ui,
    symbol: &'static str,
    title: String,
    message: impl Into<SharedString>,
    [leave, action]: [&'static str; 2],
    done: impl Fn(&mut SomeApp, &mut Context<SomeApp>) + 'static,
) -> MaterialDialog {
    let close = ui.on(|app, _: &(), _, _| app.dialog = None);
    let cancel = material_button("cancel", ButtonVariant::Text)
        .child(leave)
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
            let new =
                icon_row("new-playlist", "add", texts::library_create_playlist()).corners(corners);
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
            texts::video_count(own.count as u64)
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

/// What is to be downloaded, and the qualities there are of it.
fn qualities(asking: &Asking, ui: &Ui) -> Div {
    let about = match asking.items.as_slice() {
        [media] => {
            let by = match media {
                Media::Song(song) => Some(artists(song)),
                Media::Video(video) => video.channel.clone().map(Into::into),
                _ => None,
            };
            let words = column()
                .flex_1()
                .min_w_0()
                .child(line(
                    TypeRole::TitleMedium,
                    ColorRole::ON_SURFACE,
                    media.title(),
                ))
                .children(
                    by.map(|by| line(TypeRole::BodyMedium, ColorRole::ON_SURFACE_VARIANT, by)),
                );
            row()
                .w_full()
                .gap(rem(ROW_LEADING_GAP))
                .child(row_cover(&Face::of(media), ROW_COVER))
                .child(words)
        }
        items => row().child(text(
            TypeRole::BodyMedium,
            ColorRole::ON_SURFACE_VARIANT,
            texts::video_count(items.len() as u64),
        )),
    };
    let choices = match &asking.choices {
        None => row()
            .w_full()
            .h(rem(160.))
            .justify_center()
            .child(LoadingIndicator::new("qualities", texts::loading())),
        Some(choices) => segments(choices.len(), |index, corners| {
            let (choice, picked) = (&choices[index], index == asking.picked);
            let symbol = if picked {
                "radio_button_checked"
            } else {
                "radio_button_unchecked"
            };
            let name = words::quality(&choice.name, choice.lines);
            let size = choice.size.map(words::size);
            let row = icon_row(("download-quality", index), symbol, name)
                .title_role(TypeRole::BodyLarge)
                .corners(corners)
                .selected(picked);
            match size {
                Some(size) => row.ending(text(
                    TypeRole::BodyMedium,
                    ColorRole::ON_SURFACE_VARIANT,
                    size,
                )),
                None => row,
            }
            .on_click(ui.act(move |app, _, _| {
                if let Some(asking) = &mut app.asking {
                    asking.picked = index;
                }
            }))
        }),
    };
    column().w_full().gap(rem(16.)).child(about).child(choices)
}

/// Listening to the music in the room, and what it turned out to be.
fn recognition(state: &Recognition, ui: &Ui) -> Div {
    const SIDE: f32 = 160.;
    let failed = |symbol| shaped_icon("recognition-failed", ShapeKind::SoftBurst, symbol, SIDE);
    let retry = || {
        choice("retry", ButtonVariant::Filled, "refresh", texts::retry())
            .on_click(ui.act(|app, _, cx| app.recognize(cx)))
    };
    let (picture, title, details, choices) = match state {
        Recognition::Listening => (
            listening(SIDE),
            texts::recognition_listening().into(),
            texts::recognition_listening_message().into(),
            Vec::new(),
        ),
        Recognition::Identifying => (
            row().size(rem(SIDE)).justify_center().child(
                LoadingIndicator::new("identifying", texts::recognition_identifying())
                    .contained(true)
                    .size(SIDE * 0.75),
            ),
            texts::recognition_identifying().into(),
            texts::recognition_identifying_message().into(),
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
            texts::recognition_not_found().into(),
            texts::recognition_not_found_message().into(),
            vec![retry()],
        ),
        Recognition::Unheard(Failure::Missing) => (
            failed("mic_off"),
            texts::recognition_no_microphone().into(),
            texts::recognition_no_microphone_message().into(),
            vec![retry()],
        ),
        Recognition::Unheard(Failure::Forbidden) => (
            failed("mic_off"),
            texts::recognition_microphone_error().into(),
            texts::recognition_microphone_blocked_message().into(),
            vec![
                retry(),
                choice(
                    "microphone-settings",
                    ButtonVariant::Tonal,
                    "settings",
                    texts::open_settings(),
                )
                .on_click(|_, _, cx| cx.open_url("ms-settings:privacy-microphone")),
            ],
        ),
        Recognition::Unheard(Failure::Other) => (
            failed("mic_off"),
            texts::recognition_microphone_error().into(),
            texts::recognition_microphone_error_message().into(),
            vec![retry()],
        ),
        Recognition::Failed => (
            failed("error"),
            texts::recognition_error().into(),
            texts::load_error_message().into(),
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
            texts::recognition_search(),
        )
        .on_click(ui.act(move |app, window, cx| {
            app.dialog = None;
            app.search_for(words.clone(), window, cx);
        }))
    };
    let play = choice(
        "play-found",
        ButtonVariant::Filled,
        "play_arrow",
        texts::recognition_play(),
    );
    let download = choice(
        "download-found",
        ButtonVariant::Tonal,
        "music_note",
        texts::track_download_music(),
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
