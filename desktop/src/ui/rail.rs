use gpui_kit::{prelude::*, *};
use gpui_kit_material::{
    motion::{self, MotionToken},
    prelude::*,
};

use super::*;
use crate::app::Tab;

pub const RAIL_WIDTH: f32 = 96.;
pub const RAIL_OPEN_WIDTH: f32 = 220.;

/// The app's tabs down the side of the window: icons over their labels, and beside them once
/// `open`, where every item is as wide as the rail.
pub fn rail(
    ui: &Ui,
    selected: Tab,
    open: bool,
    window: &mut Window,
    cx: &mut App,
    on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let width = motion::token_value(
        "rail-width",
        if open { RAIL_OPEN_WIDTH } else { RAIL_WIDTH },
        MotionToken::DefaultSpatial,
        window,
        cx,
    );
    let (symbol, label) = if open {
        ("menu_open", "Collapse navigation")
    } else {
        ("menu", "Expand navigation")
    };
    let items = Tab::ALL.into_iter().map(|(tab, key, label, symbol)| {
        let selected = tab == selected;
        let press = ui.act(move |app, window, cx| app.press_tab(tab, window, cx));
        if open {
            wide_item(key, label, symbol, selected, press).into_any_element()
        } else {
            NavigationItem::new(key, nav_item(tab))
                .selected(selected)
                .on_click(press)
                .into_any_element()
        }
    });
    column()
        .id("rail")
        .role(Role::Navigation)
        .aria_label("Navigation")
        .relative()
        .w(rem(width))
        .h_full()
        .flex_shrink_0()
        .overflow_hidden()
        .child(
            div()
                .absolute()
                .top(rem(TITLE_BAR + 8.))
                // Over the icons of the items, whether the rail is open or not.
                .left(rem(if open { 20. } else { (RAIL_WIDTH - 40.) / 2. }))
                .child(IconButton::new("menu", icon(symbol), label).on_click(on_toggle)),
        )
        .child(
            column()
                .size_full()
                .justify_center()
                .gap(rem(4.))
                .when(open, |items| items.px(rem(12.)))
                .when(!open, |items| items.items_center())
                .children(items),
        )
}

fn wide_item(
    key: &'static str,
    label: &'static str,
    symbol: &'static str,
    selected: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    const HEIGHT: f32 = 48.;
    let ink = if selected {
        ColorRole::ON_SECONDARY_CONTAINER
    } else {
        ColorRole::ON_SURFACE_VARIANT
    };
    row()
        .relative()
        .w_full()
        .h(rem(HEIGHT))
        .flex_shrink_0()
        .px(rem(16.))
        .gap(rem(12.))
        .rounded_full()
        .when(selected, |item| {
            item.bg(color(ColorRole::SECONDARY_CONTAINER))
        })
        .child(tap(key, label, all(HEIGHT / 2.), on_click))
        .child(glyph(
            if selected {
                filled(symbol)
            } else {
                icon(symbol)
            },
            24.,
            ink,
        ))
        .child(text(TypeRole::LabelLarge, ink, label).whitespace_nowrap())
}

/// `tab` as the library's navigation components take it.
pub fn nav_item(tab: Tab) -> NavItem {
    let (_, key, label, symbol) = Tab::ALL
        .into_iter()
        .find(|(item, ..)| *item == tab)
        .expect("every tab is listed");
    let symbol = gpui_kit_material::icons::Symbol::named(symbol).expect("a Material Symbol");
    NavItem::new(key, label, NavIcon::symbol(symbol))
}
