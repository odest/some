//! The app's colours. The phone takes them from the wallpaper; here they come from one seed.

use std::{cell::Cell, sync::LazyLock};

use gpui_kit::{App, Window};
use gpui_kit_material::{
    color::{
        Scheme,
        dynamic::{SeedScheme, Variant},
    },
    theme,
};

const SEED: u32 = 0x5B8C3E;

static LIGHT_SCHEME: LazyLock<Scheme> = LazyLock::new(|| seeded(false));
static DARK_SCHEME: LazyLock<Scheme> = LazyLock::new(|| seeded(true));

fn seeded(dark: bool) -> Scheme {
    SeedScheme::new(SEED)
        .variant(Variant::TonalSpot)
        .dark(dark)
        .scheme()
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    System,
    Light,
    Dark,
}

impl Mode {
    pub const ALL: [(Self, &'static str, &'static str); 3] = [
        (Self::System, "system", "System"),
        (Self::Light, "light", "Light"),
        (Self::Dark, "dark", "Dark"),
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
