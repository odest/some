//! The app's colours. The phone takes them from the wallpaper; here they come from one seed.

use std::{cell::Cell, sync::LazyLock};

use gpui_kit::{App, Hsla, IntoElement, Window};
use gpui_kit_material::{
    color::{
        ColorRole, Scheme,
        dynamic::{SeedScheme, Variant},
    },
    scope::Scope,
    theme,
};
use serde::{Deserialize, Serialize};

use crate::language::{TextFn, texts};

const SEED: u32 = 0x5B8C3E;

static LIGHT_SCHEME: LazyLock<Scheme> = LazyLock::new(|| seeded(false));
static DARK_SCHEME: LazyLock<Scheme> = LazyLock::new(|| seeded(true));

fn seeded(dark: bool) -> Scheme {
    let scheme = SeedScheme::new(SEED)
        .variant(Variant::TonalSpot)
        .dark(dark)
        .scheme();
    // The library marks the picked item of a menu with the third colour, a blue that nothing else
    // here has. Everything else that is picked has the second.
    [
        (ColorRole::TERTIARY, ColorRole::SECONDARY),
        (ColorRole::ON_TERTIARY, ColorRole::ON_SECONDARY),
        (
            ColorRole::TERTIARY_CONTAINER,
            ColorRole::SECONDARY_CONTAINER,
        ),
        (
            ColorRole::ON_TERTIARY_CONTAINER,
            ColorRole::ON_SECONDARY_CONTAINER,
        ),
    ]
    .into_iter()
    .fold(scheme, |scheme, (role, other)| {
        scheme.with_role(role, scheme.get(other))
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    System,
    Light,
    Dark,
}

impl Mode {
    pub const ALL: [(Self, &'static str, TextFn); 3] = [
        (Self::System, "system", texts::settings_theme_system),
        (Self::Light, "light", texts::settings_theme_light),
        (Self::Dark, "dark", texts::settings_theme_dark),
    ];

    pub fn key(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(mode, ..)| *mode == self)
            .map_or("", |(_, key, _)| key)
    }

    fn is_dark(self, cx: &App) -> bool {
        match self {
            Self::System => theme::system_dark(cx),
            Self::Light => false,
            Self::Dark => true,
        }
    }
}

/// Working out a scheme takes a good part of a frame, so each is worked out once.
fn scheme(dark: bool) -> Scheme {
    **if dark { &DARK_SCHEME } else { &LIGHT_SCHEME }
}

/// Draws `child` in the dark colours whatever the mode, for what lies over a video.
pub fn over_video(id: &'static str, child: impl IntoElement) -> Scope {
    Scope::new(id).scheme(scheme(true)).child(child)
}

/// The same for one colour that is drawn right away.
pub fn color_over_video(role: ColorRole) -> Hsla {
    theme::rgba(scheme(true).get(role)).into()
}

thread_local! {
    /// Whether the colours are dark, or on their way there.
    static DARK: Cell<Option<bool>> = const { Cell::new(None) };
}

pub fn init(mode: Mode, cx: &mut App) {
    let dark = mode.is_dark(cx);
    DARK.set(Some(dark));
    theme::init_component_theme(scheme(dark), 1., cx);
}

/// Moves the colours toward `mode` once it changes. Called each frame.
pub fn apply(mode: Mode, window: &mut Window, cx: &mut App) {
    let dark = mode.is_dark(cx);
    if DARK.replace(Some(dark)) != Some(dark) {
        next_step(dark, window);
    }
}

/// The library's inputs take their colours from it only between frames, so each step waits for
/// the next one.
fn next_step(dark: bool, window: &mut Window) {
    window.on_next_frame(move |window, cx| {
        // Another change since has its own steps.
        if DARK.get() == Some(dark) {
            if theme::advance_component_theme(scheme(dark), 1., window, cx) {
                next_step(dark, window);
            }
            window.refresh();
        }
    });
}
