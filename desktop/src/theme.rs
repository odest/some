//! The app's colours. The phone takes them from the wallpaper; here they come from one seed.

use gpui_kit::{App, Window};
use gpui_kit_material::{
    color::{
        Scheme,
        dynamic::{SeedScheme, Variant},
    },
    theme,
};

const SEED: u32 = 0x5B8C3E;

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

    fn scheme(self, cx: &App) -> Scheme {
        let dark = match self {
            Self::System => theme::system_dark(cx),
            Self::Light => false,
            Self::Dark => true,
        };
        SeedScheme::new(SEED)
            .variant(Variant::TonalSpot)
            .dark(dark)
            .scheme()
    }
}

pub fn init(mode: Mode, cx: &mut App) {
    let scheme = mode.scheme(cx);
    theme::init_component_theme(scheme, 1., cx);
}

/// Moves the colours toward `mode`. Called each frame, as the change is animated.
pub fn apply(mode: Mode, window: &mut Window, cx: &mut App) {
    let scheme = mode.scheme(cx);
    theme::apply_scheme(scheme, window, cx);
}
