//! The page of the tool that corrects what a song says about itself.

use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::SomeApp,
    details::{Field, Sheet},
    dimens::*,
    pictures::drawn,
    ui::*,
};

use super::bench::{card, file_name, trouble_line};

/// How large the cover is beside the fields, and over them. Beside them its card is as wide as the pane of
/// the other tools, and as high as the fields'.
const COVER: f32 = 304.;
const LOW_COVER: f32 = 112.;

/// The cover of the open song on one card, and on another its fields and what saves them.
pub fn editor(app: &SomeApp, ui: &Ui, sheet: &Sheet, cx: &App) -> Div {
    let file = file_name("music_note", &sheet.name);
    if ui.content() < TWO_PANES {
        let side = card()
            .flex_row()
            .items_center()
            .child(cover(app, ui, sheet, LOW_COVER))
            .child(cover_buttons(ui, sheet).flex_1().min_w_0());
        // What saves it should be seen without scrolling.
        let form = card()
            .child(fields(app, sheet))
            .child(foot(app, ui, sheet, cx))
            .child(file);
        return column().gap(rem(CARD_GAP)).child(side).child(form);
    }
    let side = card()
        .w_auto()
        .flex_shrink_0()
        .child(cover(app, ui, sheet, COVER))
        .child(cover_buttons(ui, sheet));
    let form = card()
        .flex_1()
        .min_w_0()
        .gap(rem(GROUP_GAP))
        .child(file)
        .child(fields(app, sheet))
        .child(foot(app, ui, sheet, cx).mt_auto());
    let panes = row()
        .items_stretch()
        .w_full()
        .gap(rem(CARD_GAP))
        .child(side)
        .child(form);
    column().child(panes)
}

/// The cover as it will be, `side` dp large, or the place for one. A click picks another.
fn cover(app: &SomeApp, ui: &Ui, sheet: &Sheet, side: f32) -> Div {
    let dragged = ui
        .dragged
        .as_ref()
        .and_then(|dragged| dragged.paths().first());
    let is_over = !sheet.saving && dragged.is_some_and(|path| app.takes_cover(path));
    let shown = match &sheet.cover {
        Some(cover) => div().child(drawn(cover.clone(), COVER_CORNER)),
        None => {
            let symbol = if sheet.is_covered() {
                "broken_image"
            } else {
                "add_photo_alternate"
            };
            let size = if side > LOW_COVER { 48. } else { 32. };
            row()
                .justify_center()
                .rounded(rem(COVER_CORNER))
                .bg(color(ColorRole::SURFACE_CONTAINER_HIGHEST))
                .child(glyph(icon(symbol), size, ColorRole::ON_SURFACE_VARIANT))
        }
    };
    let faded = if sheet.cover.is_some() { 0.24 } else { 0. };
    div()
        .relative()
        .flex_shrink_0()
        .size(rem(side))
        .child(
            shown
                .absolute()
                .inset_0()
                .when(is_over, |shown| shown.opacity(faded)),
        )
        .children(is_over.then(|| drop_here(texts::media_drop_cover(), COVER_CORNER)))
        .when(!sheet.saving, |frame| {
            frame.child(tap(
                "pick-cover",
                texts::media_cover_choose(),
                all(COVER_CORNER),
                ui.act(|app, _, cx| app.pick_cover(cx)),
            ))
        })
}

fn cover_buttons(ui: &Ui, sheet: &Sheet) -> Div {
    let choose = material_button("choose-cover", ButtonVariant::Tonal)
        .w_full()
        .icon(icon("add_photo_alternate"))
        .child(texts::media_cover_choose())
        .disabled(sheet.saving)
        .on_click(ui.act(|app, _, cx| app.pick_cover(cx)));
    let save = sheet.is_covered().then(|| {
        material_button("save-cover", ButtonVariant::Text)
            .w_full()
            .icon(icon("download"))
            .child(texts::media_cover_save())
            .disabled(sheet.saving)
            .on_click(ui.act(|app, _, cx| app.save_cover(cx)))
    });
    let remove = sheet.is_covered().then(|| {
        material_button("remove-cover", ButtonVariant::Text)
            .w_full()
            .icon(icon("delete"))
            .child(texts::media_cover_remove())
            .disabled(sheet.saving)
            .on_click(ui.act(|app, _, cx| app.remove_cover(cx)))
    });
    column()
        .gap(rem(ITEM_GAP))
        .child(choose)
        .children(save)
        .children(remove)
}

/// What can be typed. Only the two short ones, which belong together, share a row.
fn fields(app: &SomeApp, sheet: &Sheet) -> Div {
    let field = |field: Field| {
        let input = &app.bench.desk.fields[field as usize];
        div().w_full().min_w_0().child(
            TextField::new(field.id(), input)
                .w_full()
                .min_w_0()
                .outlined()
                .label(field.name())
                .disabled(sheet.saving),
        )
    };
    let numbers = row()
        .w_full()
        .gap(rem(12.))
        .child(field(Field::Year).flex_1())
        .child(field(Field::Track).flex_1());
    column()
        .w_full()
        .gap(rem(12.))
        .child(field(Field::Title))
        .child(field(Field::Artist))
        .child(field(Field::Album))
        .child(field(Field::AlbumArtist))
        .child(numbers)
}

/// What saves it, and how that went.
fn foot(app: &SomeApp, ui: &Ui, sheet: &Sheet, cx: &App) -> Div {
    let state = if sheet.saving {
        let sign = LoadingIndicator::new("saving-details", texts::media_saving()).size(32.);
        let words = text(
            TypeRole::BodyMedium,
            ColorRole::ON_SURFACE_VARIANT,
            texts::media_saving(),
        );
        Some(row().gap(rem(ITEM_GAP)).child(sign).child(words))
    } else {
        sheet.failure.map(|failure| trouble_line(failure.words()))
    };
    let can_save = !sheet.saving && app.bench.desk.is_changed(cx);
    let save = primary_button("save-details", ButtonVariant::Filled)
        .icon(icon("check"))
        .child(texts::media_details_save())
        .disabled(!can_save)
        .on_click(ui.act(|app, _, cx| app.save_details(cx)));
    if ui.content() < TWO_PANES {
        let foot = column().w_full().gap(rem(12.));
        return foot.children(state).child(save.w_full());
    }
    row()
        .w_full()
        .gap(rem(CARD_GAP))
        .child(row().flex_1().min_w_0().children(state))
        .child(save)
}
