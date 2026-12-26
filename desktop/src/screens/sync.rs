use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;
use some_core::sync::{Link, Paired, Pairing, Step};

use super::transfer::{row_of, symbol, trouble_of};
use crate::{app::SomeApp, dimens::*, ui::*, words};

/// How large what stands over the words is.
const SIGN: f32 = 72.;
/// How large an icon button is, for what stands in its place.
const BUTTON: f32 = 40.;

/// Whether the paired devices get the same.
pub fn switch(app: &SomeApp, ui: &Ui) -> Row {
    icon_row("sync", "sync", texts::settings_sync())
        .details(texts::settings_sync_summary())
        .trailing(
            MaterialSwitch::new("sync-switch", texts::settings_sync())
                .show_label(false)
                .checked(app.sync.state.on)
                .icons(SwitchIcons::Selected)
                .on_change(ui.on(|app, on: &bool, _, _| app.set_sync(*on))),
        )
}

/// A paired device, and where it stands.
pub fn paired(ui: &Ui, index: usize, device: &Paired) -> Row {
    let syncs = device.link == Link::Syncing;
    let now = (device.link != Link::Away).then(|| {
        if syncs {
            let sign = LoadingIndicator::new(("syncing", index), texts::sync_syncing()).size(32.);
            let place = row().size(rem(BUTTON)).justify_center();
            return place.child(sign).into_any_element();
        }
        let id = device.id.clone();
        button(
            ("sync-now", index),
            "sync",
            texts::sync_now(),
            ui.act(move |app, _, _| app.sync_now(&id)),
        )
    });
    let leaving = device.clone();
    let unpair = button(
        ("unpair", index),
        "link_off",
        texts::sync_unpair(),
        ui.act(move |app, _, _| app.ask_to_unpair(leaving.clone())),
    );
    icon_row(("paired", index), symbol(device.kind), device.name.clone())
        .details(status(device))
        .failed(matches!(device.link, Link::Old { .. }))
        .trailing(row().gap(rem(ITEM_GAP)).children(now).child(unpair))
}

fn button(
    id: impl Into<ElementId>,
    symbol: &'static str,
    label: &'static str,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let id = id.into();
    let button = IconButton::new(id.clone(), icon(symbol), label)
        .variant(IconButtonVariant::Tonal)
        .on_click(on_click);
    tip(button, id, label).into_any_element()
}

/// How it stands with `device`, in words.
fn status(device: &Paired) -> String {
    let synced = device.synced.map(|at| at / 1000);
    match (device.link, synced) {
        (Link::Syncing, _) => texts::sync_syncing().into(),
        (Link::Old { here: true }, _) => texts::sync_old_here().into(),
        (Link::Old { here: false }, _) => texts::sync_old_there().into(),
        (Link::Away, Some(at)) => texts::sync_away_since(words::ago(at)),
        (Link::Here, Some(at)) if words::now() - at >= 60 => texts::sync_synced(words::ago(at)),
        (Link::Here, Some(_)) => texts::sync_just_now().into(),
        (Link::Away | Link::Here, None) => texts::sync_away().into(),
    }
}

/// Adding a device, or the wish of another one to be added, whatever page is open.
pub fn dialog(app: &SomeApp, ui: &Ui) -> MaterialDialog {
    let state = &app.sync.state;
    match &state.pairing {
        Some(pairing) => pair(pairing, ui),
        None if state.adding => search(app, ui),
        None => MaterialDialog::new("pairing").modal(false),
    }
}

fn end(app: &mut SomeApp) {
    app.add_device(false);
}

/// A dialog that ends what goes on when it is closed. That takes more than a press beside it, as the
/// other device waits too.
fn base(ui: &Ui, title: impl Into<SharedString>) -> MaterialDialog {
    let close = ui.on(move |app, _: &(), _, _| end(app));
    MaterialDialog::new("pairing")
        .modal(true)
        .dismiss_on_scrim(false)
        .on_dismiss(move |window, cx| close(&(), window, cx))
        .width(400.)
        .headline(title)
}

fn action(ui: &Ui, id: &'static str, label: &'static str, act: fn(&mut SomeApp)) -> MaterialButton {
    material_button(id, ButtonVariant::Text)
        .child(label)
        .on_click(ui.act(move |app, _, _| act(app)))
}

