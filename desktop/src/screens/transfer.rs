use std::path::Path;

use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;
use some_core::nearby::{Device, End, Failure, Fate, Kind, Offer, Stage, Text, Transfer};

use crate::{
    app::{Dialog, Page, SomeApp},
    dimens::*,
    local::{self, Form, form},
    pictures::{self, picture},
    transfers::{Picked, Transfers, What, status},
    ui::*,
    words,
};

/// How large the shape in an empty place is.
const SIGN: f32 = 96.;

/// How large an icon button is, for what stands in its place.
const BUTTON: f32 = 40.;

/// Whether the card of a transfer says more about it than how far it is.
pub const DETAILS: &str = "transfer-details";

/// Sending files to the devices nearby: what is to be sent, and the devices under it.
pub fn page(app: &SomeApp, ui: &Ui) -> Div {
    let content = column()
        .gap(rem(GROUP_GAP))
        .child(selection(app, ui))
        .child(devices(app, ui));
    let page = under_bar(
        page_bar(ui, texts::transfer_title(), None, Some(about_here(app, ui))),
        scroll_page(ui, "transfer", 0., content),
    );
    takes_files(ui, page)
}

/// Tells what others see this computer as, and where they reach it.
fn about_here(app: &SomeApp, ui: &Ui) -> AnyElement {
    const KEY: &str = "about-here";
    let Transfers { state, name, .. } = &app.transfers;
    let mut facts = vec![(texts::transfer_name(), name.to_string())];
    if let Some(address) = state.addresses.first().filter(|_| state.visible) {
        facts.push((texts::transfer_address(), address.to_string()));
        facts.push((texts::transfer_port(), state.port.to_string()));
    }
    let open = app.open_menu == Some(KEY);
    let label = texts::transfer_about();
    info_button(ui, KEY, icon("info"), label, open, table(facts)).into_any_element()
}

/// `page` with files that are dropped anywhere on it being meant for what is to be sent.
fn takes_files(ui: &Ui, page: Div) -> Div {
    page.on_drop(ui.on(|app, paths: &ExternalPaths, _, cx| app.drop_files(paths, cx)))
}

/// All that was picked to be sent, to leave some of it out.
pub fn picked(app: &SomeApp, ui: &Ui) -> Div {
    let files = &app.transfers.files;
    let clear = material_button("clear-files", ButtonVariant::Text)
        .child(texts::transfer_remove_all())
        .on_click(ui.act(|app, _, _| app.remove_file(None)));
    let list = long_list(ui, "picked", files.len(), |index, corners| {
        let file = &files[index];
        let edit = matches!(file.what, What::Text(_)).then(|| {
            icon_button(
                ("edit-text", index),
                "edit",
                texts::transfer_edit(),
                ui.act(move |app, window, cx| app.write_text(Some(index), window, cx)),
            )
        });
        let remove = icon_button(
            ("remove-file", index),
            "close",
            texts::remove(),
            ui.act(move |app, _, _| app.remove_file(Some(index))),
        );
        Row::new(("picked", index), file.title(), thumb_of(file))
            .details(words::size(file.size))
            .corners(corners)
            .trailing(row().children(edit).child(remove))
            .still()
    });
    let content = column()
        .child(header(summary(files.len(), app.transfers.size())).child(clear))
        .child(list);
    let page = scroll_page(ui, "picked-files", 0., content);
    // The list can be longer than the window, which has to say where files go.
    let page = div()
        .relative()
        .size_full()
        .child(page)
        .children(ui.dragged.is_some().then(|| {
            let place = div().size_full().bg(color(ColorRole::SURFACE));
            let place = place.child(
                div()
                    .relative()
                    .size_full()
                    .rounded(rem(CONTAINER_CORNER))
                    .bg(color(ColorRole::SURFACE_CONTAINER))
                    .child(drop_here(texts::transfer_drop(), CONTAINER_CORNER)),
            );
            let place = place.px(rem(ui.inset())).pb(rem(24.));
            div().absolute().inset_0().child(place)
        }));
    takes_files(
        ui,
        under_bar(page_bar(ui, texts::transfer_picked(), None, None), page),
    )
}

