//! The timeline of a song or a video, with the part of it that is kept.

use std::{cell::Cell, rc::Rc, sync::Arc};

use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use super::*;
use crate::{
    bench::{Bench, FRAMES, Grip, Job, LEAP, Look, Tool},
    words,
};

/// How wide what an end is held by is. It lies outside the part, so there is as much room at both
/// sides of the timeline.
const HANDLE: f32 = 18.;
/// How far beside a handle the pointer still takes hold of it.
const REACH: f32 = 14.;
/// How high the frames or the sound are.
const HEIGHT: f32 = 72.;
/// How thick the lines are that join the two ends.
const EDGE: f32 = 3.;
const CORNER: f32 = 12.;
/// How much wider than the timeline what shows the place is, above and below.
const OVER: f32 = 6.;
/// How far a key moves the place, in seconds.
const STEP: f64 = 1.;

/// Where the pointer takes hold, by its place and that of the ends, all from the left.
fn grip_at(x: f32, start: f32, end: f32) -> Grip {
    // In a short part there is still room between the ends to go to a place.
    let within = REACH.min((end - start) / 3.);
    if x < start && x >= start - HANDLE - REACH {
        // Where the reach of both overlaps, the nearest is meant.
        Grip::Start
    } else if x > end && x <= end + HANDLE + REACH {
        Grip::End
    } else if (0. ..=within).contains(&(x - start)) {
        Grip::Start
    } else if (0. ..=within).contains(&(end - x)) {
        Grip::End
    } else {
        Grip::Place
    }
}

/// The timeline of `job`, `width` dp wide, with the ends of the part where one is cut out.
pub fn timeline(ui: &Ui, bench: &Bench, job: &Job, width: f32) -> Div {
    let cuts = job.tool == Tool::Cut;
    let side = if cuts { HANDLE } else { 0. };
    let length = job.about.seconds.max(0.1);
    let part = |second: f64| (second / length).clamp(0., 1.) as f32;
    let (from, until) = (part(job.span.from), part(job.span.until));
    let at = part(job.preview.at);
    let inner = width - 2. * side;
    let look = match &job.look {
        Look::Frames(frames) => film(frames, inner).into_any_element(),
        Look::Loudness(parts) => wave(parts.clone(), from, until).into_any_element(),
    };
    let veil = |left: f32, right: f32| {
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .left(relative(left))
            .w(relative((right - left).max(0.)))
            .bg(translucent(ColorRole::SURFACE_CONTAINER, 0.72))
    };
    let is_film = matches!(job.look, Look::Frames(_));
    let edge = || {
        div()
            .absolute()
            .left(relative(from))
            .w(relative(until - from))
            .h(rem(EDGE))
            .bg(color(ColorRole::PRIMARY))
    };
    let starts = bench.grip == Some(Grip::Start);
    let held = bench.grip.map(|grip| {
        let second = match grip {
            Grip::Start => job.span.from,
            Grip::End => job.span.until,
            Grip::Place => job.preview.at,
        };
        bubble(part(second), second)
    });
    let track = div()
        .debug_selector(|| "timeline-track".into())
        .relative()
        .mx(rem(side))
        .h(rem(HEIGHT))
        .child(look)
        .when(is_film, |track| {
            track.child(veil(0., from)).child(veil(until, 1.))
        })
        .children(starts.then(|| marks(&job.span.starts, length, inner)))
        .when(cuts, |track| {
            track
                .child(edge().top_0())
                .child(edge().bottom_0())
                .child(handle(ui, bench, job, Grip::Start, from))
                .child(handle(ui, bench, job, Grip::End, until))
        })
        .child(playhead(ui, bench, job, at))
        .children(held)
        .child(pointer(ui, job, length, side));
    div()
        .debug_selector(|| "timeline".into())
        .w_full()
        .py(rem(OVER))
        .child(track)
}

