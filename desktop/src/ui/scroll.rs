//! Scrolling with a mouse: the wheel glides instead of jumping, shelves can be dragged, and
//! whatever moves a list next takes over from where the last movement got to. Touchpads scroll
//! smoothly themselves, so GPUI handles them.

use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

use gpui_base::ScrollbarHandle;
use gpui_kit::{prelude::*, *};

/// Settles in about a quarter of a second without passing its target.
const GLIDE: SpringConfig = SpringConfig::new(484., 44., 1.);
/// How far one line of the wheel scrolls. Windows sends three for each notch.
const WHEEL_LINE: f32 = 33.;
/// How far a press moves before it drags.
const DRAG_START: f32 = 6.;
/// How long a let go shelf would keep its speed, which decides where it stops.
const FLING: f32 = 0.2;
/// A pointer that rests this long before it lets go doesn't fling.
const REST: Duration = Duration::from_millis(80);

/// A list's scroll position, and what is moving it.
#[derive(Clone)]
pub struct Scroller {
    pub handle: ScrollHandle,
    axis: Axis,
    motion: Rc<RefCell<Motion>>,
}

#[derive(Default)]
struct Motion {
    /// Where it is gliding to.
    target: Option<f32>,
    /// Where the last frame of the glide left it. Anything else has moved it since if it isn't
    /// there anymore.
    left_at: f32,
    velocity: f32,
    last_frame: Option<Instant>,
    /// Whether a frame is on its way.
    running: bool,
    drag: Option<Drag>,
    /// The way a button turned it last, until something else scrolls it.
    turned: Option<f32>,
    hovered: bool,
}

struct Drag {
    pointer: f32,
    offset: f32,
    active: bool,
    /// The last movement, for the speed it is let go with.
    last: (Instant, f32),
}

/// For the scrollbar of a page, which starts under the page's round corner. That makes it shorter than the
/// page, so it would take one that just fits for one that doesn't, and show with nothing to scroll.
impl ScrollbarHandle for Scroller {
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        self.handle.bounds()
    }

    fn offset(&self) -> Point<Pixels> {
        self.handle.offset()
    }

    fn set_offset(&self, offset: Point<Pixels>) {
        self.handle.set_offset(offset);
    }

    fn content_size(&self) -> Size<Pixels> {
        if self.end() > 0. {
            self.handle.content_size()
        } else {
            Size::default()
        }
    }
}

impl Scroller {
    pub fn new(axis: Axis) -> Self {
        Self {
            handle: ScrollHandle::new(),
            axis,
            motion: Rc::default(),
        }
    }

    /// How far the list is scrolled, zero or less. GPUI adds a wheel's distance to its own
    /// offset first and limits it while drawing, so that one can be outside the list.
    pub fn offset(&self) -> f32 {
        self.limit(f32::from(self.handle.offset().along(self.axis)))
    }

    /// The farthest the list scrolls, zero or more.
    fn end(&self) -> f32 {
        f32::from(self.handle.max_offset().along(self.axis)).max(0.)
    }

    fn limit(&self, offset: f32) -> f32 {
        offset.clamp(-self.end(), 0.)
    }

    fn viewport(&self) -> f32 {
        f32::from(self.handle.bounds().size.along(self.axis))
    }

    fn put(&self, offset: f32) {
        self.handle
            .set_offset(self.handle.offset().apply_along(self.axis, |_| px(offset)));
    }

    /// Where it will be once it stops.
    fn goal(&self) -> f32 {
        self.motion.borrow().target.unwrap_or_else(|| self.offset())
    }

    fn stop(&self) {
        let mut motion = self.motion.borrow_mut();
        motion.target = None;
        motion.velocity = 0.;
    }

