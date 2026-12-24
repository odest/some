//! What the sound tracks and the subtitles of a video are called in its options.

use crate::{icu, language::texts};

/// What a track says about itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct About {
    /// The code of its language, such as "de", "deu", or "ger"
    pub language: Option<String>,
    pub title: Option<String>,
    /// How many channels of sound it has
    pub channels: Option<u32>,
    /// Whether it is the video's own sound among dubs
    pub original: bool,
}

/// The same language can have two codes of three letters. These are the ones of libraries, which
/// Matroska files have, and nothing else knows.
const LIBRARIES: [(&str, &str); 20] = [
    ("alb", "sq"),
    ("arm", "hy"),
    ("baq", "eu"),
    ("bur", "my"),
    ("chi", "zh"),
    ("cze", "cs"),
    ("dut", "nl"),
    ("fre", "fr"),
    ("geo", "ka"),
    ("ger", "de"),
    ("gre", "el"),
    ("ice", "is"),
    ("mac", "mk"),
    ("mao", "mi"),
    ("may", "ms"),
    ("per", "fa"),
    ("rum", "ro"),
    ("slo", "sk"),
    ("tib", "bo"),
    ("wel", "cy"),
];

/// The language of `code` in the language of the app, by itself and with its region.
fn language(code: &str) -> Option<[String; 2]> {
    if matches!(code, "" | "und" | "mis" | "mul" | "zxx") {
        return None;
    }
    let known = LIBRARIES.iter().find(|(library, _)| *library == code);
    let code = known.map_or(code, |(_, code)| code);
    Some([
        icu::language_name(code, false)?,
        icu::language_name(code, true)?,
    ])
}

fn channels(count: u32) -> Option<&'static str> {
    match count {
        1 => Some(texts::player_audio_mono()),
        2 => Some(texts::player_audio_stereo()),
        6 => Some(texts::player_audio_surround_5_1()),
        8 => Some(texts::player_audio_surround_7_1()),
        _ => None,
    }
}

/// Short names for `tracks`: their languages in the language of the app. Only where two would read
/// the same is more added: first the region, then a track's own title and its channels.
pub fn names(tracks: &[About]) -> Vec<String> {
    // From short to long.
    let levels: Vec<[String; 3]> = tracks
        .iter()
        .enumerate()
        .map(|(index, track)| {
            let title = track.title.clone().filter(|title| !title.is_empty());
            let language = track.language.as_deref().and_then(language);
            let extra = title.clone().filter(|_| language.is_some());
            let [short, long] = language.unwrap_or_else(|| {
                let number = || texts::player_track_number((index + 1).to_string());
                let name = title.unwrap_or_else(number);
                [name.clone(), name]
            });
            let original = track
                .original
                .then(|| texts::player_audio_original().to_owned());
            let extra = extra.filter(|_| !track.original);
            let sound = track.channels.and_then(channels).map(str::to_owned);
            let join = |parts: [Option<String>; 4]| {
                let parts: Vec<String> = parts.into_iter().flatten().collect();
                parts.join(" · ")
            };
            [
                join([Some(short), original.clone(), None, None]),
                join([Some(long.clone()), original.clone(), None, None]),
                join([Some(long), original, extra, sound]),
            ]
        })
        .collect();
    levels
        .iter()
        .map(|own| {
            let is_only = |level: &usize| {
                let same = levels.iter().filter(|other| other[*level] == own[*level]);
                same.count() == 1
            };
            own[(0..2).find(is_only).unwrap_or(2)].clone()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(language: &str, title: &str, channels: u32) -> About {
        About {
            language: Some(language.into()),
            title: Some(title.into()).filter(|title: &String| !title.is_empty()),
            channels: Some(channels),
            original: false,
        }
    }

    #[test]
    fn languages_are_named_in_the_language_of_the_app() {
        let tracks = [track("eng", "", 6), track("ger", "", 2), track("tr", "", 2)];
        assert_eq!(names(&tracks), ["English", "German", "Turkish"]);
    }

    #[test]
    fn more_is_only_said_where_it_tells_apart() {
        let tracks = [
            track("en-US", "", 2),
            track("en-GB", "", 2),
            track("eng", "", 6),
            track("eng", "Commentary", 2),
            track("und", "", 2),
            track("", "Music only", 2),
            track("ja", "", 2),
        ];
        assert_eq!(
            names(&tracks),
            [
                "English (United States)",
                "English (United Kingdom)",
                "English · 5.1 surround",
                "English · Commentary · Stereo",
                "Track 5",
                "Music only",
                "Japanese"
            ]
        );
    }

    #[test]
    fn the_original_sound_says_so() {
        let original = About {
            original: true,
            ..track("en-US", "English (US)", 2)
        };
        let tracks = [original, track("de-DE", "Deutsch", 2)];
        assert_eq!(names(&tracks), ["English · Original", "German"]);
    }
}
