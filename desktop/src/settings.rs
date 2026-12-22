//! What the user chose in Settings.

use serde::{Deserialize, Serialize};
use some_core::Store;

use crate::{app::SomeApp, theme::Mode};

/// What it is kept as.
const SETTINGS: &str = "settings";

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: Mode,
    /// How many lines the picture of a video starts with at most, or `None` for what suits the
    /// connection
    pub quality: Option<u32>,
    /// Whether videos skip what SponsorBlock marks
    pub skips: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Mode::System,
            quality: None,
            skips: true,
        }
    }
}

impl Settings {
    pub fn new(store: &Store) -> Self {
        store.read(SETTINGS)
    }
}

impl SomeApp {
    /// Changes the settings, and keeps them.
    pub fn set(&mut self, change: impl FnOnce(&mut Settings)) {
        change(&mut self.settings);
        self.services.store.write(SETTINGS, &self.settings);
    }
}
