//! Counts, lengths, and dates in words, as the mobile app puts them.

use std::time::{SystemTime, UNIX_EPOCH};

use some_core::music;

use crate::{
    icu::{self, Unit, short},
    language::texts,
};

pub fn views(count: u64) -> String {
    texts::view_count(count, short(count))
}

pub fn watching(count: u64) -> String {
    texts::watching_count(count, short(count))
}

pub fn subscribers(count: u64) -> String {
    texts::subscriber_count(count, short(count))
}

/// The same with the count in full.
pub fn all_subscribers(count: u64) -> String {
    texts::subscriber_count(count, icu::full(count as f64))
}

pub fn past_searches(count: usize) -> String {
    match count {
        0 => texts::settings_search_history_none().into(),
        count => texts::settings_search_history_count(count as u64),
    }
}

/// `seconds` as a clock shows them, such as "1:02:03".
pub fn length(seconds: u64) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// `seconds` with their tenths, such as "1:02:03.4".
pub fn exact(seconds: f64) -> String {
    let tenths = (seconds * 10.).round() as u64;
    format!("{}.{}", length(tenths / 10), tenths % 10)
}

/// `bytes` in the unit that fits, such as "124 MB".
pub fn size(bytes: u64) -> String {
    let kilobytes = bytes as f64 / 1000.;
    let (amount, unit) = match kilobytes {
        // Not nothing, if there is something.
        ..1000. => (kilobytes.max(f64::from(bytes > 0)), "kB"),
        ..1_000_000. => (kilobytes / 1000., "MB"),
        _ => (kilobytes / 1_000_000., "GB"),
    };
    let amount = if amount < 9.95 && unit == "GB" {
        amount
    } else {
        amount.round()
    };
    format!("{} {unit}", icu::full(amount))
}

/// The quality that is called `name` and has `lines`, with what else it goes by: "2160p60 (4K)".
pub fn quality(name: &str, lines: u32) -> String {
    match lines {
        2160 => format!("{name} (4K)"),
        1440 => format!("{name} (2K)"),
        _ => name.to_owned(),
    }
}

/// Seconds since 1970.
pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs() as i64)
}

/// How long ago `time` was, in seconds since 1970.
pub fn ago(time: i64) -> String {
    age(now() - time)
}

fn age(seconds: i64) -> String {
    let minutes = (seconds / 60).max(1);
    let (amount, unit) = match minutes {
        ..60 => (minutes, Unit::Minute),
        60..1_440 => (minutes / 60, Unit::Hour),
        1_440..10_080 => (minutes / 1_440, Unit::Day),
        10_080..43_200 => (minutes / 10_080, Unit::Week),
        43_200..525_600 => (minutes / 43_200, Unit::Month),
        _ => (minutes / 525_600, Unit::Year),
    };
    icu::ago(amount, unit)
}

/// What a search calls the results of one `kind`.
pub fn kind(kind: music::Search) -> &'static str {
    use music::Search;
    match kind {
        Search::Songs => texts::songs(),
        Search::Videos => texts::videos(),
        Search::Albums => texts::albums(),
        Search::Playlists => texts::playlists(),
        Search::Artists => texts::artists(),
        Search::Podcasts => texts::podcasts(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::{Language, speak};

    #[test]
    fn counts_are_cut_short() {
        let words = [
            0,
            999,
            1_000,
            1_234,
            9_960,
            23_400,
            560_000,
            999_600,
            1_260_000,
            2_100_000_000,
        ]
        .map(short);
        assert_eq!(
            words,
            [
                "0", "999", "1K", "1.2K", "10K", "23K", "560K", "1M", "1.3M", "2.1B"
            ]
        );
        assert_eq!(all_subscribers(1_240_000), "1,240,000 subscribers");
        assert_eq!(all_subscribers(12), "12 subscribers");
        assert_eq!(
            (views(1), views(1_200)),
            ("1 view".into(), "1.2K views".into())
        );
    }

    #[test]
    fn turkish_has_words_and_signs_of_its_own() {
        speak(Language::Known("tr"));
        let words = [
            999,
            1_234,
            23_400,
            1_260_000,
            2_100_000_000,
            1_000_000_000_000,
        ]
        .map(short);
        // Their spaces keep the line from breaking there.
        let words = words.map(|words| words.replace('\u{a0}', " "));
        assert_eq!(words, ["999", "1,2 B", "23 B", "1,3 Mn", "2,1 Mr", "1 Tn"]);
        assert_eq!(all_subscribers(1_240_000), "1.240.000 abone");
        assert_eq!(
            (views(1), watching(5)),
            ("1 izlenme".into(), "5 kişi izliyor".into())
        );
        assert_eq!(size(1_240_000_000), "1,2 GB");
        assert_eq!(
            [60, 90_000, 200_000].map(age),
            ["1 dk. önce", "1 gün önce", "2 gün önce"]
        );
    }

    #[test]
    fn lengths_have_hours_only_when_needed() {
        assert_eq!([5, 777, 4846].map(length), ["0:05", "12:57", "1:20:46"]);
    }

    #[test]
    fn ages_are_whole_units_rounded_down() {
        const DAY: i64 = 86_400;
        let words = [0, 25 * 60, 7_200, DAY, 13 * DAY, 45 * DAY, 800 * DAY].map(age);
        assert_eq!(
            words,
            [
                "1 min. ago",
                "25 min. ago",
                "2 hr. ago",
                "1 day ago",
                "1 wk. ago",
                "1 mo. ago",
                "2 yr. ago"
            ]
        );
    }

    #[test]
    fn files_are_sized_in_the_unit_that_fits() {
        assert_eq!(
            [900, 124_000_000, 1_240_000_000, 24_000_000_000].map(size),
            ["1 kB", "124 MB", "1.2 GB", "24 GB"]
        );
    }
}
