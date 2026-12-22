//! Counts, lengths, and dates in words, as the mobile app puts them.

use std::time::{SystemTime, UNIX_EPOCH};

use some_core::music;

/// `count` cut down to at most two or three digits, such as "1.2K".
pub fn short(count: u64) -> String {
    const UNITS: [(u64, &str); 4] = [
        (1_000_000_000_000, "T"),
        (1_000_000_000, "B"),
        (1_000_000, "M"),
        (1_000, "K"),
    ];
    // What rounds up to the next unit is written in it.
    let unit = UNITS
        .iter()
        .find(|(size, _)| count * 2 >= size * 2 - size / 1000);
    let Some((size, letter)) = unit else {
        return count.to_string();
    };
    let amount = count as f64 / *size as f64;
    if amount < 9.95 {
        let tenths = (amount * 10.).round() / 10.;
        return format!("{tenths}{letter}");
    }
    format!("{}{letter}", amount.round())
}

/// `count` in full, such as "1,240,000".
pub fn full(count: u64) -> String {
    let digits = count.to_string();
    let mut words = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            words.push(',');
        }
        words.push(digit);
    }
    words
}

fn counted(count: u64, number: String, one: &str, other: &str) -> String {
    format!("{number} {}", if count == 1 { one } else { other })
}

pub fn views(count: u64) -> String {
    counted(count, short(count), "view", "views")
}

pub fn watching(count: u64) -> String {
    format!("{} watching", short(count))
}

pub fn subscribers(count: u64) -> String {
    counted(count, short(count), "subscriber", "subscribers")
}

pub fn videos(count: u64) -> String {
    counted(count, count.to_string(), "video", "videos")
}

pub fn channels(count: usize) -> String {
    counted(count as u64, count.to_string(), "channel", "channels")
}

pub fn songs(count: usize) -> String {
    counted(count as u64, count.to_string(), "song", "songs")
}

/// How many songs of a list are there, while more follow.
pub fn songs_so_far(count: usize) -> String {
    format!("{count}+ songs")
}

pub fn past_searches(count: usize) -> String {
    match count {
        0 => "No past searches".into(),
        _ => counted(
            count as u64,
            count.to_string(),
            "past search",
            "past searches",
        ),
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
        format!("{amount:.1} {unit}")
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
    let (amount, one, other) = match minutes {
        ..60 => (minutes, "min.", "min."),
        60..1_440 => (minutes / 60, "hr.", "hr."),
        1_440..10_080 => (minutes / 1_440, "day", "days"),
        10_080..43_200 => (minutes / 10_080, "wk.", "wk."),
        43_200..525_600 => (minutes / 43_200, "mo.", "mo."),
        _ => (minutes / 525_600, "yr.", "yr."),
    };
    format!("{amount} {} ago", if amount == 1 { one } else { other })
}

/// What a search calls the results of one `kind`.
pub fn kind(kind: music::Search) -> &'static str {
    use music::Search;
    match kind {
        Search::Songs => "Songs",
        Search::Videos => "Videos",
        Search::Albums => "Albums",
        Search::Playlists => "Playlists",
        Search::Artists => "Artists",
        Search::Podcasts => "Podcasts",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
