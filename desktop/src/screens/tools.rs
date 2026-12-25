use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{app::SomeApp, dimens::*, ui::*};

/// What the app can do besides playing, a card each. A tool opens in a dialog over the page.
pub fn page(ui: &Ui) -> Div {
    /// The least a card's words need beside its shape.
    const CARD_MIN: f32 = 320.;
    let recognition = card(
        "recognize",
        (ShapeKind::Cookie9Sided, "graphic_eq"),
        texts::recognition_button(),
        texts::recognition_summary(),
        ui.act(|app: &mut SomeApp, _, cx| app.recognize(cx)),
    );
    let columns = card_columns(ui.content(), CARD_MIN);
    let cards = div()
        .w_full()
        .grid()
        .grid_cols(columns as u16)
        .gap(rem(if ui.wide { CARD_GAP } else { ITEM_GAP }))
        .child(recognition);
    under_bar(
        page_bar(ui, texts::tab_tools(), None, None),
        scroll_page(ui, "tools", FULL_WIDTH, 0., column().child(cards)),
    )
}

/// A tool: its symbol on a shape of its own, beside its name and what it does.
fn card(
    id: &'static str,
    (shape, symbol): (ShapeKind, &'static str),
    name: &'static str,
    summary: &'static str,
    open: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    const SHAPE: f32 = 96.;
    let words = column()
        .flex_1()
        .min_w_0()
        .gap(rem(4.))
        .child(text(TypeRole::TitleLarge, ColorRole::ON_SURFACE, name))
        .child(text(
            TypeRole::BodyMedium,
            ColorRole::ON_SURFACE_VARIANT,
            summary,
        ));
    row()
        .relative()
        .w_full()
        .h_full()
        .p(rem(CARD_GAP))
        .gap(rem(20.))
        .rounded(rem(CONTAINER_CORNER))
        .bg(color(ColorRole::SURFACE_CONTAINER))
        .child(tap(id, name, all(CONTAINER_CORNER), open))
        .child(shaped_icon(id, shape, symbol, SHAPE))
        .child(words)
}
