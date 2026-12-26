//! What the user chose in Settings.

use gpui_kit::{Context, Window};
use serde::{Deserialize, Serialize};
use some_core::Store;

use crate::{
    app::SomeApp,
    feeds::Feeds,
    language::{self, Language, texts},
    theme::Mode,
};

/// How many lines the picture of a video can be asked to have at most
pub const QUALITIES: [u32; 8] = [2160, 1440, 1080, 720, 480, 360, 240, 144];

/// What it is kept as.
const SETTINGS: &str = "settings";

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: Mode,
    pub language: Language,
    /// How many lines the picture of a video starts with at most, or `None` for what suits the
    /// connection
    pub quality: Option<u32>,
    /// Whether the quality of a video is asked for before it is downloaded
    pub asks_quality: bool,
    /// How many lines the picture of a downloaded video has at most, unless that is asked for
    pub download_quality: u32,
    /// Whether videos skip what SponsorBlock marks
    pub skips: bool,
    /// Whether the app looks for its new versions by itself, and says so
    pub updates: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Mode::System,
            language: Language::System,
            quality: None,
            asks_quality: false,
            // YouTube has no more in H.264, which plays everywhere.
            download_quality: 1080,
            skips: true,
            updates: true,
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

    /// Goes over to `language`.
    pub fn speak(&mut self, language: Language, window: &mut Window, cx: &mut Context<Self>) {
        self.set(|settings| settings.language = language);
        language::speak(language);
        for search in [&self.search, &self.channel_search] {
            search.update(cx, |search, cx| {
                search.set_placeholder(texts::search_hint(), window, cx)
            });
        }
        // YouTube Music has answered in the other one.
        self.feeds = Feeds::default();
        self.device.name_groups();
    }
}