/// What takes the pointer, over all of the timeline and the room beside it.
fn pointer(ui: &Ui, job: &Job, length: f64, side: f32) -> impl IntoElement {
    let place = Rc::new(Cell::new(Bounds::<Pixels>::default()));
    let (from, until) = (job.span.from, job.span.until);
    let cuts = job.tool == Tool::Cut;
    let app = ui.app.clone();
    let second = move |x: Pixels, bounds: Bounds<Pixels>| {
        f64::from((x - bounds.left()) / bounds.size.width.max(px(1.))) * length
    };
    let measured = place.clone();
    let watcher = canvas(
        move |bounds, _, _| {
            measured.set(bounds);
        },
        move |bounds, _, window, _| {
            // The part of it that stands for the length, without the room for the handles
            let side = rem(side).to_pixels(window.rem_size());
            let track = Bounds::from_corners(
                point(bounds.left() + side, bounds.top()),
                point(bounds.right() - side, bounds.bottom()),
            );
            let moved = app.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                let _ = moved.update(cx, |app, cx| {
                    if app.bench.grip.is_none() {
                        return;
                    }
                    if event.pressed_button == Some(MouseButton::Left) {
                        app.drag_to(second(event.position.x, track));
                    } else {
                        // It was let go of outside the window.
                        app.let_go(cx);
                    }
                    cx.notify();
                });
            });
            let app = app.clone();
            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                    let _ = app.update(cx, |app, cx| {
                        if app.bench.grip.is_some() {
                            app.let_go(cx);
                            cx.notify();
                        }
                    });
                }
            });
        },
    )
    .size_full();
    let ui = ui.clone();
    div()
        .id("timeline-pointer")
        .absolute()
        .top(rem(-OVER))
        .bottom(rem(-OVER))
        .left(rem(-side))
        .right(rem(-side))
        .cursor_pointer()
        .child(watcher)
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            let unit = rem(1.).to_pixels(window.rem_size());
            let bounds = place.get();
            let track = bounds.size.width / unit - 2. * side;
            let x = (event.position.x - bounds.left()) / unit - side;
            let place = |second: f64| (second / length) as f32 * track;
            let grip = match cuts {
                true => grip_at(x, place(from), place(until)),
                false => Grip::Place,
            };
            let second = f64::from(x / track.max(1.)) * length;
            ui.on(move |app, _: &MouseDownEvent, window, cx| {
                let focus = &app.bench.focus[grip as usize];
                window.focus(focus, cx);
                app.grab(grip, second);
            })(event, window, cx);
            cx.stop_propagation();
        })
}

/// What an end of the part is held by, at `at` from 0 to 1.
fn handle(ui: &Ui, bench: &Bench, job: &Job, grip: Grip, at: f32) -> Stateful<Div> {
    let starts = grip == Grip::Start;
    let is_held = bench.grip == Some(grip);
    let line = div()
        .w(rem(if is_held { 5. } else { 3. }))
        .h(rem(24.))
        .rounded_full()
        .bg(color(ColorRole::ON_PRIMARY));
    let second = if starts {
        job.span.from
    } else {
        job.span.until
    };
    let handle = row()
        .justify_center()
        .absolute()
        .top_0()
        .bottom_0()
        .left(relative(at))
        .w(rem(HANDLE))
        .bg(color(ColorRole::PRIMARY))
        .map(|handle| {
            if starts {
                handle.ml(rem(-HANDLE)).rounded_l(rem(CORNER))
            } else {
                handle.rounded_r(rem(CORNER))
            }
        })
        .child(line);
    slider(ui, bench, job, grip, second, handle)
}

/// Where it plays.
fn playhead(ui: &Ui, bench: &Bench, job: &Job, at: f32) -> Stateful<Div> {
    const WIDTH: f32 = 4.;
    const RIM: f32 = 2.;
    let line = div()
        .size_full()
        .rounded_full()
        .bg(color(ColorRole::ON_SURFACE));
    // A rim in the ground's colour sets it off from bright and from dark frames.
    let head = div()
        .absolute()
        .top(rem(-OVER))
        .bottom(rem(-OVER))
        .left(relative(at))
        .ml(rem(-WIDTH / 2. - RIM))
        .w(rem(WIDTH + 2. * RIM))
        .p(rem(RIM))
        .rounded_full()
        .bg(color(ColorRole::SURFACE_CONTAINER))
        .child(line);
    slider(ui, bench, job, Grip::Place, job.preview.at, head)
}

/// Makes `element` a slider for the keyboard and for screen readers, which is at `second`.
fn slider(
    ui: &Ui,
    bench: &Bench,
    job: &Job,
    grip: Grip,
    second: f64,
    element: Div,
) -> Stateful<Div> {
    let length = job.about.seconds;
    let step = if grip == Grip::Place { STEP } else { 0.1 };
    let turn = move |by: f64| ui.on(move |app, _: &(), _, _| app.move_grip(grip, by));
    let (more, less) = (turn(step), turn(-step));
    element
        .id(("timeline-grip", grip as usize))
        .debug_selector(move || format!("grip-{grip:?}"))
        .track_focus(&bench.focus[grip as usize])
        .focus_visible(|style| style.border_3().border_color(color(ColorRole::SECONDARY)))
        .role(Role::Slider)
        .aria_label(grip.name())
        .aria_numeric_value(second)
        .aria_min_numeric_value(0.)
        .aria_max_numeric_value(length)
        .aria_numeric_value_step(step)
        .on_a11y_action(AccessibleAction::Increment, move |_, window, cx| {
            more(&(), window, cx);
        })
        .on_a11y_action(AccessibleAction::Decrement, move |_, window, cx| {
            less(&(), window, cx);
        })
        .on_key_down({
            let app = ui.app.clone();
            move |event: &KeyDownEvent, _, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let by = match event.keystroke.key.as_str() {
                    "left" | "down" => -step,
                    "right" | "up" => step,
                    "pagedown" => -LEAP,
                    "pageup" => LEAP,
                    "home" => -length,
                    "end" => length,
                    _ => return,
                };
                let _ = app.update(cx, |app, cx| {
                    app.move_grip(grip, by);
                    cx.notify();
                });
                cx.stop_propagation();
            }
        })
}

