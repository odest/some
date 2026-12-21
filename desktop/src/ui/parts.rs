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
                .rounded_tl(corners.top_left)
                .rounded_tr(corners.top_right)
                .rounded_br(corners.bottom_right)
                .rounded_bl(corners.bottom_left)
                // Only while the keyboard moves the focus.
                .focus_visible(|style| style.border_3().border_color(color(ColorRole::SECONDARY)))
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
    row().flex_shrink_0().block_mouse_except_scroll()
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

/// A dashed outline around the element it is put in.
pub fn dashed_outline(corner: f32) -> impl IntoElement {
    let ink = color(ColorRole::OUTLINE);
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            const WIDTH: Pixels = px(1.);
            let radius = px(corner);
            let curve = point(radius, radius);
            let bounds = bounds.inset(WIDTH / 2.);
            let (left, top) = (bounds.left(), bounds.top());
            let (right, bottom) = (bounds.right(), bounds.bottom());
            let mut path = PathBuilder::stroke(WIDTH).dash_array(&[px(6.), px(5.)]);
            path.move_to(point(left + radius, top));
            path.line_to(point(right - radius, top));
            path.arc_to(curve, px(0.), false, true, point(right, top + radius));
            path.line_to(point(right, bottom - radius));
            path.arc_to(curve, px(0.), false, true, point(right - radius, bottom));
            path.line_to(point(left + radius, bottom));
            path.arc_to(curve, px(0.), false, true, point(left, bottom - radius));
            path.line_to(point(left, top + radius));
            path.arc_to(curve, px(0.), false, true, point(left + radius, top));
            if let Ok(path) = path.build() {
                window.paint_path(path, ink);
            }
        },
    )
    .absolute()
    .inset_0()
}

