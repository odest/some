//! SponsorBlock, whose users mark the parts of YouTube videos that others may want to skip.

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::{Error, Http, Result};

const API: &str = "https://sponsor.ajay.app/api/skipSegments";
/// How much of a video's hash is sent, which its documentation suggests.
const PREFIX: usize = 4;

/// What a part to skip is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Paid for by someone else
    Sponsor,
    /// Of the channel for itself, such as its own goods
    Promotion,
    /// A reminder to subscribe or to like
    Reminder,
}

impl Kind {
    const ALL: [(&str, Self); 3] = [
        ("sponsor", Self::Sponsor),
        ("selfpromo", Self::Promotion),
        ("interaction", Self::Reminder),
    ];
}

/// A part of a video to skip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skip {
    /// In seconds, as its end
    pub start: f64,
    pub end: f64,
    pub kind: Kind,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Marked {
    #[serde(rename = "videoID")]
    id: String,
    segments: Vec<Segment>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Segment {
    segment: [f64; 2],
    category: String,
    action_type: String,
}

#[derive(Clone, Default)]
pub struct SponsorBlock(Http);

impl SponsorBlock {
    pub fn new(http: Http) -> Self {
        Self(http)
    }

    /// The parts to skip in the video `id`, in order and with room between them.
    ///
    /// Only the start of a hash of the ID is sent, so that nobody learns which video is watched. The
    /// answer has every video whose hash starts like that.
    pub fn skips(&self, id: &str) -> Result<Vec<Skip>> {
        match self.0.text(&address(id), &[]) {
            Ok(answer) => read(&answer, id),
            // None of those videos has any.
            Err(Error::Status(404)) => Ok(Vec::new()),
            Err(error) => Err(error),
        }
    }
}

fn address(id: &str) -> String {
    let hash = Sha256::digest(id.as_bytes());
    let hash: String = hash.iter().map(|byte| format!("{byte:02x}")).collect();
    let kinds = Kind::ALL.map(|(name, _)| format!("%22{name}%22")).join(",");
    format!(
        "{API}/{}?categories=%5B{kinds}%5D&actionTypes=%5B%22skip%22%5D",
        &hash[..PREFIX]
    )
}

fn read(answer: &str, id: &str) -> Result<Vec<Skip>> {
    let videos: Vec<Marked> = serde_json::from_str(answer)?;
    let mut skips: Vec<Skip> = videos
        .into_iter()
        .filter(|video| video.id == id)
        .flat_map(|video| video.segments)
        .filter(|segment| segment.action_type == "skip")
        .filter_map(|segment| {
            let mut kinds = Kind::ALL.iter();
            let (_, kind) = kinds.find(|(name, _)| *name == segment.category)?;
            let [start, end] = segment.segment;
            (end > start).then_some(Skip {
                start,
                end,
                kind: *kind,
            })
        })
        .collect();
    skips.sort_by(|one, other| one.start.total_cmp(&other.start));
    // Skipping one never ends in the next.
    skips.dedup_by(|next, last| {
        let touches = next.start <= last.end;
        if touches {
            last.end = last.end.max(next.end);
        }
        touches
    });
    Ok(skips)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0e3GPea1Tyg";

    #[test]
    fn only_the_start_of_the_hash_is_sent() {
        assert_eq!(
            address(ID),
            "https://sponsor.ajay.app/api/skipSegments/46cb?categories=%5B%22sponsor%22,%22selfpromo%22,\
             %22interaction%22%5D&actionTypes=%5B%22skip%22%5D"
        );
    }

    #[test]
    fn the_parts_of_one_video_are_read() {
        let skips = read(include_str!("../tests/data/sponsorblock.json"), ID).unwrap();
        let first = Skip {
            start: 791.187,
            end: 798.526,
            kind: Kind::Promotion,
        };
        assert_eq!(skips[0], first);
        assert!(skips.windows(2).all(|pair| pair[0].end < pair[1].start));
        assert!(
            read(include_str!("../tests/data/sponsorblock.json"), "other")
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn parts_that_touch_become_one() {
        let segment = |start: f64, end: f64, category: &str, action: &str| {
            format!(
                r#"{{"segment":[{start},{end}],"category":"{category}","actionType":"{action}"}}"#
            )
        };
        let segments = [
            segment(30., 40., "interaction", "skip"),
            segment(10., 20., "sponsor", "skip"),
            segment(12., 15., "selfpromo", "skip"),
            segment(20., 25., "selfpromo", "skip"),
            segment(50., 60., "sponsor", "mute"),
            segment(70., 80., "intro", "skip"),
            segment(90., 90., "sponsor", "skip"),
        ];
        let answer = format!(r#"[{{"videoID":"a","segments":[{}]}}]"#, segments.join(","));
        let skip = |start, end, kind| Skip { start, end, kind };
        assert_eq!(
            read(&answer, "a").unwrap(),
            [
                skip(10., 25., Kind::Sponsor),
                skip(30., 40., Kind::Reminder)
            ]
        );
    }

    #[test]
    #[ignore = "asks SponsorBlock"]
    fn it_still_answers() {
        let sponsorblock = SponsorBlock::default();
        assert!(!sponsorblock.skips(ID).unwrap().is_empty());
        assert!(sponsorblock.skips("not a video").unwrap().is_empty());
    }
}
