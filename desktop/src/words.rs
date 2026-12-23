//! Counts, lengths, and dates in words, as the mobile app puts them.

use std::time::{SystemTime, UNIX_EPOCH};

use some_core::music;

use crate::language::{is_turkish, n, phrase, t};

/// `amount` with one digit after the comma, unless that is a zero.
fn tenths(amount: f64) -> String {
    let words = format!("{}", (amount * 10.).round() / 10.);
    if is_turkish() {
        words.replace('.', ",")
    } else {
        words
    }
}

/// `count` cut down to at most two or three digits, such as "1.2K".
pub fn short(count: u64) -> String {
    const UNITS: [(u64, &str, &str); 4] = [
        (1_000_000_000_000, "T", " Tn"),
        (1_000_000_000, "B", " Mr"),
        (1_000_000, "M", " Mn"),
        (1_000, "K", " B"),
    ];
    // What rounds up to the next unit is written in it.
    let unit = UNITS
        .iter()
        .find(|(size, ..)| count * 2 >= size * 2 - size / 1000);
    let Some((size, english, turkish)) = unit else {
        return count.to_string();
    };
    let unit = if is_turkish() { turkish } else { english };
    let amount = count as f64 / *size as f64;
    if amount < 9.95 {
        format!("{}{unit}", tenths(amount))
    } else {
        format!("{}{unit}", amount.round())
    }
}

/// `count` in full, such as "1,240,000".
pub fn full(count: u64) -> String {
    let digits = count.to_string();
    let mut words = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            words.push(if is_turkish() { '.' } else { ',' });
        }
        words.push(digit);
    }
    words
}

/// `number`, which is what `count` is written as, in the text for one or for more.
fn counted(count: u64, number: String, one: &'static str, other: &'static str) -> String {
    phrase(if count == 1 { one } else { other }, number)
}

pub fn views(count: u64) -> String {
    counted(count, short(count), n("{} view"), n("{} views"))
}

pub fn watching(count: u64) -> String {
    phrase("{} watching", short(count))
}

pub fn subscribers(count: u64) -> String {
    subscribed(count, short(count))
}

/// The same with the count in full.
pub fn all_subscribers(count: u64) -> String {
    subscribed(count, full(count))
}

fn subscribed(count: u64, number: String) -> String {
    counted(count, number, n("{} subscriber"), n("{} subscribers"))
}

pub fn videos(count: u64) -> String {
    counted(count, count.to_string(), n("{} video"), n("{} videos"))
}

pub fn channels(count: usize) -> String {
    let count = count as u64;
    counted(count, count.to_string(), n("{} channel"), n("{} channels"))
}

pub fn songs(count: usize) -> String {
    let count = count as u64;
    counted(count, count.to_string(), n("{} song"), n("{} songs"))
}

/// How many songs of a list are there, while more follow.
pub fn songs_so_far(count: usize) -> String {
    phrase("{}+ songs", count.to_string())
}

pub fn past_searches(count: usize) -> String {
    let (count, one, other) = (count as u64, n("{} past search"), n("{} past searches"));
    match count {
        0 => t("No past searches").into(),
        _ => counted(count, count.to_string(), one, other),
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

/// `bytes` in the unit that fits, such as "124 MB".
pub fn size(bytes: u64) -> String {
    let kilobytes = bytes as f64 / 1000.;
    let (amount, unit) = match kilobytes {
        ..1000. => (kilobytes, "kB"),
        ..1_000_000. => (kilobytes / 1000., "MB"),
        _ => (kilobytes / 1_000_000., "GB"),
    };
    if amount < 9.95 && unit == "GB" {
        format!("{} {unit}", tenths(amount))
    } else {
        format!("{} {unit}", amount.round())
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
    let (amount, words) = match minutes {
        ..60 => (minutes, n("{} min. ago")),
        60..1_440 => (minutes / 60, n("{} hr. ago")),
        1_440..2_880 => (1, n("{} day ago")),
        2_880..10_080 => (minutes / 1_440, n("{} days ago")),
        10_080..43_200 => (minutes / 10_080, n("{} wk. ago")),
        43_200..525_600 => (minutes / 43_200, n("{} mo. ago")),
        _ => (minutes / 525_600, n("{} yr. ago")),
    };
    phrase(words, amount.to_string())
}

/// What a search calls the results of one `kind`.
pub fn kind(kind: music::Search) -> &'static str {
    use music::Search;
    match kind {
        Search::Songs => t("Songs"),
        Search::Videos => t("Videos"),
        Search::Albums => t("Albums"),
        Search::Playlists => t("Playlists"),
        Search::Artists => t("Artists"),
        Search::Podcasts => t("Podcasts"),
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
        assert_eq!(full(1_240_000), "1,240,000");
        assert_eq!(full(12), "12");
        assert_eq!((views(1), videos(2)), ("1 view".into(), "2 videos".into()));
    }

    #[test]
    fn turkish_has_words_and_signs_of_its_own() {
        speak(Language::Turkish);
        let words = [
            999,
            1_234,
            23_400,
            1_260_000,
            2_100_000_000,
            1_000_000_000_000,
        ]
        .map(short);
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