/// A title over a panel, with buttons at its end.
fn titled(
    title: impl Into<SharedString>,
    buttons: Vec<AnyElement>,
    panel: impl IntoElement,
) -> Div {
    let buttons = row().gap(rem(4.)).mr(rem(-8.)).children(buttons);
    column().child(header(title).child(buttons)).child(panel)
}

fn icon_button(
    id: impl Into<ElementId>,
    symbol: &'static str,
    label: &'static str,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let id = id.into();
    let button = IconButton::new(id.clone(), icon(symbol), label).on_click(on_click);
    tip(button, id, label).into_any_element()
}

/// What is to be sent, or the buttons that pick something. Files are dropped here.
fn selection(app: &SomeApp, ui: &Ui) -> Div {
    let files = &app.transfers.files;
    if files.is_empty() {
        let content = column()
            .p(rem(16.))
            .child(choices(ui, "pick").flex_grow(1.));
        let card = drop_card(ui, texts::transfer_drop(), content);
        return titled(texts::transfer_picked(), Vec::new(), card);
    }
    let edit = material_button("edit-files", ButtonVariant::Text)
        .child(texts::transfer_edit())
        .on_click(ui.open(Page::PickedFiles));
    let add = material_button("add-files", ButtonVariant::Tonal)
        .icon(icon("add"))
        .child(texts::transfer_add())
        .on_click(ui.act(|app, _, _| app.ask(Dialog::AddFiles)));
    let buttons = row()
        .justify_end()
        .gap(rem(ITEM_GAP))
        .child(edit)
        .child(add);
    let content = column()
        .justify_between()
        .py(rem(16.))
        .child(
            text(
                TypeRole::TitleMedium,
                ColorRole::ON_SURFACE,
                summary(files.len(), app.transfers.size()),
            )
            .px(rem(16.)),
        )
        .child(strip(ui, files).pt(rem(12.)).pb(rem(16.)))
        .child(buttons.px(rem(16.)));
    let clear = icon_button(
        "clear-files",
        "close",
        texts::clear(),
        ui.act(|app, _, _| app.remove_file(None)),
    );
    let card = drop_card(ui, texts::transfer_drop(), content);
    titled(texts::transfer_picked(), vec![clear], card)
}

/// The buttons that pick something to send, `from` one of the places that have them. On a narrow page
/// they are in two rows, each where the phone's page has it. They fill the room there is.
pub fn choices(ui: &Ui, from: &'static str) -> Div {
    type Act = fn(&mut SomeApp, &mut Window, &mut Context<SomeApp>);
    let choices: [(&'static str, &'static str, Act); 4] = [
        ("description", texts::transfer_file(), |app, _, cx| {
            app.pick_files(false, cx)
        }),
        ("content_paste", texts::transfer_paste(), |app, _, cx| {
            app.paste(cx)
        }),
        ("subject", texts::transfer_message(), |app, window, cx| {
            app.write_text(None, window, cx)
        }),
        ("folder", texts::transfer_folder(), |app, _, cx| {
            app.pick_files(true, cx)
        }),
    ];
    let button = |&(symbol, label, act): &(&'static str, &'static str, Act)| {
        let ink = ColorRole::ON_SECONDARY_CONTAINER;
        column()
            .relative()
            .flex_1()
            .min_w_0()
            .min_h(rem(80.))
            .px(rem(4.))
            .items_center()
            .justify_center()
            .gap(rem(4.))
            .rounded(rem(CONTAINER_CORNER))
            .bg(color(ColorRole::SECONDARY_CONTAINER))
            .child(tap(
                (ElementId::from(from), symbol),
                label,
                all(CONTAINER_CORNER),
                ui.act(act),
            ))
            .child(glyph(icon(symbol), 24., ink))
            .child(
                text(TypeRole::LabelLarge, ink, label)
                    .max_w_full()
                    .truncate(),
            )
    };
    let in_a_row = if ui.width < EXPANDED {
        2
    } else {
        choices.len()
    };
    let rows = choices.chunks(in_a_row).map(|row| {
        // Not `row()`, whose items are only as high as they have to be.
        let buttons = row.iter().map(button);
        div()
            .flex()
            .flex_grow(1.)
            .gap(rem(ITEM_GAP))
            .children(buttons)
    });
    column().w_full().gap(rem(ITEM_GAP)).children(rows)
}

