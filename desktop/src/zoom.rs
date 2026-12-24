//! Filling the window with a video of another shape, which cuts it off at two sides. As on the phone a
//! pinch does it, on a touchpad, and so does the wheel with Ctrl held, which is a mouse's pinch.

use std::time::Duration;

use gpui_kit::*;

use crate::{
    app::{Player, SomeApp},
    language::texts,
};

/// How far two fingers have to spread, or come together.
const SPREAD: f32 = 1.1;
/// How long it says what a pinch did.
const TELL: Duration = Duration::from_secs(2);

/// How a video lies in a window that it has for itself.
#[derive(Default)]
pub struct Zoom {
    fills: bool,
    /// How far the fingers have spread since a pinch started, until it did something
    spread: Option<f32>,
    /// Takes away the word on what a pinch did
    telling: Option<Task<()>>,
}

impl Zoom {
    /// What a pinch just did.
    pub fn told(&self) -> Option<&'static str> {
        self.telling.as_ref()?;
        Some(if self.fills {
            texts::player_zoom_fill()
        } else {
            texts::player_zoom_original()
        })
    }
}

impl SomeApp {
    /// Whether the video is alone in the window, `wide` or not, rather than on its page.
    pub fn can_zoom(&self, wide: bool) -> bool {
        self.player == Some(Player::Video) && (self.full || !wide)
    }

    /// Whether the video fills a window that it is alone in.
    pub fn fills(&self, wide: bool) -> bool {
        self.zoom.fills && self.can_zoom(wide)
    }

    pub fn pinch(&mut self, event: &PinchEvent, cx: &mut Context<Self>) {
        if event.phase == TouchPhase::Started {
            self.zoom.spread = Some(1.);
        }
        let Some(spread) = &mut self.zoom.spread else {
            return;
        };
        *spread *= 1. + event.delta;
        let spread = *spread;
        if !(1. / SPREAD..=SPREAD).contains(&spread) {
            // Once in every pinch, however far it goes on.
            self.zoom.spread = None;
            self.fill_window(spread > 1., cx);
        }
    }

    /// Fills the window with the video, or shows all of it again.
    pub fn fill_window(&mut self, fills: bool, cx: &mut Context<Self>) {
        self.zoom.fills = fills;
        self.zoom.telling = Some(cx.spawn(async move |app, cx| {
            cx.background_executor().timer(TELL).await;
            let _ = app.update(cx, |app, cx| {
                app.zoom.telling = None;
                cx.notify();
            });
        }));
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample;
    use core::prelude::v1::test;

    #[gpui_kit::test]
    fn a_pinch_fills_the_window_and_another_undoes_it(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit_material::init(cx);
        });
        let (app, cx) =
            cx.add_window_view(|window, cx| SomeApp::new(sample::services(), window, cx));
        cx.simulate_resize(size(px(1280.), px(840.)));
        app.update(cx, |app, cx| {
            app.play_video(sample::a_video(1), cx);
            app.full = true;
            cx.notify();
        });
        cx.run_until_parked();
        let pinch = |cx: &mut VisualTestContext, deltas: &[f32]| {
            let position = cx.debug_bounds("stage").expect("a video").center();
            for (index, delta) in [0.].iter().chain(deltas).enumerate() {
                cx.simulate_event(PinchEvent {
                    position,
                    delta: *delta,
                    phase: match index {
                        0 => TouchPhase::Started,
                        _ => TouchPhase::Moved,
                    },
                    ..PinchEvent::default()
                });
            }
            cx.run_until_parked();
            app.read_with(cx, |app, _| (app.fills(true), app.zoom.told()))
        };
        assert_eq!(pinch(cx, &[0.05, -0.04]), (false, None));
        let filled = Some("Zoomed to fill");
        assert_eq!(pinch(cx, &[0.06, 0.06]), (true, filled));
        // The other way in the same pinch.
        assert_eq!(pinch(cx, &[0.2, -0.3]), (true, filled));
        assert_eq!(pinch(cx, &[-0.2]), (false, Some("Original")));
        cx.executor().advance_clock(TELL);
        cx.run_until_parked();
        assert_eq!(app.read_with(cx, |app, _| app.zoom.told()), None);

        // A mouse has the wheel for it.
        let wheel = |cx: &mut VisualTestContext, lines, modifiers| {
            let position = cx.debug_bounds("stage").expect("a video").center();
            cx.simulate_event(ScrollEvent {
                position,
                delta: ScrollDelta::Lines(point(0., lines)),
                modifiers,
                ..ScrollEvent::default()
            });
            cx.run_until_parked();
            app.read_with(cx, |app, _| app.fills(true))
        };
        assert!(!wheel(cx, 3., Modifiers::default()));
        assert!(wheel(cx, 3., Modifiers::control()));
        assert!(!wheel(cx, -3., Modifiers::control()));

        // On its page a video is there as a whole.
        assert_eq!(pinch(cx, &[0.2]), (true, filled));
        app.update(cx, |app, cx| {
            app.full = false;
            cx.notify();
        });
        cx.run_until_parked();
        assert!(!app.read_with(cx, |app, _| app.fills(true)));
        app.update(cx, |app, cx| app.zoom.telling.take().map(|_| cx.notify()));
        assert_eq!(pinch(cx, &[0.2]), (false, None));
    }
}
