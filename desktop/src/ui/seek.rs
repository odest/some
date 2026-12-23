use gpui_base::slider::SliderState;
use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use super::*;

/// A thin track on `ground` that is full up to `at` percent and stands out up to `loaded` percent, cut
/// where its `parts` start, with `marks` standing out, both in percent. The library's slider lies over
/// it unseen and does the seeking.
pub fn seek_bar(
    state: &Entity<SliderState>,
    at: f32,
    loaded: f32,
    parts: impl IntoIterator<Item = f32>,
    marks: impl IntoIterator<Item = (f32, f32)>,
    ground: Hsla,
) -> Div {
    const HEIGHT: f32 = 24.;
    const TRACK: f32 = 4.;
    const THUMB: f32 = 16.;
    /// Half the room around the thumb, in percent.
    const CLEAR: f32 = 0.5;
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
    let mut bar = div()
        .debug_selector(|| "seek-bar".into())
        .relative()
        .w_full()
        .h(rem(HEIGHT));
    for (start, end) in starts.iter().copied().zip(ends) {
        // The gap between two parts.
        let end = if end < 100. { end - 0.3 } else { end };
        if start < at - CLEAR {
            bar = bar.child(pill(start, end.min(at - CLEAR), primary));
        }
        if end > at + CLEAR {
            let start = start.max(at + CLEAR);
            bar = bar.child(pill(start, end, ground));
            // Twice the ground, which lets what is under it through.
            if loaded > start {
                bar = bar.child(pill(start, end.min(loaded), ground));
            }
        }
    }
    let marks = marks.into_iter().flat_map(|(from, to)| {
        // Each stands out from what is around it.
        let behind = (from, to.min(at - CLEAR), white());
        let ahead = (from.max(at + CLEAR), to, primary);
        [behind, ahead]
            .into_iter()
            .filter(|(from, to, _)| from < to)
    });
    let bar = bar
        .children(marks.map(|(from, to, ink)| pill(from, to, ink)))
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
                .child(MaterialSlider::new(state, t("Position"))),
        )
}
