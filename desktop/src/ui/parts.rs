use std::{cell::RefCell, collections::HashMap, sync::Arc};

use gpui_kit::{prelude::*, *};
use gpui_kit_material::{
    icons::{Icon, Style, Symbol},
    motion::{self, MotionToken},
    prelude::*,
};

use super::{Items, Media, Ui, tip};
use crate::{
    actions::Action,
    app::Section,
    dimens::*,
    language::texts,
    pictures::{Form, picture, shape},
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
                        ElementId::NamedChild(id.clone(), "ripple".into()),
                        // Without an id it wouldn't be drawn again as the pointer comes and goes.
                        rounded(div().size_full())
                            .id(ElementId::NamedChild(id, "hover".into()))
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

/// The picture at `url` in the shape of what has this `id`, `side` dp large, or `symbol` in that
/// shape if it has no picture.
pub fn art(url: Option<&str>, id: &str, symbol: &'static str, side: f32) -> Div {
    row()
        .relative()
        .size(rem(side))
        .flex_shrink_0()
        .justify_center()
        .child(div().absolute().inset_0().child(picture(
            url,
            Form::Shape(shape(id)),
            Corners::all(0.),
        )))
        .when(url.is_none(), |art| art.child(stand_in(symbol, side)))
}

/// `symbol` for a picture `side` dp large that there is none of.
pub fn stand_in(symbol: &'static str, side: f32) -> Icon {
    let size = (side * 0.45).round();
    glyph(filled(symbol), size, ColorRole::ON_SURFACE_VARIANT)
}

/// The picture of a channel or an artist.
pub fn avatar(url: Option<&str>, id: &str, side: f32) -> Div {
    art(url, id, "person", side)
}

/// The picture of `media` in its own shape, `side` dp large.
pub fn shaped(media: &Media, side: f32) -> Div {
    let symbol = match media {
        Media::Channel(_) | Media::Artist(_) => "person",
        Media::Song(_) => "music_note",
        _ => "queue_music",
    };
    art(media.picture(), media.id(), symbol, side)
}

/// The picture at `url` in a rounded rectangle, sized by the caller.
pub fn cover(url: Option<&str>, corner: f32) -> Div {
    div()
        .relative()
        .flex_shrink_0()
        // Out of the flow, so it doesn't stretch the box.
        .child(
            div()
                .absolute()
                .inset_0()
                .child(picture(url, Form::Plain, Corners::all(corner))),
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

/// What lies over a place that takes files while some are dragged into the window: dashed edges, and
/// `label` in place of what is there. The place is relative and has the same `corner`.
pub fn drop_here(label: &'static str, corner: f32) -> Div {
    column()
        .absolute()
        .inset_0()
        .items_center()
        .justify_center()
        .gap(rem(12.))
        .p(rem(12.))
        .rounded(rem(corner))
        .border(rem(2.))
        .border_dashed()
        .border_color(color(ColorRole::PRIMARY))
        .bg(translucent(ColorRole::PRIMARY, 0.08))
        .child(glyph(icon("place_item"), 32., ColorRole::PRIMARY))
        .child(text(TypeRole::TitleMedium, ColorRole::ON_SURFACE, label).text_center())
}

/// A card that takes files, as high on every page. While some are dragged into the window it only says
/// `label`, as large as it was with its `content`.
pub fn drop_card(ui: &Ui, label: &'static str, content: Div) -> Div {
    let is_over = ui.dragged.is_some();
    div()
        .relative()
        .w_full()
        .rounded(rem(CONTAINER_CORNER))
        .bg(color(ColorRole::SURFACE_CONTAINER))
        .child(
            content
                .w_full()
                .min_h(rem(PANEL_HEIGHT))
                .when(is_over, |content| content.opacity(0.)),
        )
        .children(is_over.then(|| drop_here(label, CONTAINER_CORNER)))
}

/// A page that scrolls, its content as wide as there is room between the page's margins. The
/// content is at least as high as the page, so that what grows in it can lie in the middle.
pub fn scroll_page(ui: &Ui, key: impl Into<SharedString>, top: f32, content: Div) -> Div {
    let key = key.into();
    let scroller = ui.page_scroll(key.clone());
    // The end of the page can be scrolled out from under what floats over its foot.
    let mut foot = if ui.has_mini {
        MINI_PLAYER_AREA + ITEM_GAP
    } else {
        24.
    };
    if ui.selection.is_some() {
        foot += SELECTION_TOOLBAR + ITEM_GAP;
    }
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
                    column().w_full().min_h_full().child(
                        content
                            .flex_grow(1.)
                            .w_full()
                            .px(rem(ui.inset()))
                            .pt(rem(top))
                            .pb(rem(foot)),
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
                    gpui_base::Scrollbar::vertical(&scroller)
                        .viewport_from_layout()
                        .id((ElementId::from(key), "bar")),
                ),
        )
}

/// A list that scrolls on its own beside or over a page, in the room its parent gives it.
pub fn scroll_area(ui: &Ui, key: &'static str, content: Div) -> Div {
    let scroller = ui.scroll(key);
    div()
        .debug_selector(|| key.into())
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

/// What a page is about, such as an album: its cover, name, and buttons.
pub struct Subject {
    pub title: SharedString,
    pub picture: Option<String>,
    /// Lines under the title.
    pub details: Vec<AnyElement>,
    pub actions: PlayActions,
    /// Whether the cover is as wide as a video rather than square.
    pub wide_cover: bool,
}

/// A page about one thing: `about` stays at its side while the list next to it scrolls, or lies
/// centred over the list where there is no room for both. `cover` draws the cover as wide as it
/// is told.
pub fn detail_page(
    ui: &Ui,
    key: impl Into<SharedString>,
    about: Subject,
    cover: impl Fn(f32) -> Div,
    list: impl FnOnce(&Ui) -> Div,
) -> Div {
    /// The room of the title and the buttons under a cover.
    const WORDS: f32 = 320.;
    /// A cover less high than this says nothing.
    const LEAST: f32 = 88.;
    /// What the side reaches into the list's margin, or it would cut off the buttons' shadows.
    const SHADOW: f32 = 8.;
    let two_panes = ui.width >= TWO_PANES;
    let ground =
        div()
            .relative()
            .size_full()
            .child(backdrop(about.picture.as_deref(), ui.width, ui.height));
    let title = text(TypeRole::HeadlineMedium, ColorRole::ON_SURFACE, about.title)
        .w_full()
        .line_clamp(2)
        .text_ellipsis();
    let words = column()
        .w_full()
        .min_w_0()
        .gap(rem(4.))
        .child(title)
        .children(about.details);
    // As wide as there is room for, and no higher than `height`.
    let ratio = if about.wide_cover { 16. / 9. } else { 1. };
    let cover = |room: f32, height: f32| {
        let width = room.min(height * ratio);
        cover(width).w(rem(width)).flex_shrink_0()
    };
    let key = key.into();
    if two_panes {
        let room = ABOUT_WIDTH - 24.;
        let height = ui.height - WORDS;
        let beside = &ui.sized(ui.width - ABOUT_WIDTH, ui.height);
        let side = column()
            .relative()
            .w(rem(ABOUT_WIDTH + SHADOW))
            .mr(rem(-SHADOW))
            .h_full()
            .flex_shrink_0()
            .overflow_hidden()
            .pt(rem(24.))
            .pl(rem(24.))
            .pr(rem(SHADOW))
            .gap(rem(20.))
            .children((height >= LEAST).then(|| cover(room, height)))
            .child(words)
            .child(about.actions.draw(room))
            // The wheel over it scrolls the list too.
            .child(ui.scroll(key.clone()).wheel());
        let list = column().child(list(beside));
        let list = scroll_page(beside, key, 24., list);
        return ground.child(
            div()
                .relative()
                .size_full()
                .flex()
                .child(side)
                .child(div().flex_1().min_w_0().h_full().child(list)),
        );
    }
    let room = ui.content().min(HEAD_WIDTH);
    let head = column()
        .w_full()
        .items_center()
        .text_center()
        .gap(rem(20.))
        .child(cover(room, (ui.height * 0.42).clamp(LEAST, 360.)))
        .child(words.items_center())
        .child(about.actions.draw(room).w(rem(room)));
    let content = column().gap(rem(24.)).child(head).child(list(ui));
    ground.child(scroll_page(ui, key, 24., content))
}

/// The bar at the top of a page: its title, `middle` in its middle, and `end` at its end. The page
/// scrolls under it.
pub fn page_bar(
    ui: &Ui,
    title: impl Into<SharedString>,
    middle: Option<Div>,
    end: Option<AnyElement>,
) -> Div {
    let title = text(TypeRole::TitleLarge, ColorRole::ON_SURFACE, title)
        .truncate()
        .min_w_0();
    // On a phone's layout the navigation names the page already.
    let titled = ui.wide || middle.is_none();
    // As much room on both sides keeps the middle there.
    let sides = middle.is_some();
    row()
        .w_full()
        .h(rem(PAGE_BAR))
        .flex_shrink_0()
        .px(rem(ui.inset()))
        .gap(rem(16.))
        .child(
            row()
                .flex_1()
                .min_w_0()
                .when(titled, |side| side.child(title)),
        )
        .children(middle)
        .child(
            row()
                .when(sides, |end| end.flex_1())
                .justify_end()
                .children(end),
        )
}

/// `bar` over `page`, which fills the rest.
pub fn under_bar(bar: impl IntoElement, page: impl IntoElement) -> Div {
    column()
        .size_full()
        .child(bar)
        .child(div().flex_1().min_h_0().w_full().child(page))
}

/// The blurred picture at `url` behind a page, fading into the page's colour.
pub fn backdrop(url: Option<&str>, width: f32, height: f32) -> Div {
    let ground = color(ColorRole::SURFACE);
    let clear = |alpha: f32| Rgba { a: alpha, ..ground };
    div()
        .absolute()
        .top_0()
        .left_0()
        .w(rem(width))
        .h(rem(height))
        .overflow_hidden()
        .child(
            div()
                .absolute()
                .inset_0()
                .child(picture(url, Form::Blurred, Corners::all(0.))),
        )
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

/// A button at a header's end, its icon in line with the content below.
pub fn header_action(button: impl IntoElement) -> Div {
    div().flex_shrink_0().mr(rem(-8.)).child(button)
}

pub fn show_all(
    id: impl Into<ElementId>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    material_button(id, ButtonVariant::Text)
        .child(texts::show_all())
        .on_click(on_click)
        .into_any_element()
}

/// A row of filter chips that scrolls sideways when it runs out of room.
pub fn chips(
    ui: &Ui,
    group: &'static str,
    selected: Option<usize>,
    labels: impl IntoIterator<Item = impl Into<SharedString>>,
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
        .children(labels.into_iter().enumerate().map(|(index, label)| {
            div().flex_shrink_0().child(
                FilterChip::new((group, index), label)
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
    let sides = [
        (Section::Video, "smart_display", texts::video()),
        (Section::Music, "music_note", texts::music()),
    ];
    let sides = sides.map(|(value, symbol, label)| {
        let is_here = value == section;
        let show = ui.act(move |app, _, _| app.show_section(value));
        (is_here, symbol, label, show)
    });
    switcher("section-at", sides, window, cx)
}

/// Switches a page between two sides, each with whether it is the one that is shown, its symbol, its
/// name, and what shows it.
pub fn switcher(
    id: &'static str,
    sides: [(
        bool,
        &'static str,
        &'static str,
        impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ); 2],
    window: &mut Window,
    cx: &mut App,
) -> Div {
    const BUTTON_WIDTH: f32 = 104.;
    const HEIGHT: f32 = 40.;
    let target = if sides[0].0 { 0. } else { 1. };
    let at = motion::token_value(id, target, MotionToken::DefaultSpatial, window, cx);
    let sides = sides.map(|(is_here, name, label, show)| {
        let ink = if is_here {
            ColorRole::ON_SECONDARY_CONTAINER
        } else {
            ColorRole::ON_SURFACE_VARIANT
        };
        let symbol = if is_here { filled(name) } else { icon(name) };
        row()
            .relative()
            .w(rem(BUTTON_WIDTH))
            .h_full()
            .justify_center()
            .gap(rem(8.))
            .child(tap(name, label, all(HEIGHT / 2.), show))
            .child(glyph(symbol, 20., ink))
            .child(text(TypeRole::LabelLarge, ink, label))
    });
    div()
        .relative()
        .flex_shrink_0()
        .block_mouse_except_scroll()
        .h(rem(HEIGHT))
        .rounded_full()
        .bg(color(ColorRole::SURFACE_CONTAINER))
        .child(
            div()
                .absolute()
                .top_0()
                .left(rem(at * BUTTON_WIDTH))
                .w(rem(BUTTON_WIDTH))
                .h_full()
                .rounded_full()
                .bg(color(ColorRole::SECONDARY_CONTAINER)),
        )
        .child(row().h_full().children(sides))
}

/// What a page shows while it has nothing: an icon in a shape, a title, and a line of help, in the
/// middle of the room that is left.
pub fn empty_state(
    shape: ShapeKind,
    symbol: &'static str,
    title: &'static str,
    message: &'static str,
) -> Div {
    column()
        .debug_selector(|| "empty-state".into())
        .flex_grow(1.)
        .w_full()
        .items_center()
        .justify_center()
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

/// Play all, with the icon buttons that go with it.
pub struct PlayActions {
    play: MaterialButton,
    others: Vec<AnyElement>,
}

/// Play all and Shuffle, whose handlers `play` makes, with `others` beside them. They can be
/// pressed while there `is_something` to play.
pub fn play_actions<H: Fn(&ClickEvent, &mut Window, &mut App) + 'static>(
    is_something: bool,
    play: impl Fn(bool) -> H,
    others: impl IntoIterator<Item = AnyElement>,
) -> PlayActions {
    let shuffle = big_icon_button("shuffle", icon("shuffle"), texts::shuffle())
        .w_full()
        .disabled(!is_something)
        .on_click(play(true));
    let shuffle = tip(shuffle, "shuffle", texts::shuffle()).into_any_element();
    PlayActions {
        play: primary_button("play-all", ButtonVariant::Filled)
            .w_full()
            .icon(filled("play_arrow"))
            .child(texts::play_all())
            .disabled(!is_something)
            .on_click(play(false)),
        others: std::iter::once(shuffle).chain(others).collect(),
    }
}

impl PlayActions {
    /// Fills a row `width` dp wide, or two of them where the label of Play all needs one of its
    /// own.
    fn draw(self, width: f32) -> Div {
        /// The label in the language where it is the longest.
        const PLAY: f32 = 172.;
        const SIDE: f32 = 56.;
        let beside = width - self.others.len() as f32 * (SIDE + ITEM_GAP) >= PLAY;
        // The button is in its tooltip's or its menu's box, which it fills.
        let others = self.others.into_iter().map(|button| {
            let button = column().min_w_0().child(button);
            if beside {
                button.w(rem(SIDE)).flex_shrink_0()
            } else {
                button.flex_1()
            }
        });
        let play = column().flex_1().min_w_0().child(self.play);
        if beside {
            return row()
                .w_full()
                .gap(rem(ITEM_GAP))
                .child(play)
                .children(others);
        }
        column()
            .w_full()
            .gap(rem(ITEM_GAP))
            .child(row().w_full().child(play))
            .child(row().w_full().gap(rem(ITEM_GAP)).children(others))
    }
}

/// A page's main button, as wide as its label needs.
pub fn primary_button(id: &'static str, variant: ButtonVariant) -> MaterialButton {
    material_button(id, variant).button_size(ButtonSize::Medium)
}

/// A round button as high as a [`primary_button`].
pub fn big_icon_button(id: &'static str, symbol: Icon, label: &'static str) -> IconButton {
    IconButton::new(id, symbol, label)
        .variant(IconButtonVariant::Tonal)
        .button_size(ButtonSize::Medium)
}

/// Saves `list`, an album or a playlist, or forgets it.
pub fn save_button(ui: &Ui, list: &Media) -> AnyElement {
    let items = Items::new(vec![list.clone()]);
    let saved = ui.library.has_saved(&items);
    let (action, symbol) = if saved {
        (Action::Forget, filled("bookmark"))
    } else {
        (Action::Save, icon("bookmark"))
    };
    let button = big_icon_button("save", symbol, action.label())
        .w_full()
        .toggle(true)
        .selected(saved)
        .on_click(ui.act(move |app, _, cx| app.act(action, items.clone(), cx)));
    tip(button, "save", action.label()).into_any_element()
}