/// A page that scrolls, its content between the page's margins and at most `max` dp wide.
pub fn scroll_page(ui: &Ui, key: impl Into<SharedString>, max: f32, top: f32, content: Div) -> Div {
    let key = key.into();
    let scroller = ui.page_scroll(key.clone());
    div()
        .relative()
        .size_full()
        .child(
            div()
                .id(key.clone())
                .size_full()
                .overflow_y_scroll()
                // Or a sideways swipe over a shelf moves the page too.
                .restrict_scroll_to_axis()
                .track_scroll(&scroller.handle)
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
        .child(scroller.wheel())
        .child(
            div()
                .absolute()
                .top(rem(CONTAINER_CORNER))
                .bottom_0()
                .right_0()
                .w(px(12.))
                .child(
                    gpui_base::Scrollbar::vertical(&scroller.handle)
                        .viewport_from_layout()
                        .id((ElementId::from(key), "bar")),
                ),
        )
}

/// A list that scrolls on its own beside or over a page, in the room its parent gives it.
pub fn scroll_area(ui: &Ui, key: &'static str, content: Div) -> Div {
    let scroller = ui.scroll(key);
    div()
        .relative()
        .flex_1()
        .min_h_0()
        .child(
            div()
                .id(key)
                .size_full()
                .overflow_y_scroll()
                .restrict_scroll_to_axis()
                .track_scroll(&scroller.handle)
                .child(content),
        )
        .child(scroller.wheel())
}

/// A page about one thing, such as an album: a column of the width of a list, under a back button
/// and `actions` at the page's top corners. `backdrop` puts a blurred cover behind it.
pub fn detail_page(
    ui: &Ui,
    key: impl Into<SharedString>,
    behind: bool,
    actions: Vec<AnyElement>,
    content: Div,
) -> Div {
    /// The buttons' room above the content.
    const BAR: f32 = 64.;
    let bar = row()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(rem(BAR))
        .px(rem(ui.inset() - 8.))
        .child(back_button(ui))
        .child(div().flex_1())
        .children(actions);
    let key = key.into();
    // Beside the column the buttons stay; over it they scroll away with it.
    let beside = ui.width >= LIST_MAX_WIDTH + 2. * BAR;
    let scrolled = if beside {
        0.
    } else {
        ui.scroll(key.clone()).offset()
    };
    div()
        .relative()
        .size_full()
        .when(behind, |page| page.child(backdrop(ui.height)))
        .child(scroll_page(ui, key, LIST_MAX_WIDTH, BAR, content))
        // The selection's toolbar takes the bar's place.
        .when(ui.selection.is_none(), |page| {
            page.child(bar.mt(px(scrolled)))
        })
}

/// The blurred cover behind a page, fading into the page's colour.
pub fn backdrop(height: f32) -> Div {
    let ground = color(ColorRole::SURFACE);
    let clear = |alpha: f32| Rgba { a: alpha, ..ground };
    div()
        .absolute()
        .top_0()
        .left_0()
        .w_full()
        .h(rem(height))
        .overflow_hidden()
        .child(picture(Art::Backdrop).absolute().inset_0().size_full())
        .child(
            div()
                .absolute()
                .inset_0()
                .bottom(px(-4.))
                .bg(linear_gradient(
                    180.,
                    linear_color_stop(clear(0.65), 0.),
                    linear_color_stop(clear(1.), 0.95),
                )),
        )
}

/// A group's title, with room at its end for the group's actions.
pub fn header(title: impl Into<SharedString>) -> Div {
    row().w_full().h(rem(HEADER_HEIGHT)).flex_shrink_0().child(
        text(TypeRole::TitleLarge, ColorRole::ON_SURFACE, title)
            .flex_1()
            .truncate(),
    )
}

/// The name of what a detail page is about.
pub fn page_title(title: impl Into<SharedString>) -> Div {
    text(TypeRole::HeadlineLarge, ColorRole::ON_SURFACE, title)
        .w_full()
        .line_clamp(2)
        .text_ellipsis()
}

/// A button at a header's end, its icon in line with the content below.
pub fn header_action(button: impl IntoElement) -> Div {
    div().flex_shrink_0().mr(rem(-8.)).child(button)
}

pub fn show_all(
    id: &'static str,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> IconButton {
    IconButton::new(id, icon("arrow_forward"), "Show all").on_click(on_click)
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
    let scroller = ui.shelf_scroll(group);
    let chips = div()
        .id(group)
        .w_full()
        .flex()
        .gap(rem(ITEM_GAP))
        .overflow_x_scroll()
        .restrict_scroll_to_axis()
        .track_scroll(&scroller.handle)
        .children(labels.iter().enumerate().map(|(index, label)| {
            div().flex_shrink_0().child(
                FilterChip::new((group, index), *label)
                    .selected(selected == Some(index))
                    .on_toggle(ui.on(move |app, _: &bool, _, _| app.pick(group, index))),
            )
        }));
    div()
        .relative()
        .w_full()
        .flex_shrink_0()
        .child(chips)
        // Chips aren't as wide as each other, so it stops anywhere.
        .child(scroller.drag(1.))
}

/// Switches a page between Video and Music.
pub fn section_switcher(ui: &Ui, section: Section, window: &mut Window, cx: &mut App) -> Div {
    const BUTTON_WIDTH: f32 = 108.;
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
        .block_mouse_except_scroll()
        .h(rem(56.))
        .p(rem(4.))
        .rounded_full()
        .shadow_lg()
        .bg(color(ColorRole::SURFACE_CONTAINER))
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
pub fn empty_state(
    shape: ShapeKind,
    symbol: &'static str,
    title: &'static str,
    message: &'static str,
) -> Div {
    column()
        .w_full()
        .items_center()
        .gap(rem(8.))
        .py(rem(48.))
        .child(shaped_icon("empty-shape", shape, symbol, 128.).mb(rem(16.)))
        .child(text(TypeRole::TitleLarge, ColorRole::ON_SURFACE, title).text_center())
        .child(text(TypeRole::BodyMedium, ColorRole::ON_SURFACE_VARIANT, message).text_center())
}

/// An icon on a shape `side` dp large.
pub fn shaped_icon(id: &'static str, shape: ShapeKind, symbol: &'static str, side: f32) -> Div {
    div()
        .relative()
        .size(rem(side))
        .flex_shrink_0()
        .child(
            MaterialShape::new(id, shape)
                .size(side)
                .color(ColorRole::PRIMARY_CONTAINER),
        )
        .child(row().absolute().inset_0().justify_center().child(glyph(
            icon(symbol),
            side * 0.375,
            ColorRole::ON_PRIMARY_CONTAINER,
        )))
}

/// Play all, 64 dp high, with `others` beside it.
pub fn play_actions(
    ui: &Ui,
    player: crate::app::Player,
    others: impl IntoIterator<Item = IconButton>,
) -> Div {
    row()
        .w_full()
        .gap(rem(ITEM_GAP))
        .child(
            div().flex_1().min_w_0().child(
                primary_button("play-all", ButtonVariant::Filled)
                    .icon(filled("play_arrow"))
                    .child("Play all")
                    .on_click(ui.play(player)),
            ),
        )
        .child(big_icon_button("shuffle", icon("shuffle"), "Shuffle").on_click(ui.play(player)))
        .children(others)
}

/// A detail page's main button, as wide as its parent.
pub fn primary_button(id: &'static str, variant: ButtonVariant) -> MaterialButton {
    material_button(id, variant)
        .button_size(ButtonSize::Medium)
        .w_full()
        .h(rem(PRIMARY_ACTION_HEIGHT))
}

/// A round button as high as a [`primary_button`].
pub fn big_icon_button(id: &'static str, symbol: Icon, label: &'static str) -> IconButton {
    IconButton::new(id, symbol, label)
        .variant(IconButtonVariant::Tonal)
        .button_size(ButtonSize::Medium)
        .size(rem(PRIMARY_ACTION_HEIGHT))
}

/// Keeps a collection in the library, or takes it out.
pub fn save_button(app: &crate::app::SomeApp, ui: &Ui) -> IconButton {
    let saved = app.is_on("collection-saved");
    let (symbol, label) = if saved {
        (filled("bookmark"), "Remove from saved")
    } else {
        (icon("bookmark"), "Save")
    };
    big_icon_button("save", symbol, label)
        .toggle(true)
        .selected(saved)
        .on_click(ui.act(|app, _, _| app.toggle("collection-saved")))
}