/// Pictures of `files` side by side, as many as anybody looks through this way.
fn strip(ui: &Ui, files: &[Picked]) -> Div {
    const KEY: &str = "picked-strip";
    const MOST: usize = 100;
    let scroller = ui.shelf_scroll(KEY);
    let shown = files.len().min(MOST);
    let others = (files.len() > shown).then(|| {
        let count = format!("+{}", files.len() - shown);
        tile().child(text(
            TypeRole::LabelLarge,
            ColorRole::ON_SECONDARY_CONTAINER,
            count,
        ))
    });
    let thumbs = div()
        .id(KEY)
        .flex()
        .gap(rem(ITEM_GAP))
        .px(rem(16.))
        .overflow_x_scroll()
        .restrict_scroll_to_axis()
        .track_scroll(&scroller.handle)
        .children(
            (0..shown)
                .map(|index| ui.lazy(KEY, 0, index, Some(ROW_COVER), || thumb_of(&files[index]))),
        )
        .children(others);
    let strip = div().relative().w_full().child(thumbs);
    column().child(strip.child(scroller.drag(ROW_COVER + ITEM_GAP)))
}

/// What stands for a file where it has no picture.
fn tile() -> Div {
    row()
        .relative()
        .size(rem(ROW_COVER))
        .flex_shrink_0()
        .justify_center()
        .rounded(rem(COVER_CORNER))
        .bg(color(ColorRole::SECONDARY_CONTAINER))
}

fn thumb_of(file: &Picked) -> Div {
    match file.what {
        What::Text(_) => tile().child(glyph(
            icon("subject"),
            24.,
            ColorRole::ON_SECONDARY_CONTAINER,
        )),
        _ => thumb(&file.name, file.path()),
    }
}

/// The picture of the file `name`, which is at `path` if it is on this computer, or its kind.
fn thumb(name: &str, path: Option<&Path>) -> Div {
    let path = path.filter(|path| form(path).is_some());
    let picture = path.map(|path| {
        let corners = Corners::all(COVER_CORNER);
        let shown = picture(Some(&local::picture(path)), pictures::Form::Over, corners);
        div().absolute().inset_0().child(shown)
    });
    let symbol = glyph(
        icon(symbol_of(name)),
        24.,
        ColorRole::ON_SECONDARY_CONTAINER,
    );
    tile().child(symbol).children(picture)
}

/// How many files there are, and how large they are together.
fn summary(count: usize, size: u64) -> String {
    format!(
        "{} · {}",
        texts::file_count(count as u64),
        words::size(size)
    )
}

/// The symbol of a file with this `name`.
fn symbol_of(name: &str) -> &'static str {
    match form(Path::new(name)) {
        Some(Form::Song) => "music_note",
        Some(Form::Video) => "movie",
        Some(Form::Picture) => "image",
        None => "description",
    }
}

pub fn symbol(kind: Kind) -> &'static str {
    match kind {
        Kind::Phone => "smartphone",
        Kind::Computer => "computer",
        Kind::Other => "devices_other",
    }
}

/// What keeps this computer from the others, if anything does: a sign as large as `side`, and its
/// words.
pub fn trouble_of(app: &SomeApp, side: f32) -> Option<(Div, &'static str, Option<&'static str>)> {
    if app.transfers.failed {
        let sign = shaped_icon("nearby-failed", ShapeKind::SoftBurst, "error", side);
        return Some((sign, texts::transfer_failed(), None));
    }
    app.transfers.state.offline.then(|| {
        let sign = shaped_icon("nearby-offline", ShapeKind::Ghostish, "wifi_off", side);
        let message = texts::transfer_offline_message();
        (sign, texts::transfer_offline(), Some(message))
    })
}

fn trouble(app: &SomeApp, ui: &Ui) -> Option<Div> {
    let retry = app.transfers.failed.then(|| {
        primary_button("retry", ButtonVariant::Tonal)
            .child(texts::retry())
            .on_click(ui.act(|app, _, cx| app.join_nearby(cx)))
    });
    let (sign, title, message) = trouble_of(app, SIGN)?;
    Some(place(sign, title, message.map(Into::into)).children(retry))
}