/// The time at what the pointer holds, over it.
fn bubble(at: f32, second: f64) -> Div {
    const WIDTH: f32 = 72.;
    div()
        .absolute()
        .bottom(rem(HEIGHT + OVER + 4.))
        .left(relative(at))
        .ml(rem(-WIDTH / 2.))
        .w(rem(WIDTH))
        .child(
            row().justify_center().child(
                row()
                    .h(rem(32.))
                    .px(rem(12.))
                    .rounded_full()
                    .bg(color(ColorRole::INVERSE_SURFACE))
                    .child(text(
                        TypeRole::LabelLarge,
                        ColorRole::INVERSE_ON_SURFACE,
                        words::exact(second),
                    )),
            ),
        )
}

/// Marks the places where a video can start, unless they are too close to each other to be seen.
fn marks(starts: &[f64], length: f64, width: f32) -> Div {
    const SIZE: f32 = 6.;
    let apart = width / starts.len().max(1) as f32;
    let shown = if apart >= 2.5 * SIZE { starts } else { &[] };
    div().absolute().inset_0().children(shown.iter().map(|at| {
        div()
            .absolute()
            .bottom(rem(EDGE + 4.))
            .left(relative((at / length) as f32))
            .ml(rem(-SIZE / 2.))
            .size(rem(SIZE))
            .rounded_full()
            .bg(white())
            .border_1()
            .border_color(black())
    }))
}

/// As many of `frames` beside each other as fit in `width`, each in its proportions.
fn film(frames: &[Arc<RenderImage>], width: f32) -> Div {
    let proportions = frames.first().map_or(16. / 9., |frame| {
        let size = frame.size(0);
        i32::from(size.width) as f32 / i32::from(size.height).max(1) as f32
    });
    let count = (width / (HEIGHT * proportions)).ceil().max(1.) as usize;
    let count = count.min(FRAMES);
    // The outermost ones have the corners of the handles.
    let corners = |index: usize| {
        let at = |outermost: bool| if outermost { rem(CORNER) } else { rem(0.) };
        (at(index == 0), at(index + 1 == count))
    };
    row().size_full().children((0..count).map(|index| {
        // The one whose time is in the middle of its place
        let frame = (2 * index + 1) * FRAMES / (2 * count);
        let (left, right) = corners(index);
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .rounded_l(left)
            .rounded_r(right)
            .bg(color(ColorRole::SURFACE_CONTAINER_HIGHEST))
            .children(frames.get(frame).map(|frame| {
                img(frame.clone())
                    .size_full()
                    .rounded_l(left)
                    .rounded_r(right)
                    .object_fit(ObjectFit::Cover)
            }))
    }))
}

/// How loud a song is all along, in bars that stand out within the part.
fn wave(parts: Rc<[f32]>, from: f32, until: f32) -> impl IntoElement {
    const BAR: f32 = 3.;
    const GAP: f32 = 2.;
    let (inside, outside) = (color(ColorRole::PRIMARY), color(ColorRole::OUTLINE_VARIANT));
    let ground = translucent(ColorRole::PRIMARY, 0.12);
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let unit = rem(1.).to_pixels(window.rem_size());
            let (width, height) = (bounds.size.width, bounds.size.height);
            let kept = Bounds::new(
                point(bounds.left() + width * from, bounds.top()),
                size(width * (until - from), height),
            );
            window.paint_quad(fill(kept, ground));
            let count = (width / (unit * (BAR + GAP))).floor().max(1.) as usize;
            for index in 0..count {
                let at = |index: usize| index * parts.len() / count;
                let loud = parts[at(index)..at(index + 1).max(at(index) + 1).min(parts.len())]
                    .iter()
                    .copied()
                    .fold(0., f32::max);
                // Silence is a row of dots.
                let high = (height * 0.8 * loud).max(unit * BAR);
                let middle = (index as f32 + 0.5) / count as f32;
                let bar = Bounds::centered_at(
                    point(bounds.left() + width * middle, bounds.center().y),
                    size(unit * BAR, high),
                );
                let is_kept = (from..=until).contains(&middle);
                let ink = if is_kept { inside } else { outside };
                window.paint_quad(fill(bar, ink).corner_radii(unit * BAR / 2.));
            }
        },
    )
    .size_full()
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    #[test]
    fn the_pointer_takes_hold_of_the_end_it_is_near() {
        // On the handles, which lie outside the part, and a little beside them
        assert_eq!(grip_at(95., 100., 400.), Grip::Start);
        assert_eq!(grip_at(110., 100., 400.), Grip::Start);
        assert_eq!(grip_at(410., 100., 400.), Grip::End);
        assert_eq!(grip_at(390., 100., 400.), Grip::End);
        assert_eq!(grip_at(250., 100., 400.), Grip::Place);
        assert_eq!(grip_at(20., 100., 400.), Grip::Place);
        assert_eq!(grip_at(500., 100., 400.), Grip::Place);
    }

    #[test]
    fn a_short_part_can_be_held_at_both_ends_and_between_them() {
        assert_eq!(grip_at(98., 100., 112.), Grip::Start);
        assert_eq!(grip_at(106., 100., 112.), Grip::Place);
        assert_eq!(grip_at(114., 100., 112.), Grip::End);
    }
}
