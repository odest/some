//! Leaves out of a frame what is far from the window. An item that was drawn once keeps its size
//! while it is away, so nothing moves when it goes or comes back. Long lists come in blocks of
//! rows, of which those far away are one empty element each.

use std::{cell::RefCell, collections::HashMap, ops::Range, rc::Rc};

use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use super::Ui;

/// Where something of a list is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    /// The page it is on, by how many are under it
    depth: usize,
    list: &'static str,
    columns: usize,
    /// The item, or the first one of the block
    index: usize,
    block: bool,
}

/// Where an item or a block was in the last frame.
struct Place {
    bounds: Bounds<Pixels>,
    /// How wide it was when its height was measured.
    width: Pixels,
    /// It has to be drawn again to know its height, or because it came into the window.
    due: bool,
    /// Whether it was left out of that frame.
    away: bool,
}

#[derive(Default)]
pub struct Places {
    places: HashMap<Key, Place>,
    /// How high a row is in the first block of a list that was measured, and how wide, by the
    /// list's page, its name, and its columns. With every block's own the page would never rest.
    rows: HashMap<(usize, &'static str, usize), Size<Pixels>>,
}

impl Places {
    /// Forgets where the items in a block were, if it was left out of the last frame and they with
    /// it. They may have come near since.
    fn come_back(&mut self, block: Key, items: Range<usize>) {
        if self.places.get(&block).is_some_and(|place| place.away) {
            for index in items {
                self.places.remove(&Key {
                    index,
                    block: false,
                    ..block
                });
            }
        }
    }

    /// Forgets what is on page `depth` and those over it.
    pub fn forget(&mut self, depth: usize) {
        self.places.retain(|key, _| key.depth < depth);
        self.rows.retain(|(at, ..), _| *at < depth);
    }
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
        let key = Key {
            depth: self.depth,
            list,
            columns,
            index,
            block: false,
        };
        let away = self
            .places
            .borrow()
            .places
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
            rows: 0,
            places: self.places.clone(),
        }
    }

    /// The items of `list` at `indices`, `rows` rows of `columns` at a time, with `gap` between
    /// the rows. `build` builds such a block. One that was never drawn is taken to be as high as
    /// another.
    pub fn blocks(
        &self,
        list: &'static str,
        columns: usize,
        indices: Range<usize>,
        rows: usize,
        gap: f32,
        build: impl Fn(Range<usize>) -> Div,
    ) -> Div {
        /// How many blocks are drawn before the height of any is known.
        const FIRST: usize = 2;
        let size = rows * columns.max(1);
        if indices.len() <= size {
            return build(indices);
        }
        let known = (self.depth, list, columns);
        let known = self.places.borrow().rows.get(&known).copied();
        let blocks = indices
            .clone()
            .step_by(size)
            .enumerate()
            .map(|(at, start)| {
                let range = start..indices.end.min(start + size);
                let key = Key {
                    depth: self.depth,
                    list,
                    columns,
                    index: start,
                    block: true,
                };
                let rows = range.len().div_ceil(columns.max(1));
                let away = match (self.places.borrow().places.get(&key), known) {
                    (Some(place), _) if place.due || self.is_near(place.bounds) => None,
                    (Some(place), Some(row)) if !place.is_measured() => {
                        Some(row.height * rows as f32)
                    }
                    (Some(place), _) => Some(place.bounds.size.height),
                    (None, Some(row)) => Some(row.height * rows as f32),
                    (None, None) if at < FIRST => None,
                    // Far enough away to be left out.
                    (None, None) => Some(self.window.height),
                };
                Lazy {
                    child: match away {
                        Some(height) => div().w_full().h(height).flex_shrink_0().into_any_element(),
                        None => {
                            self.places.borrow_mut().come_back(key, range.clone());
                            build(range).into_any_element()
                        }
                    },
                    built: away.is_none(),
                    key,
                    rows,
                    places: self.places.clone(),
                }
            });
        let blocks: Vec<_> = blocks.collect();
        super::column().w_full().gap(rem(gap)).children(blocks)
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

impl Place {
    /// Whether its height is that of what it holds at its width.
    fn is_measured(&self) -> bool {
        (self.bounds.size.width - self.width).abs() <= px(0.5)
    }
}

/// See [`Ui::lazy`] and [`Ui::blocks`].
pub struct Lazy {
    child: AnyElement,
    built: bool,
    key: Key,
    /// How many rows a block has.
    rows: usize,
    places: Rc<RefCell<Places>>,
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
        let Key {
            depth,
            list,
            columns,
            block,
            ..
        } = self.key;
        let mut places = self.places.borrow_mut();
        let place = places.places.entry(self.key).or_insert(Place {
            bounds,
            // A block that is only guessed at has no width it was measured at.
            width: if self.built {
                bounds.size.width
            } else {
                px(0.)
            },
            due: false,
            away: !self.built,
        });
        place.bounds = bounds;
        place.away = !self.built;
        if self.built {
            place.width = bounds.size.width;
            place.due = false;
            if block {
                let row = size(bounds.size.width, bounds.size.height / self.rows as f32);
                let known = places.rows.entry((depth, list, columns)).or_insert(row);
                if (known.width - row.width).abs() > px(0.5) {
                    *known = row;
                }
            }
            return;
        }
        let shows = bounds.intersects(&Bounds::new(Point::default(), window.viewport_size()));
        // A block's height is guessed again, rather than drawing all of them.
        if shows || (!block && !place.is_measured()) {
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
