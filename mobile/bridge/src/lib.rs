//! What the Android app sees of some-core. It only translates: what YouTube's answers mean is read
//! in the core, and what the app calls things is up to its Kotlin side.
//!
//! Calls block until the answer is there, so Kotlin makes them on `Dispatchers.IO`.

mod download;
mod library;
mod media;
mod music;
mod nearby;
mod recognition;
mod releases;
mod sync;
mod youtube;

use std::fmt;

use some_core::Http;
use some_core::music::Music;
use some_core::recognition::Shazam;
use some_core::youtube::YouTube;

uniffi::setup_scaffolding!();

/// Reaches YouTube and YouTube Music for one language and region, Shazam, and the app's releases.
#[derive(uniffi::Object)]
pub struct Core {
    youtube: YouTube,
    music: Music,
    shazam: Shazam,
    http: Http,
}

#[uniffi::export]
impl Core {
    /// `region` is two letters, such as "TR". `language` is what YouTube Music names its shelves
    /// and counts in, such as "tr".
    #[uniffi::constructor]
    pub fn new(region: &str, language: &str) -> Self {
        let http = Http::default();
        Self {
            youtube: YouTube::new(http.clone(), region),
            music: Music::new(http.clone(), region).speaking(language),
            shazam: Shazam::new(http.clone()),
            http,
        }
    }
}

/// Why something couldn't be fetched. `reason` is for logs.
#[derive(Debug, uniffi::Error)]
pub enum CoreException {
    /// There is no connection, or it was lost.
    Network { reason: String },
    /// YouTube doesn't let this be played or opened.
    Unavailable { reason: String },
    /// YouTube takes the app for a bot, which passes.
    Refused { reason: String },
    /// The answer can't be used.
    Unreadable { reason: String },
    /// It was told to stop.
    Stopped,
}

impl fmt::Display for CoreException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Network { reason }
            | Self::Unavailable { reason }
            | Self::Refused { reason }
            | Self::Unreadable { reason } => f.write_str(reason),
            Self::Stopped => f.write_str("stopped"),
        }
    }
}

impl From<some_core::Error> for CoreException {
    fn from(error: some_core::Error) -> Self {
        let reason = error.to_string();
        match error {
            some_core::Error::Network(_) => Self::Network { reason },
            some_core::Error::Unavailable(_) => Self::Unavailable { reason },
            some_core::Error::Refused(_) => Self::Refused { reason },
            some_core::Error::Status(_) | some_core::Error::Unreadable(_) => {
                Self::Unreadable { reason }
            }
            some_core::Error::Stopped => Self::Stopped,
        }
    }
}

type Result<T> = std::result::Result<T, CoreException>;
