use gpui_base::slider::{SliderState, SliderValue};
use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use super::*;

/// How far `state` is, in percent.
pub fn position(state: &Entity<SliderState>, cx: &App) -> f32 {
    match state.read(cx).value() {
        SliderValue::Single(at) | SliderValue::Range(at, _) => at,
    }
}

/// `at` percent of `length` seconds, in minutes and seconds.
pub fn time_at(at: f32, length: f32) -> String {
    let seconds = (at / 100. * length) as u32;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// A thin track on `ground`, cut where its `parts` start, with `mark` standing out. The library's
/// slider lies over it unseen and does the seeking.
pub fn seek_bar(
    state: &Entity<SliderState>,
    parts: impl IntoIterator<Item = f32>,
    mark: Option<(f32, f32)>,
    ground: Hsla,
    cx: &App,
) -> Div {
    const HEIGHT: f32 = 24.;
    const TRACK: f32 = 4.;
    const THUMB: f32 = 16.;
    /// Half the room around the thumb, in percent.
    const CLEAR: f32 = 0.5;
    let at = position(state, cx);
    let pill = |from: f32, to: f32, ink: Hsla| {
        div()
            .absolute()
            .left(relative(from / 100.))
            .w(relative((to - from).max(0.) / 100.))
            .top(rem((HEIGHT - TRACK) / 2.))
            .h(rem(TRACK))
            .rounded_full()
            .bg(ink)
    };
    let primary: Hsla = color(ColorRole::PRIMARY).into();
    let starts: Vec<f32> = parts.into_iter().collect();
    let ends = starts.iter().skip(1).copied().chain([100.]);
    let mut bar = div().relative().w_full().h(rem(HEIGHT));
    for (start, end) in starts.iter().copied().zip(ends) {
        // The gap between two parts.
        let end = if end < 100. { end - 0.3 } else { end };
        if start < at - CLEAR {
            bar = bar.child(pill(start, end.min(at - CLEAR), primary));
        }
        if end > at + CLEAR {
            bar = bar.child(pill(start.max(at + CLEAR), end, ground));
        }
    }
    let bar = bar
        .children(mark.map(|(from, to)| pill(from, to, if at > to { white() } else { primary })))
        .child(
            div()
                .absolute()
                .left(relative(at / 100.))
                .ml(rem(-2.))
                .top(rem((HEIGHT - THUMB) / 2.))
                .w(rem(4.))
                .h(rem(THUMB))
                .rounded_full()
                .bg(primary),
        );
    div()
        .relative()
        .flex_1()
        .min_w_0()
        .h(rem(HEIGHT))
        .child(bar)
        .child(
            row()
                .absolute()
                .inset_0()
                .opacity(0.)
                .child(MaterialSlider::new(state, "Position")),
        )
}