/// The devices nearby, or why there are none.
fn devices(app: &SomeApp, ui: &Ui) -> Div {
    let devices = app.transfers.devices();
    let panel = if !devices.is_empty() && !app.transfers.failed {
        segments(devices.len(), |index, corners| {
            let device = &devices[index];
            device_row(ui, index, device, app.transfers.with(&device.id), corners)
        })
    } else {
        trouble(app, ui).unwrap_or_else(|| {
            let sign = row().size(rem(SIGN)).justify_center().child(
                LoadingIndicator::new("searching-devices", texts::transfer_searching())
                    .contained(true)
                    .size(72.),
            );
            let message = texts::transfer_searching_message();
            place(sign, texts::transfer_searching(), Some(message.into()))
        })
    };
    let refresh = (!app.transfers.failed).then(|| refresh_button(app, ui));
    let refresh = refresh.into_iter().collect();
    titled(texts::transfer_devices(), refresh, panel)
}

/// Looks for the devices at every address, or shows that this goes on.
fn refresh_button(app: &SomeApp, ui: &Ui) -> AnyElement {
    if app.transfers.state.refreshing {
        let sign = LoadingIndicator::new("refreshing-devices", texts::refreshing()).size(32.);
        let place = row().size(rem(BUTTON)).justify_center();
        return place.child(sign).into_any_element();
    }
    let refresh = ui.act(|app, _, cx| app.refresh_devices(cx));
    icon_button("refresh-devices", "sync", texts::transfer_search(), refresh)
}

/// A panel that says in words how it is, where there is nothing else to show.
fn place(sign: Div, title: &'static str, message: Option<SharedString>) -> Div {
    let words = column()
        .items_center()
        .gap(rem(4.))
        .child(text(TypeRole::TitleMedium, ColorRole::ON_SURFACE, title).text_center())
        .children(message.map(|message| {
            text(TypeRole::BodyMedium, ColorRole::ON_SURFACE_VARIANT, message).text_center()
        }));
    column()
        .w_full()
        .min_h(rem(PANEL_HEIGHT))
        .items_center()
        .justify_center()
        .p(rem(16.))
        .gap(rem(16.))
        .rounded(rem(CONTAINER_CORNER))
        .bg(color(ColorRole::SURFACE_CONTAINER))
        .child(sign)
        .child(words)
}

/// The picture of a device.
fn device_picture(id: &str, kind: Kind) -> Div {
    let shape = MaterialShape::new(ElementId::from(id.to_owned()), pictures::shape(id));
    let shape = shape.size(ROW_COVER).color(ColorRole::SECONDARY_CONTAINER);
    let ink = ColorRole::ON_SECONDARY_CONTAINER;
    let symbol = glyph(filled(symbol(kind)), 24., ink);
    div()
        .relative()
        .size(rem(ROW_COVER))
        .flex_shrink_0()
        .child(shape)
        .child(row().absolute().inset_0().justify_center().child(symbol))
}

/// `device` as a row, which says what kind it is.
pub fn row_of(id: impl Into<ElementId>, device: &Device) -> Row {
    let row = Row::new(
        id,
        device.name.clone(),
        device_picture(&device.id, device.kind),
    );
    match &device.model {
        Some(model) => row.details(model.clone()),
        None => row,
    }
}

/// A device to send to, or how what goes on with it goes. It takes files that are dropped on it.
fn device_row(
    ui: &Ui,
    index: usize,
    device: &Device,
    moving: Option<&Transfer>,
    corners: Corners<Pixels>,
) -> Div {
    let line = row_of(("device", index), device).corners(corners);
    if let Some(moving) = moving {
        let sign = glyph(icon("chevron_right"), 24., ColorRole::ON_SURFACE_VARIANT);
        return line
            .details(status(moving).0)
            .ending(div().px(rem(8.)).child(sign))
            .on_click(ui.open(Page::Moving(moving.id)));
    }
    let sign = glyph(icon("send"), 24., ColorRole::ON_SURFACE_VARIANT);
    let (sent_to, dropped_on) = (device.clone(), device.clone());
    line.ending(div().px(rem(8.)).child(sign))
        .on_click(ui.act(move |app, _, cx| app.send_picked(&sent_to, cx)))
        .drag_over::<ExternalPaths>(|style, _, _, _| {
            style.bg(color(ColorRole::SECONDARY_CONTAINER))
        })
        .on_drop(ui.on(move |app, paths: &ExternalPaths, _, cx| {
            app.drop_on(&dropped_on, paths, cx);
        }))
}

