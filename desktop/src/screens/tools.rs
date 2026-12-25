use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{app::SomeApp, bench::Tool, dimens::*, ui::*};

/// What the app can do besides playing. Song recognition and file transfer have large cards, side by
/// side where there is room, over smaller ones for what is done to a file, which are a list in a narrow
/// window. A tool opens over the page: in a dialog if it is done in a moment, or as a page of its own.
pub fn page(ui: &Ui) -> Div {
    /// The least a large card needs, and a small one, whose words are beside its shape.
    const LARGE_MIN: f32 = 220.;
    const CARD_MIN: f32 = 320.;
    let recognition = large_card(
        ui,
        "recognize",
        (ShapeKind::Cookie9Sided, "graphic_eq"),
        texts::recognition_button(),
        texts::recognition_summary(),
        ui.act(|app: &mut SomeApp, _, cx| app.recognize(cx)),
    );
    let transfer = large_card(
        ui,
        "transfer",
        (ShapeKind::Cookie4Sided, "swap_horiz"),
        texts::transfer_title(),
        texts::transfer_summary(),
        ui.act(|app: &mut SomeApp, _, cx| app.open_transfers(false, cx)),
    );
    // As many as leave none of the four alone in a row, so their edges are those of the large ones.
    let columns = match card_columns(ui.content(), CARD_MIN) {
        1 => 1,
        2 | 3 => 2,
        _ => 4,
    };
    let gap = if ui.wide { CARD_GAP } else { ITEM_GAP };
    let grid = |columns: u16| div().w_full().grid().grid_cols(columns).gap(rem(gap));
    let large = grid(card_columns(ui.content(), LARGE_MIN).min(2) as u16)
        .child(recognition)
        .child(transfer);
    let others = if columns == 1 {
        segments(Tool::ALL.len(), |index, corners| {
            tool_row(ui, Tool::ALL[index], corners)
        })
    } else {
        grid(columns).children(Tool::ALL.map(|tool| {
            tool_row(ui, tool, all(CONTAINER_CORNER))
                .h_full()
                .p(rem(CARD_GAP))
        }))
    };
    under_bar(
        page_bar(ui, texts::tab_tools(), None, None),
        scroll_page(
            ui,
            "tools",
            FULL_WIDTH,
            0.,
            column().gap(rem(gap)).child(large).child(others),
        ),
    )
}

/// A tool that stands out: its symbol on a shape of its own, over its name and what it does.
fn large_card(
    ui: &Ui,
    id: &'static str,
    (shape, symbol): (ShapeKind, &'static str),
    name: &'static str,
    summary: &'static str,
    open: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let (stage, side) = if ui.wide { (160., 112.) } else { (128., 96.) };
    let stage = row()
        .w_full()
        .h(rem(stage))
        .justify_center()
        .rounded(rem(CARD_COVER_CORNER))
        .bg(color(ColorRole::SURFACE_CONTAINER_HIGHEST))
        .child(shaped_icon(id, shape, symbol, side));
    let words = column()
        .px(rem(8.))
        .pt(rem(12.))
        .pb(rem(8.))
        .gap(rem(4.))
        .child(text(TypeRole::TitleLarge, ColorRole::ON_SURFACE, name))
        .child(summary_of(summary));
    column()
        .relative()
        .w_full()
        .h_full()
        .p(rem(CARD_INSET))
        .rounded(rem(CONTAINER_CORNER))
        .bg(color(ColorRole::SURFACE_CONTAINER))
        .child(stage)
        .child(words)
        .child(tap(id, name, all(CONTAINER_CORNER), open))
}

/// A tool in a list or a card of its own: its symbol beside its name and what it does.
fn tool_row(ui: &Ui, tool: Tool, corners: Corners<Pixels>) -> Div {
    const SIGN: f32 = 56.;
    let (shape, symbol) = tool.sign();
    let sign = shaped_icon(tool.id(), shape, symbol, SIGN);
    Row::new(tool.id(), tool.name(), sign)
        .below(Some(summary_of(tool.summary())))
        .corners(corners)
        .on_click(ui.act(move |app: &mut SomeApp, _, cx| app.open_tool(tool, cx)))
}

fn summary_of(summary: &'static str) -> Div {
    text(TypeRole::BodyMedium, ColorRole::ON_SURFACE_VARIANT, summary)
}