    /// Glides to `target`, on from the speed it already has. `view` is what draws the list.
    pub fn glide(&self, target: f32, view: EntityId, window: &mut Window, cx: &mut App) {
        let target = self.limit(target).round();
        if cx.reduce_motion() {
            self.stop();
            self.put(target);
            cx.notify(view);
            return;
        }
        let starts = {
            let mut motion = self.motion.borrow_mut();
            motion.target = Some(target);
            if !motion.running {
                motion.left_at = self.offset();
                motion.last_frame = None;
            }
            !std::mem::replace(&mut motion.running, true)
        };
        if starts {
            self.next_frame(view, window);
        }
    }

    fn next_frame(&self, view: EntityId, window: &mut Window) {
        let scroller = self.clone();
        window.on_next_frame(move |window, cx| {
            if scroller.step() {
                cx.notify(view);
                scroller.next_frame(view, window);
            }
        });
    }

    /// Moves the glide on by the time since its last frame, and says whether it goes on.
    fn step(&self) -> bool {
        /// After a longer pause than this the list doesn't leap to catch up.
        const LONGEST: f32 = 0.05;
        const FIRST: f32 = 1. / 60.;
        let mut motion = self.motion.borrow_mut();
        let at = self.offset();
        let moved = (at - motion.left_at).abs() > 1.;
        let Some(target) = motion.target.filter(|_| !moved) else {
            motion.running = false;
            motion.target = None;
            motion.velocity = 0.;
            return false;
        };
        let now = Instant::now();
        let passed = motion.last_frame.map_or(FIRST, |last| {
            now.duration_since(last).as_secs_f32().min(LONGEST)
        });
        motion.last_frame = Some(now);
        let next = GLIDE.step(
            SpringState {
                position: at,
                velocity: motion.velocity,
            },
            target,
            passed,
        );
        let position = self.limit(next.position);
        if (position - target).abs() < 0.5 && next.velocity.abs() < 20. {
            // One more frame draws it there, and finds nothing left to do.
            motion.target = None;
            motion.velocity = 0.;
            motion.left_at = target;
            self.put(target);
        } else {
            motion.velocity = next.velocity;
            motion.left_at = position;
            self.put(position);
        }
        true
    }

    /// Where a wheel's `lines` lead from where it is going already.
    fn wheel_target(&self, lines: f32) -> f32 {
        // Windows can be set to a screen at a time, which comes as a huge number of lines.
        let page = self.viewport() * 0.9;
        self.goal() + (lines * WHEEL_LINE).clamp(-page, page)
    }

    /// Turns to the items after those it shows, or before them where `direction` is 1. They come
    /// every `stride`.
    pub fn turn(
        &self,
        direction: f32,
        stride: f32,
        view: EntityId,
        window: &mut Window,
        cx: &mut App,
    ) {
        let whole = (self.viewport() / stride).floor().max(1.);
        let from = (self.goal() / stride).round();
        self.motion.borrow_mut().turned = Some(direction);
        self.glide((from + direction * whole) * stride, view, window, cx);
    }

    /// Whether a button turned it in `direction` last.
    pub fn was_turned(&self, direction: f32) -> bool {
        self.motion.borrow().turned == Some(direction)
    }

    /// Whether the pointer is within the list's bounds, even over a button that lies on it.
    pub fn is_hovered(&self) -> bool {
        self.motion.borrow().hovered
    }

    fn press(&self, pointer: f32) {
        self.stop();
        self.motion.borrow_mut().turned = None;
        self.motion.borrow_mut().drag = Some(Drag {
            pointer,
            offset: self.offset(),
            active: false,
            last: (Instant::now(), pointer),
        });
    }

