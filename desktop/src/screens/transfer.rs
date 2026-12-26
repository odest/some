use std::path::Path;

use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;
use some_core::nearby::{Device, End, Kind, Offered, Stage, Text, Transfer};

use crate::{
    app::{Dialog, Page, SomeApp},
    dimens::*,
    local::{self, Form, form},
    pictures::{self, picture},
    transfers::{Picked, What, status},
    ui::*,
    words,
};

/// How large the shape in an empty place is.
const SIGN: f32 = 96.;

/// How large an icon button is, for what stands in its place.
const BUTTON: f32 = 40.;

/// How high the places are where there is nothing yet.
const PLACE: f32 = 232.;

/// Sending files to the devices nearby, and receiving theirs, a side each. To send, the files are
/// picked first, and the device under them.
pub fn page(app: &SomeApp, ui: &Ui, window: &mut Window, cx: &mut App) -> Div {
    let receives = app.transfers.receives;
    let sides = [
        (false, "upload", texts::transfer_send()),
        (true, "download", texts::transfer_receive()),
    ];
    let sides = sides.map(|(value, symbol, label)| {
        let show = ui.act(move |app, _, _| app.transfers.receives = value);
        (value == receives, symbol, label, show)
    });
    let switcher = switcher("transfer-side", sides, window, cx);
    let parts = if receives {
        [arrivals(app, ui), Some(readiness(app, ui))]
    } else {
        [Some(selection(app, ui)), Some(devices(app, ui))]
    };
    let content = column()
        .gap(rem(GROUP_GAP))
        .children(parts.into_iter().flatten());
    let key = if receives { "receive" } else { "send" };
    let page = under_bar(
        page_bar(ui, texts::transfer_title(), Some(switcher), None),
        scroll_page(ui, key, 0., content),
    );
    takes_files(ui, page)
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
        let content = column().p(rem(16.)).child(choices(ui, "pick"));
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

/// The buttons that pick something to send, `from` one of the places that have them.
pub fn choices(ui: &Ui, from: &'static str) -> Div {
    type Act = fn(&mut SomeApp, &mut Window, &mut Context<SomeApp>);
    let choices: [(&str, &str, Act); 4] = [
        ("description", texts::transfer_file(), |app, _, cx| {
            app.pick_files(false, cx)
        }),
        ("folder", texts::transfer_folder(), |app, _, cx| {
            app.pick_files(true, cx)
        }),
        ("subject", texts::transfer_message(), |app, window, cx| {
            app.write_text(None, window, cx)
        }),
        ("content_paste", texts::transfer_paste(), |app, _, cx| {
            app.paste(cx)
        }),
    ];
    row()
        .w_full()
        .gap(rem(ITEM_GAP))
        .children(choices.map(|(symbol, label, act)| {
            let ink = ColorRole::ON_SECONDARY_CONTAINER;
            column()
                .relative()
                .flex_1()
                .min_w_0()
                .h(rem(80.))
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
        }))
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

fn file_row(id: impl Into<ElementId>, name: &str, size: u64) -> Row {
    icon_row(id, symbol_of(name), name.to_owned()).details(words::size(size))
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

fn symbol(kind: Kind) -> &'static str {
    match kind {
        Kind::Phone => "smartphone",
        Kind::Computer => "computer",
        Kind::Other => "devices_other",
    }
}

/// What keeps this computer from the others, if anything does.
fn trouble(app: &SomeApp, ui: &Ui) -> Option<Div> {
    if app.transfers.failed {
        let retry = primary_button("retry", ButtonVariant::Tonal)
            .child(texts::retry())
            .on_click(ui.act(|app, _, cx| app.join_nearby(cx)));
        let sign = shaped_icon("nearby-failed", ShapeKind::SoftBurst, "error", SIGN);
        return Some(place(sign, texts::transfer_failed(), None).child(retry));
    }
    app.transfers.state.offline.then(|| {
        let sign = shaped_icon("nearby-offline", ShapeKind::Ghostish, "wifi_off", SIGN);
        let message = texts::transfer_offline_message();
        place(sign, texts::transfer_offline(), Some(message.into()))
    })
}

/// The devices nearby, or why there are none.
fn devices(app: &SomeApp, ui: &Ui) -> Div {
    let devices = app.transfers.devices();
    let panel = if !devices.is_empty() && !app.transfers.failed {
        segments(devices.len(), |index, corners| {
            let device = &devices[index];
            device_row(ui, index, device, app.transfers.to(&device.id), corners)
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
    icon_button("refresh-devices", "refresh", texts::refresh(), refresh)
}

/// Whether others can send to this computer now, and what happens when they do.
fn readiness(app: &SomeApp, ui: &Ui) -> Div {
    trouble(app, ui).unwrap_or_else(|| {
        let sign = shaped_icon("nearby-ready", ShapeKind::Sunny, "computer", SIGN);
        let message = texts::transfer_ready_message(&app.transfers.name);
        place(sign, texts::transfer_ready(), Some(message.into()))
    })
}

/// What others send, and what they have sent.
fn arrivals(app: &SomeApp, ui: &Ui) -> Option<Div> {
    let incoming: Vec<&Transfer> = app.transfers.incoming().collect();
    (!incoming.is_empty()).then(|| {
        segments(incoming.len(), |index, corners| {
            received(app, ui, incoming[index], corners)
        })
    })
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
        .min_h(rem(PLACE))
        .items_center()
        .justify_center()
        .p(rem(24.))
        .gap(rem(16.))
        .rounded(rem(CONTAINER_CORNER))
        .bg(color(ColorRole::SURFACE_CONTAINER))
        .child(sign)
        .child(words)
}

/// How far a transfer has come, under what is said about it.
fn bar(transfer: &Transfer) -> Option<Div> {
    let value = match transfer.stage {
        Stage::Asking => None,
        Stage::Moving => Some(transfer.progress()),
        Stage::Ended(_) => return None,
    };
    let id = ElementId::from(("transfer-progress", transfer.id));
    let (said, _) = status(transfer);
    let bar = LinearProgress::new(id, said).wavy().value(value);
    Some(div().w_full().pt(rem(8.)).child(bar))
}

fn stop_button(ui: &Ui, id: u64) -> AnyElement {
    icon_button(
        ("stop-transfer", id),
        "close",
        texts::stop(),
        ui.act(move |app, _, _| app.stop_transfer(id)),
    )
}

/// A device to send to, which also says how that goes. It takes files that are dropped on it.
fn device_row(
    ui: &Ui,
    index: usize,
    device: &Device,
    last: Option<&Transfer>,
    corners: Corners<Pixels>,
) -> Div {
    let picture = art(None, &device.id, symbol(device.kind), ROW_COVER);
    let mut row = Row::new(("device", index), device.name.clone(), picture).corners(corners);
    let said = last.map(status);
    let (details, failed) =
        said.unwrap_or_else(|| (device.model.clone().unwrap_or_default(), false));
    if !details.is_empty() {
        row = row.details(details);
    }
    row = row.failed(failed);
    let moving = last.filter(|last| !last.has_ended());
    if let Some(moving) = moving {
        let row = row.trailing(stop_button(ui, moving.id));
        return row.below(bar(moving)).still();
    }
    let is_done = last.is_some_and(|last| last.stage == Stage::Ended(End::Done)) && !failed;
    let sign = match is_done {
        true => glyph(filled("check_circle"), 24., ColorRole::PRIMARY),
        false => glyph(icon("send"), 24., ColorRole::ON_SURFACE_VARIANT),
    };
    let (sent_to, dropped_on) = (device.clone(), device.clone());
    row.ending(div().px(rem(8.)).child(sign))
        .on_click(ui.act(move |app, _, cx| app.send_picked(&sent_to, cx)))
        .drag_over::<ExternalPaths>(|style, _, _, _| {
            style.bg(color(ColorRole::SECONDARY_CONTAINER))
        })
        .on_drop(ui.on(move |app, paths: &ExternalPaths, _, cx| {
            app.drop_on(&dropped_on, paths, cx);
        }))
}

/// What another device sends, or where it is once it is there.
fn received(app: &SomeApp, ui: &Ui, transfer: &Transfer, corners: Corners<Pixels>) -> Div {
    let (id, device) = (transfer.id, &transfer.device);
    let (details, failed) = status(transfer);
    let picture = art(None, &device.id, symbol(device.kind), ROW_COVER);
    let line = Row::new(("received", id), device.name.clone(), picture)
        .corners(corners)
        .details(details)
        .failed(failed);
    if !transfer.has_ended() {
        return line
            .trailing(stop_button(ui, id))
            .below(bar(transfer))
            .still();
    }
    let saved = app.transfers.saved(id);
    let in_library = saved.iter().find_map(|saved| saved.section);
    let in_downloads = saved.iter().rfind(|saved| saved.section.is_none());
    let button = |id: ElementId, symbol, label| {
        material_button(id, ButtonVariant::Tonal)
            .icon(icon(symbol))
            .child(label)
    };
    let library = in_library.map(|section| {
        button(
            ("show-library", id).into(),
            "folder",
            texts::transfer_in_library(),
        )
        .on_click(ui.act(move |app, _, _| app.show_in_library(section)))
    });
    let downloads = in_downloads.map(|saved| {
        let path = saved.path.clone();
        button(
            ("show-downloads", id).into(),
            "download",
            texts::transfer_in_downloads(),
        )
        .on_click(move |_, _, cx| cx.reveal_path(&path))
    });
    let has_any = library.is_some() || downloads.is_some();
    let places = has_any.then(|| {
        row()
            .gap(rem(ITEM_GAP))
            .flex_wrap()
            .pt(rem(12.))
            .children(library)
            .children(downloads)
    });
    let close = icon_button(
        ("forget-transfer", id),
        "close",
        texts::close(),
        ui.act(move |app, _, _| app.forget_transfer(id)),
    );
    line.trailing(close).below(places).still()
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
        .child(art(None, &device.id, symbol(device.kind), ROW_COVER))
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
    match state.texts.first().filter(|_| state.offer.is_none()) {
        Some(text) => message(text, ui),
        None => offer(app, ui),
    }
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
    let content = column()
        .w_full()
        // The room of a headline, which it has none of.
        .mt(rem(-16.))
        .px(rem(24.))
        .gap(rem(16.))
        .child(sender(&message.from))
        .child(text(TypeRole::BodyLarge, ColorRole::ON_SURFACE, title))
        .child(words);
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
    let dialog = MaterialDialog::new("message")
        .modal(true)
        .dismiss_on_scrim(false)
        .on_dismiss(move |window, cx| close(&(), window, cx))
        .width(400.)
        .label(message.from.name.clone())
        .content(content)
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
fn offer(app: &SomeApp, ui: &Ui) -> MaterialDialog {
    /// The files that are named. The others are only counted.
    const NAMED: usize = 50;
    let refuse = ui.on(|app, _: &(), _, _| app.refuse_offer());
    let dialog = MaterialDialog::new("offer")
        .modal(app.transfers.state.offer.is_some())
        // A press that was meant for what lay there a moment ago mustn't decide.
        .dismiss_on_scrim(false)
        .on_dismiss(move |window, cx| refuse(&(), window, cx));
    let Some(offer) = &app.transfers.state.offer else {
        return dialog;
    };
    let (count, size) = (offer.files.len(), offer.size());
    let room = app.transfers.room.filter(|room| *room < size);
    let message = match room {
        Some(room) => texts::transfer_offer_full(words::size(size), words::size(room)),
        None => texts::transfer_offer_message().into(),
    };
    let ink = match room {
        Some(_) => ColorRole::ERROR,
        None => ColorRole::ON_SURFACE_VARIANT,
    };
    let named = &offer.files[..count.min(NAMED)];
    let files = segments(named.len(), |index, corners| {
        let Offered { name, size } = &named[index];
        file_row(("offered", index), name, *size)
            .corners(corners)
            .still()
    });
    let content = column()
        .w_full()
        .px(rem(24.))
        .gap(rem(16.))
        .child(text(TypeRole::BodyMedium, ink, message))
        .child(files)
        .children((count > NAMED).then(|| {
            let others = format!("+{}", texts::file_count((count - NAMED) as u64));
            text(TypeRole::BodyMedium, ColorRole::ON_SURFACE_VARIANT, others)
        }));
    dialog
        .width(440.)
        .icon(icon(symbol(offer.from.kind)))
        .headline(texts::transfer_offer(count as u64, &offer.from.name))
        .subtitle(words::size(size))
        .content(content)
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
