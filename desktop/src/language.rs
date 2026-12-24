//! The languages the app speaks. The code has its texts in English, and [`t`] gives them in the
//! user's language.

mod turkish;

use std::{collections::HashMap, sync::LazyLock};

use serde::{Deserialize, Serialize};

use crate::system;

/// The language picked in Settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    /// The one Windows is in, if the app speaks it
    #[default]
    System,
    English,
    Turkish,
}

impl Language {
    pub const ALL: [(Self, &'static str); 3] = [
        (Self::System, n("System default")),
        // Each in its own language.
        (Self::English, "English"),
        (Self::Turkish, "Türkçe"),
    ];

    /// The code of this language, such as "tr".
    fn code(self) -> &'static str {
        static SYSTEM: LazyLock<String> = LazyLock::new(system::language);
        match self {
            Self::System => &SYSTEM,
            Self::English => "en",
            Self::Turkish => "tr",
        }
    }
}

#[cfg(not(test))]
mod spoken {
    use std::sync::{PoisonError, RwLock};

    static CODE: RwLock<&str> = RwLock::new("en");

    pub fn code() -> &'static str {
        *CODE.read().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn set(code: &'static str) {
        *CODE.write().unwrap_or_else(PoisonError::into_inner) = code;
    }
}

/// Tests run beside each other, so each has a language of its own.
#[cfg(test)]
mod spoken {
    use std::cell::Cell;

    thread_local! {
        static CODE: Cell<&'static str> = const { Cell::new("en") };
    }

    pub fn code() -> &'static str {
        CODE.get()
    }

    pub fn set(code: &'static str) {
        CODE.set(code);
    }
}

/// The code of the language that is spoken, such as "tr". The app's own texts are in English where
/// it is one they aren't in.
pub use spoken::code;

fn is_turkish() -> bool {
    code() == "tr"
}

/// The code of the language the app's own texts are in.
pub fn of_texts() -> &'static str {
    if is_turkish() { "tr" } else { "en" }
}

/// Speaks `language` from now on.
pub fn speak(language: Language) {
    spoken::set(language.code());
}

static TURKISH: LazyLock<HashMap<&str, &str>> =
    LazyLock::new(|| turkish::TEXTS.iter().copied().collect());

/// `text`, which is written in English, in the user's language. What follows an @ in it isn't
/// shown: it tells what the same words are for, where that makes a difference.
pub fn t(text: &'static str) -> &'static str {
    if is_turkish()
        && let Some(known) = TURKISH.get(text)
    {
        return known;
    }
    text.split('@').next().unwrap_or(text)
}

/// Marks a text that is given to [`t`] later.
pub const fn n(text: &'static str) -> &'static str {
    text
}

/// `text` in the user's language, with `value` in place of its {}.
pub fn phrase(text: &'static str, value: impl AsRef<str>) -> String {
    t(text).replace("{}", value.as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;
    use std::{collections::HashSet, fs, path::Path};

    /// The texts in the calls of [`t`], [`n`], and [`phrase`] in the files under `folder`.
    fn collect(folder: &Path, texts: &mut HashSet<String>) {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                collect(&path, texts);
                continue;
            }
            if path.ends_with("language.rs") {
                continue;
            }
            let code = fs::read_to_string(&path).unwrap();
            for call in ["t(", "n(", "phrase("] {
                for (at, _) in code.match_indices(call) {
                    let before = code[..at].chars().next_back();
                    let after = code[at + call.len()..].trim_start();
                    if before.is_some_and(|letter| letter.is_alphanumeric() || letter == '_') {
                        continue;
                    }
                    if let Some(text) = after.strip_prefix('"') {
                        // As long as no text has a quote in it.
                        texts.insert(text[..text.find('"').unwrap()].to_owned());
                    }
                }
            }
        }
    }

    #[test]
    fn everything_is_there_in_turkish() {
        let mut texts = HashSet::from(["System default".to_owned()]);
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        collect(&source, &mut texts);
        assert!(texts.len() > 200, "it reads the code");
        let known: HashSet<String> = TURKISH.keys().map(|text| (*text).into()).collect();
        assert_eq!(known.len(), turkish::TEXTS.len(), "each is there once");
        let missing: Vec<_> = texts.difference(&known).collect();
        assert!(missing.is_empty(), "not translated: {missing:#?}");
        let extra: Vec<_> = known.difference(&texts).collect();
        assert!(extra.is_empty(), "not used: {extra:#?}");
        for (english, turkish) in turkish::TEXTS {
            let places = |text: &str| text.matches("{}").count();
            assert_eq!(places(english), places(turkish), "{english}");
        }
    }

    #[test]
    fn the_same_words_can_mean_two_things() {
        assert_eq!((t("Saved"), t("Saved@done")), ("Saved", "Saved"));
        speak(Language::Turkish);
        assert_eq!(
            (t("Saved"), t("Saved@done")),
            ("Kaydedilenler", "Kaydedildi")
        );
        assert_eq!(phrase("Delete {}?", "Example"), "Example silinsin mi?");
        assert_eq!(t("not a text of the app"), "not a text of the app");
    }
}