/// The transfer `id`, from when it is offered until the user is done with it.
pub fn moving(app: &SomeApp, ui: &Ui, id: u64) -> Div {
    let Some(transfer) = app.transfers.transfer(id) else {
        return div();
    };
    let is_done = transfer.stage == Stage::Ended(End::Done);
    if transfer.has_begun() || is_done {
        files_moving(app, ui, transfer)
    } else {
        asking(app, ui, transfer)
    }
}

/// The two devices while the other one is asked, and what it said if it doesn't want anything.
fn asking(app: &SomeApp, ui: &Ui, transfer: &Transfer) -> Div {
    let id = transfer.id;
    let here = Device {
        id: app.transfers.name.to_string(),
        name: app.transfers.name.to_string(),
        model: Some("Windows".into()),
        kind: Kind::Computer,
        runs_some: true,
    };
    let arrow = glyph(icon("arrow_downward"), 24., ColorRole::ON_SURFACE_VARIANT);
    let arrow = row().w_full().h(rem(56.)).justify_center().child(arrow);
    let (said, ink) = match transfer.stage {
        Stage::Ended(End::Refused) => (
            texts::transfer_asking_declined().to_owned(),
            ColorRole::ERROR,
        ),
        Stage::Ended(End::Busy) => (texts::transfer_asking_busy().to_owned(), ColorRole::ERROR),
        Stage::Ended(_) => (status(transfer).0, ColorRole::ERROR),
        _ => (status(transfer).0, ColorRole::ON_SURFACE),
    };
    let button = primary_button("leave-transfer", ButtonVariant::Tonal);
    let button = match transfer.has_ended() {
        true => button.child(texts::close()),
        false => button.icon(icon("close")).child(texts::cancel()),
    };
    let foot = column()
        .flex_1()
        .items_center()
        .justify_end()
        .gap(rem(16.))
        .pt(rem(32.))
        .child(text(TypeRole::BodyLarge, ink, said).text_center())
        .child(button.on_click(ui.act(move |app, _, _| app.finish_transfer(id))));
    let content = column()
        .child(row_of("this-device", &here).still())
        .child(arrow)
        .child(row_of("asked-device", &transfer.device).still())
        .child(foot);
    under_bar(
        page_bar(ui, texts::transfer_asking_title(), None, None),
        scroll_page(ui, "asking", 0., content),
    )
}

/// How far a transfer is, over what becomes of each of its files.
fn files_moving(app: &SomeApp, ui: &Ui, transfer: &Transfer) -> Div {
    let title = match transfer.sending {
        true => texts::transfer_sending_title(),
        false => texts::transfer_receiving_title(),
    };
    // It stays while the files are scrolled under it.
    let bar = column()
        .w_full()
        .flex_shrink_0()
        .child(page_bar(ui, title, None, None))
        .child(
            div()
                .px(rem(ui.inset()))
                .pb(rem(ITEM_GAP))
                .child(total(app, ui, transfer)),
        );
    let files = long_list(ui, "moving", transfer.count(), |index, corners| {
        moving_row(app, ui, transfer, index, corners)
    });
    let content = column()
        .pt(rem(GROUP_GAP - ITEM_GAP))
        .child(header(texts::transfer_files()))
        .child(files);
    under_bar(bar, scroll_page(ui, "moving-files", 0., content))
}

