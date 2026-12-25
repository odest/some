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

/// How large the cover is beside the fields, and over them.
const COVER: f32 = 280.;
const LOW_COVER: f32 = 112.;

/// The cover and the fields of the open song, and what saves them.
pub fn editor(app: &SomeApp, ui: &Ui, sheet: &Sheet, cx: &App) -> Div {
    let file = file_name("music_note", &sheet.name);
    if ui.content() < TWO_PANES {
        // What saves it should be seen without scrolling.
        let top = row()
            .w_full()
            .gap(rem(CARD_GAP))
            .child(cover(ui, sheet, LOW_COVER))
            .child(cover_buttons(ui, sheet).flex_1().min_w_0());
        let form = card()
            .child(top)
            .child(fields(app, sheet))
            .child(foot(app, ui, sheet, cx))
            .child(file);
        return column().child(form);
    }
    let side = column()
        .w(rem(COVER))
        .flex_shrink_0()
        .gap(rem(CARD_GAP))
        .child(cover(ui, sheet, COVER))
        .child(cover_buttons(ui, sheet));
    let form = column()
        .flex_1()
        .min_w_0()
        .gap(rem(GROUP_GAP))
        .child(file)
        .child(fields(app, sheet))
        .child(foot(app, ui, sheet, cx));
    let panes = card()
        .flex_row()
        .items_start()
        .p(rem(24.))
        .gap(rem(24.))
        .child(side)
        .child(form);
    column().child(panes)
}

/// The cover as it will be, `side` dp large, or the place for one. A click picks another.
fn cover(ui: &Ui, sheet: &Sheet, side: f32) -> Stateful<Div> {
    let frame = match &sheet.cover {
        Some(cover) => div()
            .id("song-cover")
            .drag_over::<ExternalPaths>(|style, _, _, _| style.opacity(0.5))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .child(drawn(cover.clone(), COVER_CORNER)),
            ),
        None => {
            let is_large = side > LOW_COVER;
            let symbol = if sheet.is_covered() {
                "broken_image"
            } else {
                "add_photo_alternate"
            };
            let size = if is_large { 48. } else { 32. };
            let words = is_large && !sheet.is_covered();
            let words = words.then(|| {
                let words = texts::media_drop_cover();
                text(TypeRole::BodyMedium, ColorRole::ON_SURFACE_VARIANT, words)
            });
            drop_target("song-cover", texts::media_cover_choose(), false)
                .gap(rem(12.))
                .child(glyph(icon(symbol), size, ColorRole::ON_SURFACE_VARIANT))
                .children(words)
        }
    };
    frame
        .relative()
        .flex_shrink_0()
        .size(rem(side))
        .rounded(rem(COVER_CORNER))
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
