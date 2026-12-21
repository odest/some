//! Leaves out of a frame what is far from the window. An item that was drawn once keeps its size
//! while it is away, so nothing moves when it goes or comes back.

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use super::Ui;

/// An item of a list, with the page the list is on and its columns.
type Key = (usize, &'static str, usize, usize);

pub type Places = Rc<RefCell<HashMap<Key, Place>>>;

/// Where an item was in the last frame.
pub struct Place {
    bounds: Bounds<Pixels>,
    /// How wide it was when its height was measured.
    width: Pixels,
    /// It has to be drawn again to know its height, or because it came into the window.
    due: bool,
}

impl Ui {
    /// Item `index` of `list`, built only if it was near the window in the last frame. Otherwise
    /// an empty element as high as it, `width` wide or as wide as its column.
    pub fn lazy(
        &self,
        list: &'static str,
        columns: usize,
        index: usize,
        width: Option<f32>,
        build: impl FnOnce() -> Div,
    ) -> Lazy {
        let key = (self.depth, list, columns, index);
        let away = self
            .places
            .borrow()
            .get(&key)
            .filter(|place| !place.due && !self.is_near(place.bounds))
            .map(|place| place.bounds.size.height);
        let child = match away {
            Some(height) => div()
                .h(height)
                .flex_shrink_0()
                .map(|item| match width {
                    Some(width) => item.w(rem(width)),
                    None => item.w_full(),
                })
                .into_any_element(),
            None => build().into_any_element(),
        };
        Lazy {
            child,
            built: away.is_none(),
            key,
            places: self.places.clone(),
        }
    }

    /// Whether something is in the window or less than half its size away.
    fn is_near(&self, bounds: Bounds<Pixels>) -> bool {
        let (width, height) = (self.window.width, self.window.height);
        bounds.right() > -width / 2.
            && bounds.left() < width * 1.5
            && bounds.bottom() > -height / 2.
            && bounds.top() < height * 1.5
    }
}

/// See [`Ui::lazy`].
pub struct Lazy {
    child: AnyElement,
    built: bool,
    key: Key,
    places: Places,
}

impl Element for Lazy {
    type RequestLayoutState = ();
    type PrepaintState = ();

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
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.prepaint(window, cx);
        let mut places = self.places.borrow_mut();
        let place = places.entry(self.key).or_insert(Place {
            bounds,
            width: bounds.size.width,
            due: false,
        });
        place.bounds = bounds;
        if self.built {
            place.width = bounds.size.width;
            place.due = false;
            return;
        }
        let shows = bounds.intersects(&Bounds::new(Point::default(), window.viewport_size()));
        if shows || (bounds.size.width - place.width).abs() > px(0.5) {
            place.due = true;
            window.request_animation_frame();
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}
