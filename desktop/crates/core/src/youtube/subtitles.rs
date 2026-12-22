use std::collections::HashSet;

use super::YouTube;
use crate::Result;
use crate::hls::Subtitles;
use crate::innertube::VISIONOS_AGENT;

impl YouTube {
    /// The text of `subtitles` for the whole video, as one WebVTT file.
    pub fn subtitles(&self, subtitles: &Subtitles) -> Result<String> {
        let get = |url: &str| self.0.http.text(url, &[("User-Agent", VISIONOS_AGENT)]);
        let list = get(&subtitles.url)?;
        let parts = list
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .map(get)
            .collect::<Result<Vec<_>>>()?;
        Ok(join(&parts))
    }
}

/// Puts the parts together. A part repeats what the one before ends with, and some repeat
/// themselves.
fn join(parts: &[String]) -> String {
    let mut whole = String::from("WEBVTT\n");
    let mut known = HashSet::new();
    for part in parts {
        for cue in part.replace("\r\n", "\n").split("\n\n") {
            let cue = cue.trim();
            if cue.contains("-->") && known.insert(cue.to_owned()) {
                whole.push('\n');
                whole.push_str(cue);
                whole.push('\n');
            }
        }
    }
    whole
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_become_one_file_without_repeating() {
        let first = "WEBVTT\nKind: captions\nLanguage: en\n\n00:01.000 --> 00:02.000\nOne\nline\n\n\
                     00:01.000 --> 00:02.000\nOne\nline\n\n09:59.000 --> 10:01.000\nTwo\n";
        let second = "WEBVTT\r\n\r\n09:59.000 --> 10:01.000\r\nTwo\r\n\r\n10:02.000 --> 10:03.000\r\nThree\r\n";
        assert_eq!(
            join(&[first.into(), second.into()]),
            "WEBVTT\n\n00:01.000 --> 00:02.000\nOne\nline\n\n09:59.000 --> 10:01.000\nTwo\n\n\
             10:02.000 --> 10:03.000\nThree\n"
        );
    }
}
