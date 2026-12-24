//! The languages the app speaks. Each of its texts is a function in [`texts`], which gives it in the
//! user's language.

use std::sync::LazyLock;

use serde::{Deserialize, Deserializer, Serialize};

use crate::{icu, system};

/// The texts in the folders `i18n`, by their names there. `build/texts.rs` writes them.
// A count can make no difference in any language.
#[allow(unused_variables)]
pub mod texts {
    use super::place;
    use crate::icu::{Plural, plural};

    include!(concat!(env!("OUT_DIR"), "/texts.rs"));
}

use texts::LANGUAGES;

/// The function of a text, where it is chosen before the language is known.
pub type TextFn = fn() -> &'static str;

/// The language picked in Settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(into = "String")]
pub enum Language {
    /// The one Windows is in, if the app speaks it
    #[default]
    System,
    /// The one with this code, such as "tr"
    Known(&'static str),
}

impl Language {
    /// Those to pick from.
    pub fn all() -> impl Iterator<Item = Self> {
        [Self::System].into_iter().chain(LANGUAGES.map(Self::Known))
    }

    /// What it is called, each in itself.
    pub fn name(self) -> String {
        match self {
            Self::System => texts::settings_language_system().into(),
            Self::Known(code) => icu::own_name(code).unwrap_or_else(|| code.into()),
        }
    }

    fn code(self) -> &'static str {
        static SYSTEM: LazyLock<String> = LazyLock::new(|| closest(&system::language()).to_owned());
        match self {
            Self::System => &SYSTEM,
            Self::Known(code) => code,
        }
    }
}

impl From<String> for Language {
    fn from(kept: String) -> Self {
        let code = match kept.as_str() {
            // What version 0.2 kept.
            "English" => "en",
            "Turkish" => "tr",
            code => code,
        };
        let known = LANGUAGES.into_iter().find(|known| *known == code);
        known.map_or(Self::System, Self::Known)
    }
}

impl<'de> Deserialize<'de> for Language {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer).map(Self::from)
    }
}

impl From<Language> for String {
    fn from(language: Language) -> Self {
        match language {
            Language::System => "System",
            Language::Known(code) => code,
        }
        .into()
    }
}

/// The language to speak where Windows is in the one of `code`, such as "tr-TR": the same one if
/// there are texts in it, or else in another region's. Without any it is still the one YouTube Music
/// is asked in.
fn closest(code: &str) -> &str {
    let language = |code: &'static str| code.split('-').next();
    let alone = code.split('-').next().unwrap_or(code);
    let same = LANGUAGES.into_iter().find(|known| *known == code);
    same.or_else(|| {
        LANGUAGES
            .into_iter()
            .find(|known| language(known) == Some(alone))
    })
    .unwrap_or(alone)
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

/// The place in [`LANGUAGES`] of the one the app's texts are in. English is the first.
fn place() -> usize {
    let code = code();
    let place = LANGUAGES.iter().position(|known| *known == code);
    place.unwrap_or(0)
}

/// The code of the language the app's own texts are in.
pub fn of_texts() -> &'static str {
    LANGUAGES[place()]
}

/// Speaks `language` from now on.
pub fn speak(language: Language) {
    spoken::set(language.code());
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    const TURKISH: Language = Language::Known("tr");

    #[test]
    fn texts_are_in_the_language_that_is_spoken() {
        assert_eq!((texts::library_saved(), texts::saved()), ("Saved", "Saved"));
        assert_eq!(
            texts::load_error_message(),
            "Check your connection and try again."
        );
        speak(TURKISH);
        assert_eq!(
            (texts::library_saved(), texts::saved()),
            ("Kaydedilenler", "Kaydedildi")
        );
        // One nobody has translated the app into.
        speak(Language::Known("xx"));
        assert_eq!((of_texts(), texts::library_saved()), ("en", "Saved"));
    }

    #[test]
    fn values_are_where_the_language_has_them() {
        assert_eq!(texts::delete_title("{first} %1$s"), "Delete {first} %1$s?");
        assert_eq!(texts::percent(5), "5%");
        speak(TURKISH);
        assert_eq!(texts::delete_title("Example"), "Example silinsin mi?");
        assert_eq!(texts::percent(5), "%5");
    }

    #[test]
    fn one_is_told_from_many() {
        let songs = || [0, 1, 2].map(texts::song_count);
        assert_eq!(songs(), ["0 songs", "1 song", "2 songs"]);
        assert_eq!(texts::view_count(1_200, "1.2K"), "1.2K views");
        speak(TURKISH);
        assert_eq!(songs(), ["0 şarkı", "1 şarkı", "2 şarkı"]);
    }

    #[test]
    fn the_picked_language_is_kept_by_its_code() {
        let read = |kept: &str| serde_json::from_str::<Language>(kept).unwrap();
        assert_eq!(serde_json::to_string(&TURKISH).unwrap(), r#""tr""#);
        assert_eq!(read(r#""tr""#), TURKISH);
        assert_eq!(read(r#""Turkish""#), TURKISH);
        assert_eq!(read(r#""System""#), Language::System);
        assert_eq!(read(r#""xx""#), Language::System);
    }

    #[test]
    fn languages_are_called_what_they_call_themselves() {
        let names: Vec<_> = Language::all().map(Language::name).collect();
        assert_eq!(names[0], "System default");
        assert!(names.contains(&"English".into()) && names.contains(&"Türkçe".into()));
    }

    #[test]
    fn the_language_of_windows_is_spoken_in_any_region() {
        assert_eq!(["tr", "tr-TR", "en-GB"].map(closest), ["tr", "tr", "en"]);
        assert_eq!(closest("xx-YY"), "xx");
    }
}