/// How far all the files of a transfer are together.
fn total(app: &SomeApp, ui: &Ui, transfer: &Transfer) -> Div {
    let id = transfer.id;
    let title = match transfer.stage {
        Stage::Moving => match transfer.seconds_left() {
            Some(left) => texts::transfer_total_left(words::length(left)),
            None => texts::transfer_total().into(),
        },
        Stage::Ended(End::Done) if transfer.failed() > 0 => {
            texts::transfer_finished_errors().into()
        }
        Stage::Ended(End::Done) => texts::transfer_finished().into(),
        _ => status(transfer).0,
    };
    let bar = LinearProgress::new("transfer-total", title.clone());
    let bar = match transfer.stage {
        Stage::Asking => bar.wavy(),
        Stage::Moving => bar.wavy().value(Some(transfer.progress())),
        Stage::Ended(_) => bar.value(Some(transfer.progress())),
    };
    let detailed = app.is_on(DETAILS);
    let facts = detailed.then(|| {
        let mut facts = vec![
            (texts::transfer_device(), transfer.device.name.clone()),
            (
                texts::transfer_files(),
                format!("{} / {}", transfer.arrived(), transfer.count()),
            ),
            (
                texts::transfer_size(),
                format!(
                    "{} / {}",
                    words::size(transfer.moved()),
                    words::size(transfer.size())
                ),
            ),
        ];
        if transfer.stage == Stage::Moving {
            let speed = texts::transfer_speed_value(words::size(transfer.speed));
            facts.push((texts::transfer_speed(), speed));
        }
        table(facts).pt(rem(12.))
    });
    let (symbol, label) = match detailed {
        true => ("expand_less", texts::transfer_details_hide()),
        false => ("expand_more", texts::transfer_details()),
    };
    let more = material_button(DETAILS, ButtonVariant::Text)
        .icon(icon(symbol))
        .child(label)
        .on_click(ui.act(|app, _, _| app.toggle(DETAILS)));
    let leave = match transfer.has_ended() {
        true => material_button("finish-transfer", ButtonVariant::Filled)
            .child(texts::transfer_done())
            .on_click(ui.act(move |app, _, _| app.finish_transfer(id))),
        false => material_button("stop-transfer", ButtonVariant::Tonal)
            .icon(icon("close"))
            .child(texts::cancel())
            .on_click(ui.act(move |app, _, _| app.ask(Dialog::StopTransfer(id)))),
    };
    column()
        .w_full()
        .p(rem(16.))
        .rounded(rem(CONTAINER_CORNER))
        .bg(color(ColorRole::SURFACE_CONTAINER))
        .child(text(TypeRole::TitleMedium, ColorRole::ON_SURFACE, title))
        .child(div().w_full().pt(rem(12.)).child(bar))
        .children(facts)
        .child(
            row()
                .justify_end()
                .gap(rem(ITEM_GAP))
                .pt(rem(16.))
                .child(more)
                .child(leave),
        )
}

