//! Whether there is a newer version of the app. It isn't installed from here: the user is only told of
//! it, and led to its page.

use std::time::Duration;

use gpui_kit::{Context, SharedString};
use serde::{Deserialize, Serialize};
use some_core::{Result, Store, releases::Release};

use crate::{
    app::{Lead, SomeApp, Tab},
    feeds::away,
    language::texts,
    words,
};

/// The version of this app.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const GITHUB: &str = "https://github.com/opensome/some";
pub const WEBSITE: &str = "https://some.odest.dev";
pub const REPORTS: &str = "https://github.com/opensome/some/issues/new";

/// What it is kept as.
const UPDATES: &str = "updates";
/// How long an answer holds, in seconds.
const FRESH: i64 = 24 * 60 * 60;
/// How often it is seen to whether the last answer still holds.
const EVERY: Duration = Duration::from_secs(60 * 60);
/// How long the user is told of a new version.
const SAID_FOR: Duration = Duration::from_secs(10);

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Known {
    /// The version that asked. What it found says nothing to another one.
    by: String,
    /// When it did, in seconds since 1970
    asked: i64,
    found: Option<Release>,
    /// The last version the user was told of
    said: Option<String>,
    /// The last version the user closed the card of
    closed: Option<String>,
}

/// What came of looking for a new version.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Look {
    #[default]
    Done,
    Asking,
    /// The user asked, and there was no answer
    Failed,
}

pub struct Updates {
    known: Known,
    pub look: Look,
}

impl Updates {
    pub fn new(store: &Store) -> Self {
        let mut known: Known = store.read(UPDATES);
        if known.by != VERSION {
            known.found = None;
            known.asked = 0;
        }
        Self {
            known,
            look: Look::default(),
        }
    }

    /// The version that is newer than this one, if one is known.
    pub fn found(&self) -> Option<&Release> {
        self.known.found.as_ref()
    }

    /// Whether the last answer is new enough to go by.
    pub fn is_fresh(&self) -> bool {
        (0..FRESH).contains(&(words::now() - self.known.asked))
    }
}

impl SomeApp {
    /// The new version that Settings shows on top, and a dot leads to.
    pub fn news(&self) -> Option<&Release> {
        let found = self.updates.found().filter(|_| self.settings.updates)?;
        (self.updates.known.closed.as_ref() != Some(&found.version)).then_some(found)
    }

    /// Looks for a new version now and then for as long as the app is open.
    pub fn look_for_updates(&mut self, cx: &mut Context<Self>) {
        // Pictures of the design show the one they are to show.
        if cfg!(feature = "capture") {
            return;
        }
        cx.spawn(async move |this, cx| {
            while this.update(cx, Self::look_if_due).is_ok() {
                cx.background_executor().timer(EVERY).await;
            }
        })
        .detach();
    }

    /// Looks for a new version if the user wants to hear of one and it is time to.
    pub fn look_if_due(&mut self, cx: &mut Context<Self>) {
        if !self.settings.updates {
            return;
        }
        if self.updates.is_fresh() {
            self.tell_news(cx);
        } else {
            self.look(false, cx);
        }
    }

    /// Asks whether there is a new version, for the user if they `pressed` for it.
    pub fn look(&mut self, pressed: bool, cx: &mut Context<Self>) {
        if self.updates.look == Look::Asking {
            return;
        }
        self.updates.look = Look::Asking;
        cx.notify();
        let source = self.services.source.clone();
        cx.spawn(async move |this, cx| {
            let answer = away(cx, move || source.update()).await;
            let _ = this.update(cx, |app, cx| app.hear(answer, pressed, cx));
        })
        .detach();
    }

    /// Takes the answer to [`Self::look`].
    pub fn hear(&mut self, answer: Result<Option<Release>>, pressed: bool, cx: &mut Context<Self>) {
        cx.notify();
        let found = match answer {
            Ok(found) => found,
            Err(error) => {
                log::warn!("couldn't look for a new version: {error}");
                // Nobody waits for it otherwise, and it is tried again.
                self.updates.look = if pressed { Look::Failed } else { Look::Done };
                return;
            }
        };
        self.updates.look = Look::Done;
        let known = &mut self.updates.known;
        known.by = VERSION.into();
        known.asked = words::now();
        known.found = found;
        if pressed && let Some(found) = &known.found {
            // They see it where they pressed.
            known.said = Some(found.version.clone());
        }
        self.keep_updates();
        self.tell_news(cx);
    }

    /// Tells the user of a new version, once, and not over what they watch.
    fn tell_news(&mut self, cx: &mut Context<Self>) {
        let Some(news) = self.news().cloned() else {
            return;
        };
        let known = &mut self.updates.known;
        if self.player_open || known.said.as_ref() == Some(&news.version) {
            return;
        }
        known.said = Some(news.version.clone());
        self.keep_updates();
        if self.tab == Tab::Settings {
            // Its card is there.
            return;
        }
        let message: SharedString = texts::update_title(news.version).into();
        self.say_for(SAID_FOR, message, Some(Lead::Page(news.page)), cx);
        cx.notify();
    }

    /// Closes the card of the new version, until there is another one.
    pub fn close_news(&mut self) {
        self.updates.known.closed = self.updates.found().map(|found| found.version.clone());
        self.keep_updates();
    }

    /// Has the app look for new versions by itself, or not.
    pub fn set_updates(&mut self, on: bool, cx: &mut Context<Self>) {
        self.set(|settings| settings.updates = on);
        self.look_if_due(cx);
    }

    fn keep_updates(&self) {
        self.services.store.write(UPDATES, &self.updates.known);
    }
}
