//! Which song plays in the room. The app records, and what it hears is made into a signature here,
//! which is all that Shazam is sent.

mod algorithm;
mod hanning;
mod signature_format;

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use algorithm::SignatureGenerator;
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{Error, Http, Result};

/// How many samples a second of sound has. They are of one channel, in 16 bits each.
pub const SAMPLE_RATE: u32 = 16_000;

const SECOND: usize = SAMPLE_RATE as usize;
/// When Shazam is asked, in samples heard until then. A few seconds are often enough, and after the
/// last there is no more listening.
const CHECKPOINTS: [usize; 5] = [3 * SECOND, 6 * SECOND, 9 * SECOND, 12 * SECOND, 15 * SECOND];
const ENOUGH: usize = CHECKPOINTS[CHECKPOINTS.len() - 1];
/// The most that goes into one signature, as in Shazam's own apps
const LONGEST: usize = 12 * SECOND;

/// The endpoint and the parameters of Shazam's own website. It needs no account, but nothing says
/// that it stays as it is.
const TAG: &str = "https://amp.shazam.com/discovery/v5/en/US/web/-/tag";
const PARAMETERS: &str = "sync=true&webv3=true&sampling=true&connected=&shazamapiversion=v3\
                          &sharehub=true&video=v3";
const HEADERS: [(&str, &str); 2] = [
    (
        "User-Agent",
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) \
         Chrome/158.0.0.0 Safari/537.36",
    ),
    ("Content-Language", "en_US"),
];

/// A song as Shazam knows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recognized {
    pub title: String,
    /// All of its artists, as they are shown
    pub artist: String,
    pub cover: Option<String>,
}

/// What is heard of a song. One thread adds to it while another waits for Shazam to know the song.
#[derive(Default)]
pub struct Listening {
    heard: Mutex<Heard>,
    more: Condvar,
}

#[derive(Default)]
struct Heard {
    samples: Vec<i16>,
    /// Whether nobody needs more of it
    over: bool,
    stopped: bool,
}

impl Listening {
    pub fn new() -> Self {
        Self::default()
    }

    fn heard(&self) -> MutexGuard<'_, Heard> {
        self.heard.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Adds what was recorded since the last time, and says whether to go on recording.
    pub fn hear(&self, samples: &[i16]) -> bool {
        let mut heard = self.heard();
        if heard.over {
            return false;
        }
        let room = ENOUGH - heard.samples.len();
        heard
            .samples
            .extend_from_slice(&samples[..samples.len().min(room)]);
        heard.over = heard.samples.len() == ENOUGH;
        self.more.notify_all();
        !heard.over
    }

    /// Ends it without a song, such as when the microphone fails.
    pub fn stop(&self) {
        let mut heard = self.heard();
        (heard.over, heard.stopped) = (true, true);
        self.more.notify_all();
    }

