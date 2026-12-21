use std::{cell::RefCell, collections::HashMap, sync::Arc};

use gpui_kit::{prelude::*, *};
use gpui_kit_material::{
    icons::{Icon, Style, Symbol},
    motion::{self, MotionToken},
    prelude::*,
};

use super::Ui;
use crate::{
    app::Section,
    art::{Art, picture, shape},
    dimens::*,
};

thread_local! {
    static SYMBOLS: RefCell<HashMap<(&'static str, bool), SharedString>> = RefCell::default();
}

fn symbol(name: &'static str, filled: bool) -> Icon {
    let path = SYMBOLS.with_borrow_mut(|symbols| {
        symbols
            .entry((name, filled))
            .or_insert_with(|| {
                Symbol::named(name)
                    .unwrap_or_else(|| panic!("{name} is a Material Symbol"))
                    .icon()
                    .style(Style::Rounded)
                    .filled(filled)
                    .asset_path()
                    .into()
            })
            .clone()
    });
    Icon::new(path)
}

pub fn icon(name: &'static str) -> Icon {
    symbol(name, false)
}

pub fn filled(name: &'static str) -> Icon {
    symbol(name, true)
}

/// An icon `size` dp large in a colour of the theme.
pub fn glyph(icon: Icon, size: f32, ink: ColorRole) -> Icon {
    icon.size(rem(size)).color(color(ink))
}

/// `role`'s colour, see-through.
pub fn translucent(role: ColorRole, alpha: f32) -> Rgba {
    Rgba {
        a: alpha,
        ..color(role)
    }
}

pub fn type_role<E: Styled>(element: E, role: TypeRole) -> E {
    let scale = role.scale();
    element
        .font_family(scale.font_family)
        .text_size(scale.font_size)
        .line_height(scale.line_height)
        .font_weight(FontWeight(scale.font_weight as f32))
}

/// Text that wraps.
pub fn text(role: TypeRole, ink: ColorRole, content: impl Into<SharedString>) -> Div {
    type_role(div(), role)
        .min_w_0()
        .text_color(color(ink))
        .child(content.into())
}

/// One line of text, cut off with an ellipsis.
pub fn line(role: TypeRole, ink: ColorRole, content: impl Into<SharedString>) -> Div {
    text(role, ink, content).w_full().truncate()
}

pub fn row() -> Div {
    div().flex().items_center()
}

pub fn column() -> Div {
    div().flex().flex_col()
}

/// Makes the relative element it is put in a button: it fills that element, takes its clicks, and
/// shows its hover, press, and focus. Buttons beside it go in [`actions`], above it.
pub fn tap(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    corners: Corners<Pixels>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let id = Arc::new(id.into());
    let rounded = move |element: Div| {
        element
            .rounded_tl(corners.top_left)
            .rounded_tr(corners.top_right)
            .rounded_br(corners.bottom_right)
            .rounded_bl(corners.bottom_left)
    };
    let name = id.clone();
    div()
        .absolute()
        .inset_0()
        .debug_selector(move || name.to_string())
        .child(
            gpui_base::Button::new(ElementId::NamedChild(id.clone(), "button".into()))
                .accessibility_label(label)
                .size_full()
                .cursor_pointer()
                .child(
                    Ripple::new(
                        ElementId::NamedChild(id, "ripple".into()),
                        rounded(div().size_full())
                            .hover(|style| style.bg(translucent(ColorRole::ON_SURFACE, 0.08))),
                    )
                    .corners(corners),
                )
                .on_click(on_click),
        )
}

/// Buttons on top of a [`tap`], which don't press it too.
pub fn actions() -> Div {
    row().flex_shrink_0().occlude()
}

pub fn all(corner: f32) -> Corners<Pixels> {
    Corners::all(px(corner))
}

/// The placeholder cut to the shape of picture `seed`, `side` dp large.
pub fn avatar(seed: usize, side: f32) -> Div {
    let art = if side > 100. {
        Art::ShapeLarge(shape(seed))
    } else {
        Art::Shape(shape(seed))
    };
    div()
        .size(rem(side))
        .flex_shrink_0()
        .child(picture(art).size_full())
}

/// The placeholder in a rounded rectangle, sized by the caller.
pub fn cover(art: Art, corner: f32) -> Div {
    div()
        .relative()
        .flex_shrink_0()
        // Out of the flow, so the picture's own proportions don't stretch the box.
        .child(
            picture(art)
                .absolute()
                .inset_0()
                .size_full()
                .rounded(rem(corner)),
        )
}

/// A page that scrolls, its content between the page's margins and at most `max` dp wide.
pub fn scroll_page(ui: &Ui, key: impl Into<SharedString>, max: f32, top: f32, content: Div) -> Div {
    let key = key.into();
    let handle = ui.scroll(key.clone());
    div()
        .relative()
        .size_full()
        .child(
            div()
                .id(key.clone())
                .size_full()
                .overflow_y_scroll()
                .track_scroll(&handle)
                .child(
                    row().w_full().items_start().justify_center().child(
                        content
                            .w_full()
                            .max_w(rem(max + 2. * ui.inset()))
                            .px(rem(ui.inset()))
                            .pt(rem(top))
                            .pb(rem(MINI_PLAYER_AREA + ITEM_GAP)),
                    ),
                ),
        )
        .child(
            div()
                .absolute()
                .top(rem(CONTAINER_CORNER))
                .bottom_0()
                .right_0()
                .w(px(12.))
                .child(gpui_base::Scrollbar::vertical(&handle).id((ElementId::from(key), "bar"))),
        )
}

/// A group's title, with room at its end for the group's actions.
pub fn header(title: impl Into<SharedString>) -> Div {
    row()
        .w_full()
        .h(rem(HEADER_HEIGHT))
        .flex_shrink_0()
        .gap(rem(4.))
        .child(text(TypeRole::TitleLarge, ColorRole::ON_SURFACE, title).truncate())
}

/// A page's back button and title.
pub fn page_header(ui: &Ui, title: impl Into<SharedString>) -> Div {
    row()
        .w_full()
        .h(rem(64.))
        .flex_shrink_0()
        .gap(rem(8.))
        .child(back_button(ui))
        .child(
            text(TypeRole::TitleLarge, ColorRole::ON_SURFACE, title)
                .flex_1()
                .truncate(),
        )
}

pub fn back_button(ui: &Ui) -> IconButton {
    IconButton::new("back", icon("arrow_back"), "Back").on_click(ui.act(|app, _, _| app.back()))
}

/// A row of filter chips that scrolls sideways when it runs out of room.
pub fn chips(
    ui: &Ui,
    group: &'static str,
    selected: Option<usize>,
    labels: &[&'static str],
) -> impl IntoElement {
    div()
        .id(group)
        .w_full()
        .flex()
        .gap(rem(ITEM_GAP))
        .flex_shrink_0()
        .overflow_x_scroll()
        .restrict_scroll_to_axis()
        .children(labels.iter().enumerate().map(|(index, label)| {
            div().flex_shrink_0().child(
                FilterChip::new((group, index), *label)
                    .selected(selected == Some(index))
                    .on_toggle(ui.on(move |app, _: &bool, _, _| app.pick(group, index))),
            )
        }))
}

/// Switches a page between Video and Music.
pub fn section_switcher(ui: &Ui, section: Section, window: &mut Window, cx: &mut App) -> Div {
    const BUTTON_WIDTH: f32 = 112.;
    let target = if section == Section::Video { 0. } else { 1. };
    let at = motion::token_value(
        "section-at",
        target,
        MotionToken::DefaultSpatial,
        window,
        cx,
    );
    let segment = |value: Section, name: &'static str, label: &'static str| {
        let selected = value == section;
        let ink = if selected {
            ColorRole::ON_SECONDARY_CONTAINER
        } else {
            ColorRole::ON_SURFACE_VARIANT
        };
        let symbol = if selected { filled(name) } else { icon(name) };
        row()
            .relative()
            .w(rem(BUTTON_WIDTH))
            .h_full()
            .justify_center()
            .gap(rem(8.))
            .child(tap(
                name,
                label,
                all(24.),
                ui.act(move |app, _, _| app.show_section(value)),
            ))
            .child(glyph(symbol, 20., ink))
            .child(text(TypeRole::LabelLarge, ink, label))
    };
    div()
        .relative()
        .flex_shrink_0()
        .occlude()
        .h(rem(56.))
        .p(rem(4.))
        .rounded_full()
        .shadow_lg()
        .bg(color(ColorRole::SURFACE_CONTAINER_HIGH))
        .child(
            div()
                .absolute()
                .top(rem(4.))
                .left(rem(4. + at * BUTTON_WIDTH))
                .w(rem(BUTTON_WIDTH))
                .h(rem(48.))
                .rounded_full()
                .bg(color(ColorRole::SECONDARY_CONTAINER)),
        )
        .child(
            row()
                .h_full()
                .child(segment(Section::Video, "smart_display", "Video"))
                .child(segment(Section::Music, "music_note", "Music")),
        )
}

/// What a page shows while it has nothing: an icon in a shape, a title, and a line of help.
pub fn empty_state(symbol: &'static str, title: &'static str, message: &'static str) -> Div {
    column()
        .w_full()
        .items_center()
        .gap(rem(8.))
        .py(rem(48.))
        .child(
            div()
                .relative()
                .size(rem(128.))
                .mb(rem(16.))
                .child(
                    MaterialShape::new("empty-shape", ShapeKind::Cookie9Sided)
                        .size(128.)
                        .color(ColorRole::PRIMARY_CONTAINER),
                )
                .child(row().absolute().inset_0().justify_center().child(glyph(
                    filled(symbol),
                    56.,
                    ColorRole::ON_PRIMARY_CONTAINER,
                ))),
        )
        .child(text(TypeRole::HeadlineSmall, ColorRole::ON_SURFACE, title))
        .child(text(TypeRole::BodyLarge, ColorRole::ON_SURFACE_VARIANT, message).text_center())
}
