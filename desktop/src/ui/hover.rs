//! What shows on an item only while the pointer is over it, such as its buttons.

use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use super::*;
use crate::media::Kind;

/// Lies over its relative parent and builds its content only while the pointer is within it.
///
/// It goes by where the pointer is rather than by hover styles: a button takes the hover from
/// everything behind it, so what is shown by one would go away under the pointer.
pub struct Reveal {
    build: Option<Box<dyn FnOnce() -> AnyElement>>,
    always: bool,
}

pub fn reveal<E: IntoElement>(build: impl FnOnce() -> E + 'static) -> Reveal {
    Reveal {
        build: Some(Box::new(|| build().into_any_element())),
        always: false,
    }
}

impl Reveal {
    /// Shows it without the pointer too while `always`.
    pub fn always(self, always: bool) -> Self {
        Self { always, ..self }
    }
}

fn holds_pointer(bounds: Bounds<Pixels>, window: &Window) -> bool {
    let seen = window.content_mask().bounds.intersect(&bounds);
    seen.contains(&window.mouse_position())
}

impl Element for Reveal {
    type RequestLayoutState = ();
    type PrepaintState = Option<AnyElement>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let style = Style {
            position: Position::Absolute,
            inset: Edges::all(px(0.).into()),
            size: size(relative(1.).into(), relative(1.).into()),
            ..Default::default()
        };
        (window.request_layout(style, None, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        if !self.always && !holds_pointer(bounds, window) {
            return None;
        }
        let mut child = self.build.take()?();
        child.prepaint_as_root(bounds.origin, bounds.size.into(), window, cx);
        Some(child)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        child: &mut Option<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(child) = child {
            child.paint(window, cx);
        }
        if self.always {
            return;
        }
        let shown = child.is_some();
        let view = window.current_view();
        let seen = window.content_mask().bounds.intersect(&bounds);
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
            if phase == DispatchPhase::Capture && seen.contains(&event.position) != shown {
                cx.notify(view);
            }
        });
    }
}

/// How wide the buttons of a row are, which it keeps free at its end.
pub const ROW_BUTTONS: f32 = 72.;

fn small(id: impl Into<ElementId>, symbol: &'static str, label: &'static str) -> IconButton {
    IconButton::new(id, icon(symbol), label).button_size(ButtonSize::ExtraSmall)
}

/// Starts selecting with `item`, where its list can be selected from, and opens its menu.
fn item_buttons(ui: &Ui, item: &Item) -> Div {
    let handle = ui.menu_handle(item);
    let from = item.clone();
    let more = (item.id(), "more");
    actions()
        .gap(rem(4.))
        .when(item.select.is_some(), |buttons| {
            let id = ElementId::from((item.id(), "select"));
            buttons.child(tip(
                small(id.clone(), "check_circle", texts::select())
                    .on_click(ui.act(move |app, _, _| app.selection = Selection::start(&from))),
                id,
                texts::select(),
            ))
        })
        .child(tip(
            small(more.clone(), "more_vert", texts::options()).on_click(move |event, _, cx| {
                handle.toggle_at(event, cx);
            }),
            more,
            texts::options(),
        ))
}

/// Whether items show their buttons under the pointer: not beside a phone's narrow page, nor
/// while a press selects.
fn has_buttons(ui: &Ui) -> bool {
    ui.wide && !ui.quiet && ui.selection.is_none()
}

/// The buttons at the end of a row.
pub fn row_buttons(ui: &Ui, item: &Item) -> Option<Reveal> {
    let ui = has_buttons(ui).then(|| ui.clone())?;
    let item = item.clone();
    Some(reveal(move || {
        row().size_full().justify_end().pr(rem(8.)).child(
            item_buttons(&ui, &item).debug_selector(move || format!("{}-buttons", item.id())),
        )
    }))
}

/// The buttons on a card's cover, which is `aspect` times as wide as high and `top` dp under the
/// card's own top. What is a list can be played from there too.
pub fn cover_buttons(ui: &Ui, item: &Item, aspect: f32, top: f32) -> Option<Reveal> {
    let ui = has_buttons(ui).then(|| ui.clone())?;
    let item = item.clone();
    let is_list = matches!(
        item.kind(),
        Kind::Music | Kind::Videos | Kind::OwnMusic | Kind::OwnVideos
    );
    Some(reveal(move || {
        div().size_full().pt(rem(top)).child(
            div()
                .relative()
                .w_full()
                .aspect_ratio(aspect)
                .child(
                    item_buttons(&ui, &item)
                        .absolute()
                        .top(rem(6.))
                        .right(rem(6.))
                        .p(rem(2.))
                        .gap(rem(0.))
                        .rounded_full()
                        .bg(color(ColorRole::SURFACE_CONTAINER)),
                )
                .when(is_list, |cover| {
                    cover.child(
                        actions()
                            .absolute()
                            .bottom(rem(8.))
                            .left(rem(8.))
                            .child(tip(
                                IconButton::new(
                                    (item.id(), "play"),
                                    filled("play_arrow"),
                                    texts::play_all(),
                                )
                                .variant(IconButtonVariant::Filled)
                                .on_click(ui.play_list(item.media(), false)),
                                (item.id(), "play"),
                                texts::play_all(),
                            )),
                    )
                }),
        )
    }))
}

/// `button` with its name in a tooltip.
pub fn tip(
    button: impl IntoElement,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
) -> MaterialTooltip {
    MaterialTooltip::plain((id.into(), "tip"), label)
        .placement(gpui_base::Placement::Bottom)
        .trigger(button)
}