/// The devices that can be added.
fn search(app: &SomeApp, ui: &Ui) -> MaterialDialog {
    let around = &app.sync.state.around;
    let trouble = trouble_of(app, SIGN);
    let content = if let Some((sign, title, message)) = trouble {
        said(sign, title, message.map(SharedString::from))
    } else if around.is_empty() {
        said(
            waits("searching-devices", texts::transfer_searching()),
            texts::transfer_searching(),
            Some(texts::sync_searching_message().into()),
        )
    } else {
        let rows = segments(around.len(), |index, corners| {
            let id = around[index].id.clone();
            row_of(("add-device", index), &around[index])
                .corners(corners)
                .on_click(ui.act(move |app, _, _| app.pair(&id)))
        });
        div().w_full().px(rem(24.)).child(rows)
    };
    let dialog = base(ui, texts::sync_add()).content(content).action(action(
        ui,
        "cancel-adding",
        texts::cancel(),
        end,
    ));
    if app.transfers.failed {
        let retry = material_button("retry-network", ButtonVariant::Text)
            .child(texts::retry())
            .on_click(ui.act(|app, _, cx| app.join_nearby(cx)));
        return dialog.action(retry);
    }
    dialog
}

/// How the pairing with a device goes.
fn pair(pairing: &Pairing, ui: &Ui) -> MaterialDialog {
    let name = &pairing.device.name;
    let title = match (pairing.asked_there, &pairing.step) {
        (true, Step::Compare(_)) => texts::sync_asked(name),
        _ => texts::sync_pair_with(name),
    };
    let dialog = base(ui, title);
    let cancel = || action(ui, "cancel-pairing", texts::cancel(), end);
    let over = |sign, title, message: String| {
        let content = said(sign, title, Some(message.into()));
        let dialog = base(ui, texts::sync_pair_with(name)).content(content);
        if pairing.asked_there {
            return dialog.action(action(ui, "close-pairing", texts::close(), end));
        }
        let again = pairing.device.id.clone();
        let retry = material_button("pair-again", ButtonVariant::Text)
            .child(texts::retry())
            .on_click(ui.act(move |app, _, _| app.pair(&again)));
        dialog.action(cancel()).action(retry)
    };
    match &pairing.step {
        Step::Asking => {
            let waiting = texts::sync_waiting();
            let content = said(waits("asking-device", waiting), waiting, None);
            dialog.content(content).action(cancel())
        }
        Step::Waiting => {
            let waiting = texts::sync_waiting();
            let message = texts::sync_waiting_message(name);
            let sign = waits("waiting-for-device", waiting);
            let content = said(sign, waiting, Some(message.into()));
            dialog.content(content).action(cancel())
        }
        Step::Compare(code) => {
            let leave = match pairing.asked_there {
                true => action(ui, "decline-pairing", texts::transfer_decline(), end),
                false => cancel(),
            };
            let message = text(
                TypeRole::BodyMedium,
                ColorRole::ON_SURFACE_VARIANT,
                texts::sync_compare(name),
            );
            let content = column()
                .w_full()
                .px(rem(24.))
                .gap(rem(16.))
                .child(digits(code))
                .child(message.text_center());
            dialog.content(content).action(leave).action(action(
                ui,
                "agree-to-pair",
                texts::sync_pair(),
                SomeApp::agree_to_pair,
            ))
        }
        Step::Failed => over(
            shaped_icon("pairing-failed", ShapeKind::Cookie9Sided, "link_off", SIGN),
            texts::sync_failed(),
            texts::sync_failed_message(name),
        ),
        Step::Old { here } => {
            let (title, message) = match here {
                true => (
                    texts::sync_old_here(),
                    texts::sync_old_here_message().to_owned(),
                ),
                false => (texts::sync_old_there(), texts::sync_old_there_message(name)),
            };
            let sign = shaped_icon("pairing-old", ShapeKind::Cookie9Sided, "update", SIGN);
            over(sign, title, message)
        }
    }
}

/// The digits both devices show, in the two halves that `code` has.
fn digits(code: &str) -> Div {
    let half = |half: &str| {
        text(
            TypeRole::DisplayMedium,
            ColorRole::ON_PRIMARY_CONTAINER,
            half.to_owned(),
        )
    };
    row()
        .w_full()
        .justify_center()
        .gap(rem(16.))
        .py(rem(16.))
        .rounded(rem(CONTAINER_CORNER))
        .bg(color(ColorRole::PRIMARY_CONTAINER))
        .children(code.split(' ').map(half))
}

fn waits(id: &'static str, label: &'static str) -> Div {
    let sign = LoadingIndicator::new(id, label).contained(true).size(56.);
    row().size(rem(SIGN)).justify_center().child(sign)
}

/// A sign over what it stands for, in words.
fn said(sign: Div, title: &'static str, message: Option<SharedString>) -> Div {
    let words = column()
        .items_center()
        .gap(rem(4.))
        .child(text(TypeRole::TitleMedium, ColorRole::ON_SURFACE, title).text_center())
        .children(message.map(|message| {
            text(TypeRole::BodyMedium, ColorRole::ON_SURFACE_VARIANT, message).text_center()
        }));
    column()
        .w_full()
        .px(rem(24.))
        .items_center()
        .gap(rem(16.))
        .child(sign)
        .child(words)
}