/// What the `facts` are and what they say, in two columns.
fn table(facts: Vec<(&'static str, String)>) -> Div {
    let (names, values): (Vec<_>, Vec<_>) = facts.into_iter().unzip();
    let lines =
        |ink: ColorRole| move |said: SharedString| text(TypeRole::BodyMedium, ink, said).truncate();
    let names = names.into_iter().map(SharedString::from);
    let values = values.into_iter().map(SharedString::from);
    let side = || column().gap(rem(4.));
    row()
        .w_full()
        .gap(rem(16.))
        .child(
            side()
                .flex_shrink_0()
                .children(names.map(lines(ColorRole::ON_SURFACE_VARIANT))),
        )
        .child(
            side()
                .min_w_0()
                .children(values.map(lines(ColorRole::ON_SURFACE))),
        )
}

/// What becomes of the file at `index` of a transfer.
fn moving_row(
    app: &SomeApp,
    ui: &Ui,
    transfer: &Transfer,
    index: usize,
    corners: Corners<Pixels>,
) -> Div {
    let (id, file) = (transfer.id, &transfer.files[index]);
    let saved = app.transfers.saved(id, index);
    let (title, picture) = match app.transfers.sent(id, index) {
        Some(sent) => (sent.title(), thumb_of(sent)),
        None => {
            let name = file.name.rsplit('/').next().unwrap_or_default();
            let path = saved.as_ref().map(|saved| saved.path.as_path());
            (name.to_owned().into(), thumb(name, path))
        }
    };
    let line = Row::new(("moving", index), title, picture).corners(corners);
    let size = words::size(file.size);
    match file.fate {
        Fate::Waiting => line
            .details(format!("{size} · {}", texts::transfer_queued()))
            .still(),
        Fate::Unwanted => line.details(texts::transfer_skipped()).still(),
        Fate::Moving => {
            let bar = LinearProgress::new(("file-progress", index), file.name.to_string())
                .wavy()
                .value(Some(file.progress()));
            let bar = row()
                .w_full()
                .h(rem(20.))
                .gap(rem(16.))
                .child(div().flex_1().min_w_0().child(bar))
                .child(text(
                    TypeRole::BodyMedium,
                    ColorRole::ON_SURFACE_VARIANT,
                    size,
                ));
            line.below(Some(bar)).still()
        }
        Fate::Arrived => {
            let sign = glyph(filled("check_circle"), 24., ColorRole::PRIMARY);
            let line = line.details(size).ending(div().px(rem(8.)).child(sign));
            match saved {
                Some(_) => line
                    .on_click(ui.act(move |app, _, _| app.ask(Dialog::OpenReceived { id, index }))),
                None => line.still(),
            }
        }
        Fate::Failed(failure) => {
            let again = (transfer.sending && transfer.has_ended()).then(|| {
                icon_button(
                    ("send-again", index),
                    "refresh",
                    texts::retry(),
                    ui.act(move |app, _, cx| app.send_again(id, index, cx)),
                )
            });
            let why = ui.act(move |app, _, _| app.ask(Dialog::WhyFailed(failure)));
            let error = row()
                .relative()
                .self_start()
                .h(rem(20.))
                .gap(rem(4.))
                .child(text(
                    TypeRole::BodyMedium,
                    ColorRole::ERROR,
                    texts::transfer_error(),
                ))
                .child(glyph(filled("info"), 18., ColorRole::ERROR))
                .child(tap(
                    ("why-failed", index),
                    texts::transfer_error_details(),
                    all(10.),
                    why,
                ));
            let line = line.below(Some(error));
            match again {
                Some(again) => line.trailing(again).still(),
                None => line.still(),
            }
        }
    }
}

/// Why a file didn't arrive.
pub fn reason(failure: Failure) -> &'static str {
    match failure {
        Failure::Unread => texts::transfer_error_unread(),
        Failure::Untaken => texts::transfer_error_untaken(),
        Failure::Unsaved => texts::transfer_error_unsaved(),
        Failure::Damaged => texts::transfer_error_damaged(),
        Failure::Left => texts::transfer_error_left(),
    }
}

/// Who a dialog is about: the picture of `device` and its name.
fn sender(device: &Device) -> Div {
    let name = line(TypeRole::TitleLarge, ColorRole::ON_SURFACE, &device.name);
    let model = device.model.clone();
    let model = model.map(|it| line(TypeRole::BodyMedium, ColorRole::ON_SURFACE_VARIANT, it));
    let name = column().flex_1().min_w_0().child(name).children(model);
    row()
        .w_full()
        .gap(rem(ROW_LEADING_GAP))
        .child(device_picture(&device.id, device.kind))
        .child(name)
}

/// Whether `text` is an address to be opened and nothing else.
fn is_link(text: &str) -> bool {
    let starts = ["https://", "http://"]
        .iter()
        .any(|it| text.starts_with(it));
    starts && !text.contains(char::is_whitespace)
}

/// What other devices ask or say, whatever page is open.
pub fn addressed(app: &SomeApp, ui: &Ui) -> MaterialDialog {
    let state = &app.transfers.state;
    if let Some(asked) = &state.offer {
        return offer(app, asked, ui);
    }
    if let Some(gone) = &app.transfers.taken_back {
        return taken_back(&gone.from, ui);
    }
    match state.texts.first() {
        Some(text) => message(text, ui),
        None => MaterialDialog::new("offer").modal(false),
    }
}