    /// Follows the pointer, and says whether it drags the list.
    fn follow(&self, pointer: f32) -> bool {
        let offset = {
            let mut motion = self.motion.borrow_mut();
            let Motion { drag, velocity, .. } = &mut *motion;
            let Some(drag) = drag else {
                return false;
            };
            if !drag.active {
                if (pointer - drag.pointer).abs() < DRAG_START {
                    return false;
                }
                // From here, so that it doesn't leap by the distance the press took.
                drag.active = true;
                drag.pointer = pointer;
            }
            let now = Instant::now();
            let passed = now.duration_since(drag.last.0).as_secs_f32();
            if passed > 0.001 {
                let speed = (pointer - drag.last.1) / passed;
                *velocity = *velocity * 0.4 + speed * 0.6;
                drag.last = (now, pointer);
            }
            drag.offset + pointer - drag.pointer
        };
        self.put(self.limit(offset));
        true
    }

    /// Lets go of a drag, and says whether there was one.
    fn release(&self, stride: f32, view: EntityId, window: &mut Window, cx: &mut App) -> bool {
        let Some(drag) = self.motion.borrow_mut().drag.take() else {
            return false;
        };
        if !drag.active {
            return false;
        }
        if drag.last.0.elapsed() > REST {
            self.motion.borrow_mut().velocity = 0.;
        }
        let ahead = self.offset() + self.motion.borrow().velocity * FLING;
        self.glide((ahead / stride).round() * stride, view, window, cx);
        true
    }

    /// Takes the mouse for the relative element it is put in last, over everything in it.
    /// Pressing what lies under it still works.
    pub fn wheel(&self) -> impl IntoElement + use<> {
        self.input(None)
    }

    /// [`Self::wheel`], and dragging. Let go, it stops at an item, where they come every
    /// `stride`.
    pub fn drag(&self, stride: f32) -> impl IntoElement + use<> {
        self.input(Some(stride))
    }

    fn input(&self, stride: Option<f32>) -> impl IntoElement + use<> {
        let scroller = self.clone();
        canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |_, hitbox, window, _| {
                scroller.listen_to_wheel(hitbox.clone(), window);
                if let Some(stride) = stride {
                    scroller.listen_to_drag(hitbox, stride, window);
                }
            },
        )
        .absolute()
        .inset_0()
    }

    fn listen_to_wheel(&self, hitbox: Hitbox, window: &mut Window) {
        let scroller = self.clone();
        let view = window.current_view();
        window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble || !hitbox.should_handle_scroll(window) {
                return;
            }
            let ScrollDelta::Lines(lines) = event.delta else {
                scroller.stop();
                return;
            };
            // Only what goes its way: the wheel over a shelf still scrolls the page.
            let along = lines.along(scroller.axis);
            if along.abs() <= lines.along(scroller.axis.invert()).abs() {
                return;
            }
            cx.stop_propagation();
            scroller.motion.borrow_mut().turned = None;
            let target = scroller.wheel_target(along);
            scroller.glide(target, view, window, cx);
        });
    }

    fn listen_to_drag(&self, hitbox: Hitbox, stride: f32, window: &mut Window) {
        let view = window.current_view();
        let axis = self.axis;
        let scroller = self.clone();
        let over = hitbox.clone();
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, _| {
            if phase == DispatchPhase::Bubble
                && event.button == MouseButton::Left
                && over.is_hovered(window)
                && scroller.end() > 0.
            {
                scroller.press(f32::from(event.position.along(axis)));
            }
        });
        let scroller = self.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture {
                let hovered = hitbox.bounds.contains(&event.position);
                if hovered != scroller.is_hovered() {
                    scroller.motion.borrow_mut().hovered = hovered;
                    cx.notify(view);
                }
                return;
            }
            if event.pressed_button != Some(MouseButton::Left) {
                // It was let go where the window didn't hear of it.
                scroller.release(stride, view, window, cx);
            } else if scroller.follow(f32::from(event.position.along(axis))) {
                cx.notify(view);
            }
        });
        let scroller = self.clone();
        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
            // Before the item under the pointer, which would take it for a click.
            if phase == DispatchPhase::Bubble
                && event.button == MouseButton::Left
                && scroller.release(stride, view, window, cx)
            {
                cx.stop_propagation();
            }
        });
    }
}