    /// Waits for the first checkpoint after `last`, and gives what was heard up to there. If later
    /// ones were passed too, it is the latest: more of the song is easier to recognize.
    fn after(&self, last: usize) -> Result<Option<(usize, Vec<i16>)>> {
        let mut heard = self.heard();
        loop {
            if heard.stopped {
                return Err(Error::Stopped);
            }
            if last == ENOUGH {
                return Ok(None);
            }
            let passed = |checkpoint: &usize| (last + 1..=heard.samples.len()).contains(checkpoint);
            if let Some(checkpoint) = CHECKPOINTS.into_iter().rev().find(passed) {
                let start = checkpoint.saturating_sub(LONGEST);
                return Ok(Some((
                    checkpoint,
                    heard.samples[start..checkpoint].to_vec(),
                )));
            }
            heard = self
                .more
                .wait(heard)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Asks `identify` about what is heard, again with more of it each time, until it knows the
    /// song or there is nothing more to hear.
    fn recognize(
        &self,
        identify: impl Fn(&[i16]) -> Result<Option<Recognized>>,
    ) -> Result<Option<Recognized>> {
        let mut last = 0;
        let song = loop {
            let (checkpoint, samples) = match self.after(last) {
                Ok(Some(next)) => next,
                Ok(None) => break Ok(None),
                Err(error) => break Err(error),
            };
            last = checkpoint;
            match identify(&samples) {
                Ok(None) => {}
                answer => break answer,
            }
        };
        let mut heard = self.heard();
        heard.over = true;
        if heard.stopped {
            Err(Error::Stopped)
        } else {
            song
        }
    }
}

#[derive(Clone, Default)]
pub struct Shazam(Http);

impl Shazam {
    pub fn new(http: Http) -> Self {
        Self(http)
    }

    /// The song in what is being heard, or `None` if Shazam doesn't know it. It is asked while there
    /// is still more to hear, and the answer ends the listening.
    pub fn recognize(&self, listening: &Listening) -> Result<Option<Recognized>> {
        listening.recognize(|samples| self.identify(samples))
    }

    fn identify(&self, samples: &[i16]) -> Result<Option<Recognized>> {
        let [one, other] = [(); 2].map(|()| Uuid::new_v4());
        let url = format!("{TAG}/{one:X}/{other}?{PARAMETERS}");
        read(self.0.post(&url, &HEADERS, &question(samples)?)?)
    }
}

/// What Shazam is asked with. It wants to know where and in which time zone the song is heard, which
/// is none of its business: it answers the same without.
fn question(samples: &[i16]) -> Result<Value> {
    let signature = SignatureGenerator::make_signature_from_buffer(samples)
        .encode_to_uri()
        .map_err(|error| Error::unreadable(error.to_string()))?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let now = now.map_or(0, |now| now.as_secs());
    Ok(json!({
        "geolocation": {},
        "signature": {
            "samplems": samples.len() * 1000 / SECOND,
            "timestamp": now,
            "uri": signature,
        },
        "timestamp": now,
        "timezone": "Europe/London",
    }))
}

#[derive(Deserialize)]
struct Answer {
    track: Option<Track>,
}

#[derive(Deserialize)]
struct Track {
    title: Option<String>,
    subtitle: Option<String>,
    images: Option<Images>,
}

#[derive(Deserialize)]
struct Images {
    coverart: Option<String>,
    coverarthq: Option<String>,
}

/// The song in Shazam's answer, which has no track if it doesn't know it.
fn read(answer: Value) -> Result<Option<Recognized>> {
    let named = |text: Option<String>| {
        let text = text?.trim().to_owned();
        (!text.is_empty()).then_some(text)
    };
    let Some(track) = serde_json::from_value::<Answer>(answer)?.track else {
        return Ok(None);
    };
    let (Some(title), Some(artist)) = (named(track.title), named(track.subtitle)) else {
        return Ok(None);
    };
    let cover = track
        .images
        .and_then(|images| named(images.coverarthq).or_else(|| named(images.coverart)));
    Ok(Some(Recognized {
        title,
        artist,
        cover,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;
    use std::cell::RefCell;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;

    /// Ten seconds of three voices plucking a new note every quarter second, over a little noise.
    fn tune() -> Vec<i16> {
        const NOTE: usize = 4_000;
        /// What a voice of 1 Hz goes on by in a sample, where a whole wave is 2^32
        const STEP: u32 = 268_435;
        const NOTES: [u32; 20] = [
            262, 294, 330, 349, 392, 440, 494, 523, 587, 659, 698, 784, 880, 988, 1047, 1175, 1319,
            1568, 1760, 2093,
        ];
        let mut seed: u64 = 1;
        let mut random = || {
            seed = (seed * 1_103_515_245 + 12_345) & 0x7fff_ffff;
            seed as usize
        };
        let (mut phases, mut steps) = ([0u32; 3], [0u32; 3]);
        (0..10 * SECOND)
            .map(|index| {
                if index % NOTE == 0 {
                    steps = steps.map(|_| NOTES[random() % NOTES.len()] * STEP);
                }
                let left = (NOTE - index % NOTE) as i32;
                let mut value = random() as i32 % 512 - 256;
                for (phase, step) in phases.iter_mut().zip(steps) {
                    *phase = phase.wrapping_add(step);
                    let position = (*phase >> 16) as i32;
                    let wave = position.min(65_535 - position) - 16_384;
                    value += (wave * left).div_euclid(NOTE as i32 * 8);
                }
                value as i16
            })
            .collect()
    }

    /// The peaks of each band in the signature at `uri`: when each is, how loud, and how high.
    fn peaks(uri: &str) -> [Vec<[u32; 3]>; 4] {
        let (_, data) = uri.split_once(',').unwrap();
        let bytes = base64::prelude::BASE64_STANDARD.decode(data).unwrap();
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let half = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]).into();
        assert_eq!(word(8) as usize, bytes.len() - 48);
        assert_eq!(word(4), crc32fast::hash(&bytes[8..]));
        let mut bands = <[Vec<_>; 4]>::default();
        let mut at = 56;
        while at < bytes.len() {
            let band = &mut bands[(word(at) - 0x6003_0040) as usize];
            let end = at + 8 + word(at + 4) as usize;
            at += 8;
            let mut pass = 0;
            while at < end {
                if bytes[at] == 0xff {
                    pass = word(at + 1);
                } else {
                    pass += u32::from(bytes[at]);
                    band.push([pass, half(at + 1), half(at + 3)]);
                }
                at += 5;
            }
            at = end.next_multiple_of(4);
        }
        bands
    }

    /// `signature.txt` is what SongRec makes of the tune, by way of the Python package
    /// shazamio-core. Its numbers are rounded elsewhere, so a few weak peaks are others.
    #[test]
    fn a_signature_is_the_one_songrec_makes() {
        let signature = SignatureGenerator::make_signature_from_buffer(&tune());
        let ours = peaks(&signature.encode_to_uri().unwrap());
        let theirs = peaks(include_str!("../tests/data/signature.txt").trim());
        for (ours, theirs) in ours.iter().zip(&theirs) {
            let is_same = |one: &[u32; 3], other: &[u32; 3]| {
                one[0] == other[0]
                    && one[1].abs_diff(other[1]) <= 16
                    && one[2].abs_diff(other[2]) <= 4
            };
            let found = |peak: &&[u32; 3]| ours.iter().any(|ours| is_same(ours, peak));
            let same = theirs.iter().filter(found).count();
            let most = ours.len().max(theirs.len());
            assert!(most > 20 && same * 10 >= most * 9, "{same} of {most}");
        }
    }

    #[test]
    fn silence_has_no_peaks() {
        let signature = SignatureGenerator::make_signature_from_buffer(&[0; 3 * SECOND]);
        let peaks = peaks(&signature.encode_to_uri().unwrap());
        assert!(peaks.iter().all(Vec::is_empty));
    }

    fn song() -> Recognized {
        Recognized {
            title: "Example Song".into(),
            artist: "Example Artist".into(),
            cover: Some("https://example.com/large.jpg".into()),
        }
    }

    #[test]
    fn the_song_is_read() {
        let track = |track: Value| read(json!({ "matches": [{}], "track": track })).unwrap();
        let images = json!({
            "coverart": "https://example.com/small.jpg",
            "coverarthq": "https://example.com/large.jpg",
        });
        let answer = json!({
            "title": "Example Song", "subtitle": " Example Artist", "images": images, "key": "1",
        });
        assert_eq!(track(answer), Some(song()));
        let answer = json!({
            "title": "Example Song", "subtitle": "Example Artist", "images": { "coverart": "small" },
        });
        assert_eq!(track(answer).unwrap().cover.unwrap(), "small");
        let answer = json!({ "title": "Example Song", "subtitle": "Example Artist" });
        assert_eq!(track(answer).unwrap().cover, None);
        let answer = json!({ "title": " ", "subtitle": "Example Artist" });
        assert_eq!(track(answer), None);
        assert_eq!(read(json!({ "matches": [], "tagid": "1" })).unwrap(), None);
    }

    /// Lets `listening` hear `seconds` of silence, and says whether it wants more.
    fn silence(listening: &Listening, seconds: usize) -> bool {
        (0..seconds * 10).all(|_| listening.hear(&[0; SECOND / 10]))
    }

    #[test]
    fn shazam_is_asked_at_every_checkpoint_until_the_last() {
        let listening = Listening::new();
        let asked = RefCell::new(Vec::new());
        assert!(silence(&listening, 4));
        let song = listening.recognize(|samples| {
            asked.borrow_mut().push(samples.len() / SECOND);
            // What is heard while it is asked: past one checkpoint, two, and then the last.
            silence(&listening, [3, 5, 9][asked.borrow().len().min(3) - 1]);
            Ok(None)
        });
        assert_eq!(song, Ok(None));
        assert_eq!(asked.into_inner(), [3, 6, 12, 12]);
    }

    #[test]
    fn a_song_that_is_known_ends_the_listening() {
        let listening = Listening::new();
        let asked = AtomicUsize::new(0);
        let found = thread::scope(|scope| {
            scope.spawn(|| {
                while silence(&listening, 1) {
                    thread::yield_now();
                }
            });
            listening.recognize(|_| {
                let first = asked.fetch_add(1, Ordering::Relaxed) == 0;
                Ok((!first).then(song))
            })
        });
        assert_eq!(found, Ok(Some(song())));
        assert!(!silence(&listening, 1));
    }

    #[test]
    fn a_failure_ends_it_too() {
        let listening = Listening::new();
        silence(&listening, 3);
        let failed = listening.recognize(|_| Err(Error::Status(500)));
        assert_eq!(failed, Err(Error::Status(500)));
        assert!(!silence(&listening, 1));
    }

    #[test]
    fn it_can_be_stopped() {
        let listening = Listening::new();
        let stopped = thread::scope(|scope| {
            let waiting = scope.spawn(|| listening.recognize(|_| Ok(None)));
            listening.stop();
            waiting.join().unwrap()
        });
        assert_eq!(stopped, Err(Error::Stopped));

        // Even while Shazam is asked, whatever it says then
        let listening = Listening::new();
        silence(&listening, 3);
        let stopped = listening.recognize(|_| {
            listening.stop();
            Ok(Some(song()))
        });
        assert_eq!(stopped, Err(Error::Stopped));
    }

    #[test]
    #[ignore = "asks Shazam"]
    fn it_still_answers() {
        // Whatever it takes the tune for
        let answer = Shazam::default().identify(&tune());
        assert!(answer.is_ok(), "{answer:?}");
    }
}