/// A dialog about `device`, whose name takes the place of a headline over `content`. It doesn't go away
/// with a press that was meant for what lay there a moment ago.
fn from_device(
    id: &'static str,
    device: &Device,
    content: Div,
    close: impl Fn(&mut Window, &mut App) + 'static,
) -> MaterialDialog {
    let content = content
        .w_full()
        // The room of a headline, which it has none of.
        .mt(rem(-16.))
        .px(rem(24.));
    MaterialDialog::new(id)
        .modal(true)
        .dismiss_on_scrim(false)
        .on_dismiss(close)
        .width(400.)
        .label(device.name.clone())
        .content(content)
}

/// Who a dialog is from, and what it says.
fn says(device: &Device, said: impl Into<SharedString>) -> Div {
    column().gap(rem(16.)).child(sender(device)).child(text(
        TypeRole::BodyLarge,
        ColorRole::ON_SURFACE,
        said,
    ))
}

/// A text that another device has sent.
fn message(message: &Text, ui: &Ui) -> MaterialDialog {
    let (said, link) = (message.text.trim(), is_link(message.text.trim()));
    let close = ui.on(|app, _: &(), _, _| app.close_text());
    let title = match link {
        true => texts::transfer_link(),
        false => texts::transfer_text(),
    };
    let words = text(TypeRole::BodyLarge, ColorRole::ON_SURFACE, said.to_owned())
        .id("message")
        .w_full()
        .max_h(rem(240.))
        .overflow_y_scroll()
        .p(rem(16.))
        .rounded(rem(COVER_CORNER))
        .bg(color(ColorRole::SURFACE_CONTAINER_HIGHEST));
    let content = says(&message.from, title).child(words);
    let (copied, opened) = (message.text.clone(), said.to_owned());
    let copy = match link {
        true => ButtonVariant::Tonal,
        false => ButtonVariant::Filled,
    };
    let copy = material_button("copy-message", copy)
        .child(texts::transfer_copy())
        .on_click(ui.act(move |app, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
            app.close_text();
            app.say(texts::transfer_copied(), cx);
        }));
    let open = link.then(|| {
        material_button("open-message", ButtonVariant::Filled)
            .child(texts::transfer_open())
            .on_click(ui.act(move |app, _, cx| {
                cx.open_url(&opened);
                app.close_text();
            }))
    });
    let dialog = from_device("message", &message.from, content, move |window, cx| {
        close(&(), window, cx)
    })
    .action(
        material_button("close-message", ButtonVariant::Text)
            .child(texts::close())
            .on_click(ui.act(|app, _, _| app.close_text())),
    )
    .action(copy);
    match open {
        Some(open) => dialog.action(open),
        None => dialog,
    }
}

/// Asks whether the user wants what another device offers.
fn offer(app: &SomeApp, offer: &Offer, ui: &Ui) -> MaterialDialog {
    let refuse = ui.on(|app, _: &(), _, _| app.refuse_offer());
    let size = offer.size();
    let room = app.transfers.room.filter(|room| *room < size);
    let trouble = room.map(|room| {
        let said = texts::transfer_offer_full(words::size(size), words::size(room));
        text(TypeRole::BodyMedium, ColorRole::ERROR, said)
    });
    let count = offer.files.len() as u64;
    let content = says(&offer.from, texts::transfer_offer(count)).children(trouble);
    from_device("offer", &offer.from, content, move |window, cx| {
        refuse(&(), window, cx)
    })
    .action(
        material_button("refuse-offer", ButtonVariant::Text)
            .child(texts::transfer_decline())
            .on_click(ui.act(|app, _, _| app.refuse_offer())),
    )
    .action(
        material_button("accept-offer", ButtonVariant::Filled)
            .child(texts::transfer_accept())
            .disabled(room.is_some())
            .on_click(ui.act(|app, _, cx| app.accept_offer(cx))),
    )
}

/// Says that `device` doesn't offer anything any more.
fn taken_back(device: &Device, ui: &Ui) -> MaterialDialog {
    let close = ui.on(|app, _: &(), _, _| app.transfers.taken_back = None);
    let content = says(device, texts::transfer_offer_gone());
    from_device("offer-gone", device, content, move |window, cx| {
        close(&(), window, cx)
    })
    .action(
        material_button("close-offer", ButtonVariant::Tonal)
            .child(texts::close())
            .on_click(ui.act(|app, _, _| app.transfers.taken_back = None)),
    )
}
