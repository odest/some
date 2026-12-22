//! Reads the numbers YouTube only gives in words, which it does in English when asked in English.

const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

/// How long each unit of an age is, in seconds. A month is 30 days and a year 365, both ways: an age
/// read with these and counted again comes out in the words it came in.
pub(crate) const AGES: [(&str, i64); 7] = [
    ("year", 365 * DAY),
    ("month", 30 * DAY),
    ("week", 7 * DAY),
    ("day", DAY),
    ("hour", HOUR),
    ("minute", MINUTE),
    ("second", 1),
];

/// The count at the start of `text`, such as "1.26M subscribers" or "13,253 watching". "No views" is 0.
pub(crate) fn count(text: &str) -> Option<u64> {
    let text = text.trim();
    if text.len() >= 3
        && text
            .get(..3)
            .is_some_and(|start| start.eq_ignore_ascii_case("no "))
    {
        return Some(0);
    }
    let digits: String = text
        .chars()
        .take_while(|c| c.is_ascii_digit() || matches!(c, ',' | '.'))
        .collect();
    let number: f64 = digits.replace(',', "").parse().ok()?;
    let rest = text[digits.len()..].trim_start();
    let mut letters = rest.chars();
    let scale = match (letters.next(), letters.next()) {
        // "1.2 million views" is written out in some places.
        _ if rest.starts_with("thousand") => 1e3,
        _ if rest.starts_with("million") => 1e6,
        _ if rest.starts_with("billion") => 1e9,
        (Some('K'), None | Some(' ')) => 1e3,
        (Some('M'), None | Some(' ')) => 1e6,
        (Some('B'), None | Some(' ')) => 1e9,
        _ => 1.0,
    };
    Some((number * scale).round() as u64)
}

/// The seconds in a length such as "1:02:03".
pub(crate) fn length(text: &str) -> Option<u64> {
    let parts: Vec<&str> = text.trim().split(':').collect();
    if !(2..=3).contains(&parts.len()) {
        return None;
    }
    parts.iter().try_fold(0, |total, part| {
        Some(total * 60 + part.parse::<u64>().ok()?)
    })
}

/// When something said to be this old at `now` was published, both in seconds since 1970.
/// "Streamed 2 days ago" counts too.
pub(crate) fn published(text: &str, now: i64) -> Option<i64> {
    let before = text.trim().strip_suffix(" ago")?;
    let mut words = before.rsplit(' ');
    let unit = words.next()?.trim_end_matches('s');
    let amount: i64 = words.next()?.parse().ok()?;
    let (_, seconds) = AGES.iter().find(|(name, _)| *name == unit)?;
    Some(now - amount * seconds)
}

/// Seconds since 1970.
pub(crate) fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| time.as_secs() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_are_read_short_and_long() {
        assert_eq!(count("1.26M subscribers"), Some(1_260_000));
        assert_eq!(count("13,253 watching"), Some(13_253));
        assert_eq!(count("936,517 views"), Some(936_517));
        assert_eq!(count("15 thousand views"), Some(15_000));
        assert_eq!(count("2.1B views"), Some(2_100_000_000));
        assert_eq!(count("95K"), Some(95_000));
        assert_eq!(count("1 view"), Some(1));
        assert_eq!(count("7 members"), Some(7));
        assert_eq!(count("No views"), Some(0));
        assert_eq!(count("Playlist"), None);
        assert_eq!(count(""), None);
    }

    #[test]
    fn lengths_are_read_with_and_without_hours() {
        assert_eq!(length("6:31"), Some(391));
        assert_eq!(length("1:02:03"), Some(3723));
        assert_eq!(length("LIVE"), None);
        assert_eq!(length("12"), None);
    }

    #[test]
    fn ages_are_read_as_dates() {
        let now = 1_800_000_000;
        assert_eq!(published("2 days ago", now), Some(now - 2 * DAY));
        assert_eq!(published("1 hour ago", now), Some(now - HOUR));
        assert_eq!(published("Streamed 3 weeks ago", now), Some(now - 21 * DAY));
        assert_eq!(published("11 months ago", now), Some(now - 330 * DAY));
        assert_eq!(published("Premieres tomorrow", now), None);
    }
}
