//! MKV and WebM files, as in RFC 9559. A part of one is one again, with everything it holds: every
//! sound, subtitles with their fonts, and chapters.

use std::io::{Read, Seek, SeekFrom, Write};

use super::{About, Ahead, Error, Fields, Keep, Make, Result, Sound, Work, copy, ogg};
use crate::mp4::{Chunk, FRAME, Format, Frame, Mp4};

/// The names of the elements, as numbers
mod id {
    pub const EBML: u32 = 0x1a45_dfa3;
    pub const DOC_TYPE: u32 = 0x4282;
    pub const SEGMENT: u32 = 0x1853_8067;
    pub const SEEK_HEAD: u32 = 0x114d_9b74;
    pub const SEEK: u32 = 0x4dbb;
    pub const SEEK_ID: u32 = 0x53ab;
    pub const SEEK_POSITION: u32 = 0x53ac;
    pub const INFO: u32 = 0x1549_a966;
    pub const SCALE: u32 = 0x2a_d7b1;
    pub const DURATION: u32 = 0x4489;
    pub const TITLE: u32 = 0x7ba9;
    pub const DATE: u32 = 0x4461;
    pub const MUXING_APP: u32 = 0x4d80;
    pub const WRITING_APP: u32 = 0x5741;
    pub const TRACKS: u32 = 0x1654_ae6b;
    pub const TRACK: u32 = 0xae;
    pub const TRACK_NUMBER: u32 = 0xd7;
    pub const TRACK_KIND: u32 = 0x83;
    pub const TRACK_NAME: u32 = 0x536e;
    pub const LANGUAGE: u32 = 0x22_b59c;
    pub const LANGUAGE_TAG: u32 = 0x22_b59d;
    pub const CODEC: u32 = 0x86;
    pub const CODEC_PRIVATE: u32 = 0x63a2;
    pub const ENCODINGS: u32 = 0x6d80;
    pub const ENCODING: u32 = 0x6240;
    pub const ENCRYPTION: u32 = 0x5035;
    pub const AUDIO: u32 = 0xe1;
    pub const RATE: u32 = 0xb5;
    pub const CHANNELS: u32 = 0x9f;
    pub const CLUSTER: u32 = 0x1f43_b675;
    pub const TIME: u32 = 0xe7;
    pub const SIMPLE_BLOCK: u32 = 0xa3;
    pub const GROUP: u32 = 0xa0;
    pub const BLOCK: u32 = 0xa1;
    pub const BLOCK_DURATION: u32 = 0x9b;
    pub const REFERENCE: u32 = 0xfb;
    pub const CUES: u32 = 0x1c53_bb6b;
    pub const CUE: u32 = 0xbb;
    pub const CUE_TIME: u32 = 0xb3;
    pub const CUE_PLACES: u32 = 0xb7;
    pub const CUE_TRACK: u32 = 0xf7;
    pub const CUE_CLUSTER: u32 = 0xf1;
    pub const CHAPTERS: u32 = 0x1043_a770;
    pub const EDITION: u32 = 0x45b9;
    pub const CHAPTER: u32 = 0xb6;
    pub const CHAPTER_START: u32 = 0x91;
    pub const CHAPTER_END: u32 = 0x92;
    pub const TAGS: u32 = 0x1254_c367;
    pub const TAG: u32 = 0x7373;
    pub const TARGETS: u32 = 0x63c0;
    pub const TAG_TRACK: u32 = 0x63c5;
    pub const ATTACHMENTS: u32 = 0x1941_a469;
    pub const CHECKSUM: u32 = 0xbf;
}

/// The size of an element that ends where the next one of its kind starts
const UNKNOWN: u64 = u64::MAX;
/// How much of an element is read at most, but for attachments. Those are only copied.
const LONGEST: u64 = 128 << 20;
/// How many seconds before a part it is looked for subtitles that are still shown in it
const LEAD: f64 = 10.;
/// How many bytes and seconds a cluster of a new file has at most
const CLUSTER: usize = 4 << 20;
const CLUSTER_SECONDS: f64 = 5.;
/// Later than anything in a file, in any units
const LATEST: i64 = 1 << 60;
/// More pictures than those that others are made from can be waiting for one before them.
const WAITING: usize = 32;

pub(super) fn is(start: &[u8]) -> bool {
    start.starts_with(&id::EBML.to_be_bytes())
}

/// The first number in `bytes`, and how many bytes it takes. The bits before the first 1 say that. Names
/// keep that 1.
fn number(bytes: &[u8], name: bool) -> Option<(u64, usize)> {
    let first = *bytes.first()?;
    let count = first.leading_zeros() as usize + 1;
    let bytes = bytes.get(..count).filter(|_| count <= 8)?;
    let all = bytes
        .iter()
        .fold(0, |all, byte| all << 8 | u64::from(*byte));
    if name {
        return Some((all, count));
    }
    let bits = 1u64 << (7 * count);
    let value = all & (bits - 1);
    Some((if value == bits - 1 { UNKNOWN } else { value }, count))
}

/// The name and the size of the element that `bytes` start with, and how many bytes they take.
fn head(bytes: &[u8]) -> Option<(u32, u64, usize)> {
    let (name, first) = number(bytes, true).filter(|(_, count)| *count <= 4)?;
    let (size, second) = number(&bytes[first..], false)?;
    Some((name as u32, size, first + second))
}

/// The elements in `bytes`: what each is called, and what is in it.
fn elements(mut bytes: &[u8]) -> impl Iterator<Item = (u32, &[u8])> {
    std::iter::from_fn(move || {
        let (name, size, start) = head(bytes)?;
        let (this, rest) = bytes[start..].split_at_checked(size.try_into().ok()?)?;
        bytes = rest;
        Some((name, this))
    })
}

fn find(bytes: &[u8], name: u32) -> Option<&[u8]> {
    elements(bytes).find(|it| it.0 == name).map(|it| it.1)
}

fn unsigned(bytes: &[u8]) -> Option<u64> {
    Fields(bytes)
        .number(bytes.len())
        .ok()
        .filter(|_| bytes.len() <= 8)
}

/// A time, unless it is one that no file gets to
fn moment(bytes: &[u8]) -> Option<i64> {
    let time = unsigned(bytes).and_then(|time| i64::try_from(time).ok());
    time.filter(|time| *time < LATEST)
}

fn float(bytes: &[u8]) -> Option<f64> {
    match bytes.len() {
        4 => Some(f32::from_be_bytes(*bytes.first_chunk()?).into()),
        8 => Some(f64::from_be_bytes(*bytes.first_chunk()?)),
        _ => None,
    }
}

fn text(bytes: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim_end_matches('\0').trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// An element with `parts` in it.
fn element(name: u32, parts: &[&[u8]]) -> Vec<u8> {
    let size: usize = parts.iter().map(|part| part.len()).sum();
    let mut bytes = named(name, size as u64);
    parts.iter().for_each(|part| bytes.extend(*part));
    bytes
}

/// The start of an element that has `size` bytes in it
fn named(name: u32, size: u64) -> Vec<u8> {
    let name = name.to_be_bytes();
    let mut bytes = name[name.iter().take_while(|byte| **byte == 0).count()..].to_vec();
    // The value with all bits set means that the size isn't known.
    let count = (1..8)
        .find(|count| size < (1u64 << (7 * count)) - 1)
        .unwrap_or(8);
    let size = size | 1 << (7 * count);
    bytes.extend(&size.to_be_bytes()[8 - count..]);
    bytes
}

fn unsigned_element(name: u32, value: u64) -> Vec<u8> {
    element(name, &[&value.to_be_bytes()])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Pictures,
    Sound,
    Text,
    Other,
}

struct Track {
    number: u64,
    kind: Kind,
    /// The element that describes it
    entry: Vec<u8>,
    sound: Sound,
    codec: String,
    private: Vec<u8>,
    rate: f64,
    /// Whether its frames are stored as something else, such as without what they all start with
    encoded: bool,
}

impl Track {
    fn read(entry: &[u8]) -> Result<Self> {
        let unsigned = |name| find(entry, name).and_then(unsigned);
        let encodings = find(entry, id::ENCODINGS);
        let mut encodings = elements(encodings.unwrap_or_default());
        let protected =
            |(name, it): (u32, &[u8])| name == id::ENCODING && find(it, id::ENCRYPTION).is_some();
        let encoded = find(entry, id::ENCODINGS).is_some();
        if encodings.any(protected) {
            return Err(Error::Unsupported("a protected file"));
        }
        let audio = find(entry, id::AUDIO).unwrap_or_default();
        let language = find(entry, id::LANGUAGE_TAG).or(find(entry, id::LANGUAGE));
        // Those that don't say are in English, says the format.
        let language = language.map_or(Some("eng".to_owned()), text);
        Ok(Self {
            number: unsigned(id::TRACK_NUMBER).ok_or(Error::Broken("a track without a number"))?,
            kind: match unsigned(id::TRACK_KIND) {
                Some(1) => Kind::Pictures,
                Some(2) => Kind::Sound,
                Some(17) => Kind::Text,
                _ => Kind::Other,
            },
            entry: element(id::TRACK, &[entry]),
            sound: Sound {
                language: language.filter(|language| language != "und"),
                name: find(entry, id::TRACK_NAME).and_then(text),
                channels: find(audio, id::CHANNELS)
                    .and_then(self::unsigned)
                    .map_or(1, |it| it as u16),
            },
            codec: find(entry, id::CODEC).and_then(text).unwrap_or_default(),
            private: find(entry, id::CODEC_PRIVATE).unwrap_or_default().to_vec(),
            rate: find(audio, id::RATE).and_then(float).unwrap_or(8000.),
            encoded,
        })
    }
}

/// A picture that needs none before it, or a cluster: when it is, and where the cluster starts.
#[derive(Clone, Copy, Debug)]
struct Mark {
    time: i64,
    at: u64,
}

pub(super) struct Film {
    /// The element at its start, which says which kind of these files it is
    head: Vec<u8>,
    web: bool,
    info: Vec<u8>,
    /// How many nanoseconds its times are in
    scale: u64,
    /// How long it is, in units of its own
    length: i64,
    tracks: Vec<Track>,
    chapters: Vec<u8>,
    tags: Vec<u8>,
    /// Where the files are that it has with it, such as fonts, and how many bytes they take
    attachments: Option<(u64, u64)>,
    clusters: Vec<Mark>,
    /// The pictures it can start with
    keys: Vec<Mark>,
    /// Where the last cluster ends
    end: u64,
}

/// A frame of a track, or some of them, in the form it is stored in.
struct Block {
    track: u64,
    time: i64,
    /// How long it is shown, which only subtitles say
    length: Option<i64>,
    /// Whether that isn't what the element says
    shorter: bool,
    key: bool,
    /// The element as it is in the file, and where in it its time is
    bytes: Vec<u8>,
    at: usize,
}

impl Block {
    /// Reads the element `name` with `content` of a cluster at `cluster`.
    fn read(name: u32, content: &[u8], cluster: i64) -> Option<Self> {
        let (block, length, whole) = match name {
            id::SIMPLE_BLOCK => (content, None, None),
            _ => {
                let length = find(content, id::BLOCK_DURATION).and_then(unsigned);
                let whole = find(content, id::REFERENCE).is_none();
                (find(content, id::BLOCK)?, length, Some(whole))
            }
        };
        let (track, size) = number(block, false)?;
        let [high, low, flags] = *block.get(size..)?.first_chunk()?;
        let bytes = element(name, &[content]);
        // It is a part of `content`, which is what `bytes` end with.
        let before = block.as_ptr() as usize - content.as_ptr() as usize;
        let at = bytes.len() - content.len() + before + size;
        Some(Self {
            track,
            time: cluster.checked_add(i16::from_be_bytes([high, low]).into())?,
            length: length.map(|length| length.min(u32::MAX.into()) as i64),
            shorter: false,
            key: whole.unwrap_or(flags & 0x80 != 0),
            bytes,
            at,
        })
    }

    /// The frames in it, which are of a track that has them stored as they are
    fn frames(&self) -> Option<Vec<&[u8]>> {
        let flags = *self.bytes.get(self.at + 2)?;
        let end = self.end()?;
        let mut rest = self.bytes.get(self.at + 3..end)?;
        if flags & 6 == 0 {
            return Some(vec![rest]);
        }
        let more = usize::from(*rest.first()?);
        rest = &rest[1..];
        let mut sizes = Vec::with_capacity(more);
        match flags & 6 {
            4 => sizes.resize(more, rest.len() / (more + 1)),
            2 => {
                for _ in 0..more {
                    let long = rest.iter().take_while(|byte| **byte == 255).count();
                    sizes.push(long * 255 + usize::from(*rest.get(long)?));
                    rest = &rest[long + 1..];
                }
            }
            _ => {
                for index in 0..more {
                    let (value, count) = number(rest, false)?;
                    // The first is a size, and the others how much more or less they have.
                    let value = match index {
                        0 => value as i64,
                        _ => {
                            let middle = (1i64 << (7 * count - 1)) - 1;
                            *sizes.last()? as i64 + value as i64 - middle
                        }
                    };
                    sizes.push(usize::try_from(value).ok()?);
                    rest = &rest[count..];
                }
            }
        }
        let mut frames = Vec::with_capacity(more + 1);
        for size in sizes {
            let (frame, after) = rest.split_at_checked(size)?;
            frames.push(frame);
            rest = after;
        }
        frames.push(rest);
        Some(frames)
    }

    /// Where the frames in `bytes` end. In a group other elements can follow them.
    fn end(&self) -> Option<usize> {
        let (name, _, start) = head(&self.bytes)?;
        if name == id::SIMPLE_BLOCK {
            return Some(self.bytes.len());
        }
        let content = &self.bytes[start..];
        let block = find(content, id::BLOCK)?;
        Some(start + (block.as_ptr() as usize - content.as_ptr() as usize) + block.len())
    }

    /// Its element in a cluster that starts `time` before it
    fn element(mut self, time: i16) -> Vec<u8> {
        self.bytes[self.at..self.at + 2].copy_from_slice(&time.to_be_bytes());
        let Some(length) = self.length.filter(|_| self.shorter) else {
            return self.bytes;
        };
        let content = head(&self.bytes).map_or(&[][..], |(_, _, start)| &self.bytes[start..]);
        let parts = elements(content).map(|(name, it)| match name {
            id::BLOCK_DURATION => unsigned_element(name, length as u64),
            _ => element(name, &[it]),
        });
        element(id::GROUP, &[&parts.collect::<Vec<_>>().concat()])
    }
}

/// Goes through the elements of a file, into its segment and its clusters.
struct Walk<R> {
    file: Ahead<R>,
    /// Where the cluster it is in starts, and its time
    cluster: Mark,
}

impl<R: Read + Seek> Walk<R> {
    fn new(mut file: R, at: u64) -> Result<Self> {
        file.seek(SeekFrom::Start(at))?;
        Ok(Self {
            file: Ahead::new(file, at),
            cluster: Mark { time: 0, at },
        })
    }

    /// The next block, unless there is none left. A recording that broke off ends in the middle of
    /// one.
    fn block(&mut self) -> Result<Option<Block>> {
        loop {
            let at = self.file.at;
            let Some((name, size, start)) = head(self.file.see(12)?) else {
                return Ok(None);
            };
            self.file.skip(start);
            match name {
                id::SEGMENT => {}
                id::CLUSTER => self.cluster.at = at,
                id::TIME | id::SIMPLE_BLOCK | id::GROUP => {
                    if size > LONGEST {
                        return Err(Error::Broken("a part of it is too long"));
                    }
                    let size = size as usize;
                    let content = self.file.see(size)?;
                    if content.len() < size {
                        return Ok(None);
                    }
                    let block = if name == id::TIME {
                        self.cluster.time = moment(content).ok_or(BROKEN)?;
                        None
                    } else {
                        Block::read(name, content, self.cluster.time)
                    };
                    self.file.skip(size);
                    if block.is_some() {
                        return Ok(block);
                    }
                }
                _ if size == UNKNOWN => return Err(Error::Unsupported("an endless element")),
                _ => self.file.pass(size)?,
            }
        }
    }
}

const BROKEN: Error = Error::Broken("a part of it can't be read");

impl Film {
    pub fn read(file: &mut (impl Read + Seek)) -> Result<Self> {
        let whole = file.seek(SeekFrom::End(0))?;
        // Reads `size` bytes at a place in the file, or as many as there are.
        let mut read = |at: u64, size: u64| -> Result<Vec<u8>> {
            let mut bytes = Vec::new();
            file.seek(SeekFrom::Start(at))?;
            file.by_ref().take(size).read_to_end(&mut bytes)?;
            Ok(bytes)
        };
        let (_, size, start) = head(&read(0, 12)?).ok_or(BROKEN)?;
        let first = read(0, size.saturating_add(start as u64).min(LONGEST))?;
        let kind = find(first.get(start..).unwrap_or_default(), id::DOC_TYPE);
        let mut film = Self {
            web: kind.and_then(text).as_deref() == Some("webm"),
            head: first.clone(),
            info: Vec::new(),
            scale: 1_000_000,
            length: 0,
            tracks: Vec::new(),
            chapters: Vec::new(),
            tags: Vec::new(),
            attachments: None,
            clusters: Vec::new(),
            keys: Vec::new(),
            end: 0,
        };

        let mut at = first.len() as u64;
        let (name, _, start) = head(&read(at, 12)?).ok_or(BROKEN)?;
        if name != id::SEGMENT {
            return Err(BROKEN);
        }
        at += start as u64;
        let segment = at;
        let (mut cues, mut endless) = (Vec::new(), false);
        while let Some((name, size, start)) = head(&read(at, 12)?) {
            let content = at + start as u64;
            if size == UNKNOWN {
                endless = true;
                break;
            }
            let needed = match name {
                id::INFO => Some(&mut film.info),
                id::CHAPTERS => Some(&mut film.chapters),
                id::TAGS => Some(&mut film.tags),
                id::CUES => Some(&mut cues),
                _ => None,
            };
            if let Some(needed) = needed {
                *needed = read(content, size.min(LONGEST))?;
            }
            match name {
                id::TRACKS => {
                    let tracks = read(content, size.min(LONGEST))?;
                    let tracks = elements(&tracks).filter(|it| it.0 == id::TRACK);
                    film.tracks = tracks.map(|it| Track::read(it.1)).collect::<Result<_>>()?;
                }
                id::ATTACHMENTS => film.attachments = Some((content, size)),
                id::CLUSTER => {
                    // Its time is the first in it, or right after its checksum.
                    let start = read(content, 32)?;
                    match find(&start, id::TIME).and_then(moment) {
                        Some(time) => film.clusters.push(Mark { time, at }),
                        None => endless = true,
                    }
                    film.end = content.saturating_add(size).min(whole);
                }
                _ => {}
            }
            at = content.saturating_add(size);
        }

        if let Some(scale) = find(&film.info, id::SCALE).and_then(unsigned) {
            film.scale = scale.clamp(1, 1_000_000_000);
        }
        let length = find(&film.info, id::DURATION).and_then(float);
        film.length = length.map_or(0, |length| (length.round() as i64).min(LATEST));
        if film.tracks.is_empty() {
            return Err(Error::Nothing);
        }
        film.keys = film.cued(&cues, segment);
        let pictures = film.pictures().is_some();
        if endless || (pictures && film.keys.is_empty()) {
            let from = film.clusters.first().map_or(at, |first| first.at);
            film.go_through(file, from, whole)?;
        } else if film.length <= 0
            && let Some(last) = film.clusters.last()
        {
            let mut blocks = Walk::new(&mut *file, last.at)?;
            while let Some(block) = blocks.block()? {
                film.length = film.length.max(block.time);
            }
        }
        Ok(film)
    }

    /// The pictures that the element `cues` says it can start with. The places in it are counted from
    /// `segment` on.
    fn cued(&self, cues: &[u8], segment: u64) -> Vec<Mark> {
        let Some(pictures) = self.pictures() else {
            return Vec::new();
        };
        let cues = elements(cues).filter(|it| it.0 == id::CUE);
        let keys = cues.filter_map(|(_, cue)| {
            let time = moment(find(cue, id::CUE_TIME)?)?;
            let mut places = elements(cue).filter(|it| it.0 == id::CUE_PLACES);
            let of = |place: &[u8]| find(place, id::CUE_TRACK).and_then(unsigned);
            let place = places.find(|it| of(it.1) == Some(pictures.number))?.1;
            let at = segment.checked_add(find(place, id::CUE_CLUSTER).and_then(unsigned)?)?;
            Some(Mark { time, at })
        });
        let mut keys: Vec<Mark> = keys.collect();
        let known = |key: &Mark| {
            self.clusters
                .binary_search_by_key(&key.at, |it| it.at)
                .is_ok()
        };
        if !keys.iter().all(known) {
            return Vec::new();
        }
        keys.sort_by_key(|key| key.time);
        keys
    }

    /// Finds the clusters, the pictures it can start with, and its length from `from` on, for files
    /// that don't say.
    fn go_through(&mut self, file: &mut (impl Read + Seek), from: u64, whole: u64) -> Result<()> {
        let pictures = self.pictures().map(|track| track.number);
        self.clusters.clear();
        self.keys.clear();
        let mut last = 0;
        let mut blocks = Walk::new(file, from)?;
        while let Some(block) = blocks.block()? {
            let cluster = blocks.cluster;
            if self.clusters.last().is_none_or(|it| it.at != cluster.at) {
                self.clusters.push(cluster);
            }
            if Some(block.track) == pictures && block.key {
                let time = block.time;
                self.keys.push(Mark { time, ..cluster });
            }
            last = last.max(block.time);
        }
        if self.length <= 0 {
            self.length = last;
        }
        self.end = whole;
        Ok(())
    }

    fn pictures(&self) -> Option<&Track> {
        self.tracks.iter().find(|it| it.kind == Kind::Pictures)
    }

    fn sounds(&self) -> impl Iterator<Item = &Track> {
        self.tracks.iter().filter(|it| it.kind == Kind::Sound)
    }

    fn seconds(&self, time: i64) -> f64 {
        time as f64 * self.scale as f64 / 1e9
    }

    fn time(&self, seconds: f64) -> i64 {
        (seconds * 1e9 / self.scale as f64).round() as i64
    }

    pub fn about(&self) -> About {
        About {
            seconds: self.seconds(self.length),
            pictures: self.pictures().is_some(),
            sounds: self.sounds().map(|track| track.sound.clone()).collect(),
        }
    }

    /// The picture a part that should start at `time` starts with
    fn key(&self, time: i64) -> Option<Mark> {
        let after = self.keys.partition_point(|key| key.time <= time);
        let key = self.keys.get(after.saturating_sub(1));
        key.or(self.keys.first()).copied()
    }

    pub fn start(&self, keep: Keep, from: f64) -> f64 {
        match (keep, self.key(self.time(from))) {
            (Keep::All | Keep::Silent, Some(key)) => self.seconds(key.time.max(0)),
            _ => from,
        }
    }

    pub fn starts(&self) -> Vec<f64> {
        let keys = self.keys.iter().filter(|_| self.pictures().is_some());
        keys.map(|key| self.seconds(key.time.max(0))).collect()
    }

    pub fn ending(&self, keep: Keep) -> &'static str {
        match keep {
            Keep::Sound(number) => match self.sounds().nth(number).map(Form::of) {
                Some(Form::Aac) => "m4a",
                Some(Form::Opus) => "opus",
                _ => "mka",
            },
            _ if self.web => "webm",
            _ if self.pictures().is_none() => "mka",
            _ => "mkv",
        }
    }

    pub fn make(
        &self,
        file: &mut (impl Read + Seek),
        make: &Make,
        out: &mut (impl Write + Seek),
        work: &Work,
    ) -> Result<()> {
        let kept = |track: &&Track| match make.keep {
            Keep::All => true,
            Keep::Silent => track.kind != Kind::Sound,
            Keep::Sound(_) => false,
        };
        let mut kept: Vec<&Track> = self.tracks.iter().filter(kept).collect();
        let mut form = Form::Same;
        if let Keep::Sound(number) = make.keep {
            let sound = self.sounds().nth(number).ok_or(Error::Nothing)?;
            form = Form::of(sound);
            kept.push(sound);
        }
        let span = make.part.as_ref().map(|part| {
            let key = self.key(self.time(part.start));
            let key = key.filter(|_| !matches!(make.keep, Keep::Sound(_)));
            let start = key.map_or(self.time(part.start), |key| key.time);
            Span {
                start: start.max(0),
                end: self.time(part.end.min(self.seconds(self.length) + 1.)),
                key,
            }
        });
        if span.as_ref().is_some_and(|span| span.end <= span.start) {
            return Err(Error::Nothing);
        }
        let part = Taken {
            film: self,
            kept,
            span,
        };
        match form {
            Form::Same => part.same(file, out, matches!(make.keep, Keep::Sound(_)), work),
            Form::Aac => part.aac(file, out, work),
            Form::Opus => part.opus(file, out, work),
        }
    }
}

/// What a sound alone is written as: a kind of file that music players and phones know, or else what
/// it was in, which can hold every kind of sound.
enum Form {
    Same,
    Aac,
    Opus,
}

impl Form {
    fn of(sound: &Track) -> Self {
        match &sound.codec[..] {
            _ if sound.encoded => Self::Same,
            // What an M4A file has room for
            "A_AAC"
                if (2..64).contains(&sound.private.len())
                    && (1. ..65_536.).contains(&sound.rate) =>
            {
                Self::Aac
            }
            "A_OPUS" if sound.private.starts_with(b"OpusHead") => Self::Opus,
            _ => Self::Same,
        }
    }
}

/// Which part of a film to keep, in units of its own
struct Span {
    start: i64,
    end: i64,
    /// The picture it starts with
    key: Option<Mark>,
}

/// What of a film goes into a new file.
struct Taken<'a> {
    film: &'a Film,
    kept: Vec<&'a Track>,
    /// All of it if there is none
    span: Option<Span>,
}

impl Taken<'_> {
    fn start(&self) -> i64 {
        self.span.as_ref().map_or(0, |span| span.start)
    }

    fn end(&self) -> i64 {
        let end = self.span.as_ref().map_or(i64::MAX, |span| span.end);
        end.min(self.film.length)
    }

    /// Gives the blocks that belong to it to `take`, in the order of the file. Sound also comes from
    /// `lead` units before its start.
    fn each(
        &self,
        file: &mut (impl Read + Seek),
        lead: i64,
        work: &Work,
        mut take: impl FnMut(&Track, Block) -> Result<()>,
    ) -> Result<()> {
        let clusters = &self.film.clusters;
        let Some(first) = clusters.first() else {
            return Err(Error::Nothing);
        };
        // The cluster of a time, or the one before it, since what is shown together can be apart
        let around = |time: i64| {
            let after = clusters.partition_point(|cluster| cluster.time <= time);
            clusters.get(after.saturating_sub(2)).unwrap_or(first).at
        };
        let (from, until) = match &self.span {
            Some(span) => {
                let from = around(span.start - lead - self.film.time(LEAD));
                let after = clusters.iter().find(|cluster| cluster.time > span.end);
                let key = span.key.map_or(u64::MAX, |key| key.at);
                (from.min(key), after.map_or(self.film.end, |it| it.at))
            }
            None => (first.at, self.film.end),
        };
        let pictures = self.film.pictures().map(|track| track.number);
        let late = self.film.time(2.);
        let (mut begun, mut ended) = (false, false);
        let mut waiting: Vec<Block> = Vec::new();
        let mut walk = Walk::new(file, from)?;
        while let Some(mut block) = walk.block()? {
            let at = walk.file.at;
            work.did(
                at.min(until).saturating_sub(from),
                until.saturating_sub(from),
            )?;
            let Some(track) = self.kept.iter().find(|it| it.number == block.track) else {
                continue;
            };
            let Some(span) = &self.span else {
                take(track, block)?;
                continue;
            };
            let after = block.time >= span.end;
            if after && block.time - span.end > late && (ended || !begun) {
                break;
            }
            match track.kind {
                Kind::Pictures if Some(track.number) == pictures => {
                    begun |= block.key && span.key.is_some_and(|key| block.time >= key.time);
                    // Pictures that are shown before the first one need some that aren't there.
                    if !begun || ended || block.time < span.start {
                        continue;
                    }
                    if after {
                        // One that is shown sooner can still come, and be made from this one.
                        ended = block.key || waiting.len() >= WAITING;
                        waiting.push(block);
                        continue;
                    }
                    for block in waiting.drain(..) {
                        take(track, block)?;
                    }
                    take(track, block)?;
                }
                Kind::Text => {
                    let end = block.time + block.length.unwrap_or(1);
                    if after || end <= span.start {
                        continue;
                    }
                    let start = block.time.max(span.start);
                    if let Some(length) = &mut block.length {
                        let shown = end.min(span.end) - start;
                        block.shorter = *length != shown;
                        *length = shown;
                    }
                    block.time = start;
                    take(track, block)?;
                }
                Kind::Sound | Kind::Pictures => {
                    if !after && block.time >= span.start - lead {
                        take(track, block)?;
                    }
                }
                Kind::Other => {}
            }
        }
        Ok(())
    }
}

impl Taken<'_> {
    /// Writes it as the same kind of file, which is one of sound if it is `only_sound`.
    fn same(
        &self,
        file: &mut (impl Read + Seek),
        out: &mut (impl Write + Seek),
        only_sound: bool,
        work: &Work,
    ) -> Result<()> {
        let film = self.film;
        let about = [
            element(id::INFO, &[&self.info()]),
            element(id::TRACKS, &[&self.tracks()]),
            self.chapters(only_sound),
            self.tags(only_sound),
        ];
        let mut writer = Writer::new(out, &film.head, &about)?;
        if let Some((at, size)) = film.attachments.filter(|_| !only_sound) {
            writer.write(&named(id::ATTACHMENTS, size))?;
            file.seek(SeekFrom::Start(at))?;
            copy(file, writer.out, size, &mut Vec::new())?;
            writer.at += size;
        }

        let pictures = self.kept.iter().find(|it| it.kind == Kind::Pictures);
        let pictures = pictures.map(|track| track.number);
        let long = film.time(CLUSTER_SECONDS);
        let start = self.start();
        self.each(file, 0, work, |track, block| {
            let time = block.time - start;
            let key = block.key && Some(track.number) == pictures;
            writer.block(time, key, long, block)?;
            if key || (pictures.is_none() && writer.is_new()) {
                writer.cue(time, track.number);
            }
            Ok(())
        })?;
        writer.finish()
    }

    /// What the element `Info` says of the new file
    fn info(&self) -> Vec<u8> {
        let kept = [
            id::SCALE,
            id::TITLE,
            id::DATE,
            id::MUXING_APP,
            id::WRITING_APP,
        ];
        let kept = elements(&self.film.info).filter(|it| kept.contains(&it.0));
        let mut info: Vec<u8> = kept.flat_map(|(name, it)| element(name, &[it])).collect();
        let length = (self.end() - self.start()).max(0) as f64;
        info.extend(element(id::DURATION, &[&length.to_be_bytes()]));
        info
    }

    fn tracks(&self) -> Vec<u8> {
        let entries = self.kept.iter().map(|track| &track.entry[..]);
        entries.collect::<Vec<_>>().concat()
    }

    fn chapters(&self, only_sound: bool) -> Vec<u8> {
        let chapters = &self.film.chapters;
        if chapters.is_empty() || only_sound {
            return Vec::new();
        }
        let Some(span) = &self.span else {
            return element(id::CHAPTERS, &[chapters]);
        };
        // Their times are in nanoseconds.
        let nanos = |time: i64| (time as u64).saturating_mul(self.film.scale);
        let (start, end) = (nanos(span.start), nanos(span.end));
        let editions = elements(chapters).filter(|it| it.0 == id::EDITION);
        let editions = editions.map(|(name, it)| element(name, &[&chapters_in(it, start, end)]));
        element(id::CHAPTERS, &[&editions.collect::<Vec<_>>().concat()])
    }

    /// What is said of the whole film. What is said of its tracks, such as how many pictures they have,
    /// isn't true anymore.
    fn tags(&self, only_sound: bool) -> Vec<u8> {
        let whole = self.span.is_none() && !only_sound;
        let of_all = |tag: &&(u32, &[u8])| {
            let targets = find(tag.1, id::TARGETS).unwrap_or_default();
            tag.0 == id::TAG && (find(targets, id::TAG_TRACK).is_none())
        };
        let kept: Vec<(u32, &[u8])> = elements(&self.film.tags).collect();
        let kept = kept
            .iter()
            .filter(|it| of_all(it) || (whole && it.0 == id::TAG));
        let kept: Vec<u8> = kept.flat_map(|(name, it)| element(*name, &[it])).collect();
        match kept.is_empty() {
            true => kept,
            false => element(id::TAGS, &[&kept]),
        }
    }

    /// Gives the frames of its one sound to `take`, each with its time. Frames of `each` samples that
    /// `rate` of are a second are stored several together, with the time of the first.
    fn frames(
        &self,
        file: &mut (impl Read + Seek),
        lead: f64,
        work: &Work,
        length: impl Fn(&[u8]) -> f64,
        mut take: impl FnMut(&[u8], f64) -> Result<()>,
    ) -> Result<()> {
        // Several frames together are up to a second.
        let before = self.film.time(lead + 1.);
        let (start, end) = (
            self.film.seconds(self.start()),
            self.film.seconds(self.end()),
        );
        let whole = self.span.is_none();
        self.each(file, before, work, |_, block| {
            let mut time = self.film.seconds(block.time);
            for frame in block.frames().ok_or(BROKEN)? {
                let ends = time + length(frame);
                if whole || (ends > start - lead && time < end) {
                    take(frame, time)?;
                }
                time = ends;
            }
            Ok(())
        })
    }

    /// Writes its sound, which is AAC, as an M4A file.
    fn aac(
        &self,
        file: &mut (impl Read + Seek),
        out: &mut (impl Write + Seek),
        work: &Work,
    ) -> Result<()> {
        let sound = self.kept[0];
        let rate = sound.rate as u32;
        let format = Format::Aac {
            config: sound.private.clone(),
            rate,
            channels: sound.sound.channels,
        };
        let each = f64::from(FRAME) / f64::from(rate);
        let mut song = Mp4::new(&mut *out, true)?;
        let (mut chunk, mut next) = (Chunk::default(), None);
        self.frames(
            file,
            0.,
            work,
            |_| each,
            |frame, time| {
                // The times in the film are rounded, so they only count where there is a gap.
                let time = (time.max(0.) * f64::from(rate)).round() as u64;
                let far = |next: &u64| next.abs_diff(time) < u64::from(FRAME) * 4;
                let time = next.filter(far).unwrap_or(time.max(next.unwrap_or(0)));
                next = Some(time + u64::from(FRAME));
                chunk.bytes.extend(frame);
                chunk.frames.push(Frame {
                    size: frame.len() as u32,
                    time,
                    delay: 0,
                    key: true,
                });
                if chunk.frames.len() as f64 * each >= 0.5 {
                    song.write(&format, &std::mem::take(&mut chunk))?;
                }
                Ok(())
            },
        )?;
        if next.is_none() {
            return Err(Error::Nothing);
        }
        song.write(&format, &chunk)?;
        song.finish()?;
        Ok(())
    }

    /// Writes its sound, which is Opus, as a file of its own.
    fn opus(&self, file: &mut (impl Read + Seek), out: &mut impl Write, work: &Work) -> Result<()> {
        let rate = ogg::RATE as f64;
        let start = self.film.seconds(self.start());
        let private = &self.kept[0].private;
        let always = private.get(10..12).and_then(|it| it.first_chunk());
        let always = u64::from(always.map_or(0, |it| u16::from_le_bytes(*it)));
        let lead = if self.span.is_some() {
            ogg::LEAD as f64 / rate
        } else {
            0.
        };
        let length = |frame: &[u8]| ogg::length(frame) as f64 / rate;
        let (mut out, mut writer) = (Some(out), None);
        let (mut samples, mut skipped) = (0, 0);
        self.frames(file, lead, work, length, |frame, time| {
            if let Some(out) = out.take() {
                // What is heard is as much behind as the sound always is.
                skipped = always + ((start - time).max(0.) * rate).round() as u64;
                writer = Some(ogg::Writer::new(out, private, skipped, &ogg::no_tags())?);
            }
            let writer = writer.as_mut().ok_or(Error::Nothing)?;
            samples += ogg::length(frame);
            writer.packet(frame, ogg::length(frame))
        })?;
        let plays = match self.span {
            Some(_) => (self.film.seconds(self.end()) - start).max(0.) * rate,
            None => f64::INFINITY,
        };
        let samples = samples.min((plays as u64).saturating_add(skipped));
        writer.ok_or(Error::Nothing)?.finish(samples)
    }
}

/// The chapters in `parts` and in each other between `start` and `end`, by the times of the new file.
fn chapters_in(parts: &[u8], start: u64, end: u64) -> Vec<u8> {
    let parts: Vec<(u32, &[u8])> = elements(parts).collect();
    let time = |it: &[u8], name| find(it, name).and_then(unsigned);
    let mut kept = Vec::new();
    for (at, (name, it)) in parts.iter().enumerate() {
        if *name != id::CHAPTER {
            if *name != id::CHECKSUM {
                kept.extend(element(*name, &[it]));
            }
            continue;
        }
        let from = time(it, id::CHAPTER_START).unwrap_or(0);
        // One that doesn't say when it ends goes on until the next one.
        let next = parts[at + 1..].iter().find(|it| it.0 == id::CHAPTER);
        let next = next.and_then(|it| time(it.1, id::CHAPTER_START));
        let until = time(it, id::CHAPTER_END).or(next).unwrap_or(u64::MAX);
        if until <= start || from >= end {
            continue;
        }
        let inside = chapters_in(it, start, end);
        let moved = elements(&inside).map(|(name, it)| match (name, unsigned(it)) {
            (id::CHAPTER_START | id::CHAPTER_END, Some(time)) => {
                unsigned_element(name, time.clamp(start, end) - start)
            }
            _ => element(name, &[it]),
        });
        let moved: Vec<Vec<u8>> = moved.collect();
        kept.extend(element(id::CHAPTER, &[&moved.concat()]));
    }
    kept
}

/// How many elements a new file says the places of: what it is, its tracks, and its cues
const PLACES: usize = 3;

/// Writes a Matroska file.
struct Writer<'a, W> {
    out: &'a mut W,
    /// Where it is, and where its segment and what is in that start
    at: u64,
    segment: u64,
    content: u64,
    /// The elements it says the places of, with those
    places: Vec<(u32, u64)>,
    /// The blocks of the cluster that isn't written yet, its time, and how many it has
    cluster: Vec<u8>,
    time: i64,
    count: usize,
    cues: Vec<u8>,
}

impl<'a, W: Write + Seek> Writer<'a, W> {
    fn new(out: &'a mut W, head: &[u8], about: &[Vec<u8>]) -> Result<Self> {
        let mut writer = Self {
            out,
            at: 0,
            segment: head.len() as u64,
            content: 0,
            places: Vec::new(),
            cluster: Vec::new(),
            time: 0,
            count: 0,
            cues: Vec::new(),
        };
        writer.write(head)?;
        // Its size and the places are known at the end.
        writer.write(&Self::segment(0))?;
        writer.content = writer.at;
        writer.write(&Self::seek_head(&[(id::INFO, 0); PLACES]))?;
        for element in about {
            if let Some((name @ (id::INFO | id::TRACKS), ..)) = self::head(element) {
                writer.places.push((name, writer.at - writer.content));
            }
            writer.write(element)?;
        }
        Ok(writer)
    }

    fn segment(size: u64) -> Vec<u8> {
        let size = size | 1 << 56;
        [
            id::SEGMENT.to_be_bytes().to_vec(),
            size.to_be_bytes().to_vec(),
        ]
        .concat()
    }

    fn seek_head(places: &[(u32, u64)]) -> Vec<u8> {
        let places = places.iter().map(|(name, at)| {
            let name = element(id::SEEK_ID, &[&name.to_be_bytes()]);
            element(
                id::SEEK,
                &[&name, &unsigned_element(id::SEEK_POSITION, *at)],
            )
        });
        element(id::SEEK_HEAD, &[&places.collect::<Vec<_>>().concat()])
    }

    fn write(&mut self, bytes: &[u8]) -> Result<()> {
        self.out.write_all(bytes)?;
        self.at += bytes.len() as u64;
        Ok(())
    }

    /// Adds `block`, which is at `time`. A new cluster starts with every picture that is a `key`, and
    /// after `long`.
    fn block(&mut self, time: i64, key: bool, long: i64, block: Block) -> Result<()> {
        let full = self.cluster.len() + block.bytes.len() > CLUSTER;
        let near = i16::try_from(time - self.time).ok();
        if self.count > 0 && (key || full || near.is_none() || time - self.time > long) {
            self.flush()?;
        }
        if self.count == 0 {
            self.time = time.max(0);
        }
        let near = i16::try_from(time - self.time).map_err(|_| BROKEN)?;
        self.cluster.extend(block.element(near));
        self.count += 1;
        Ok(())
    }

    /// Whether the last block started a cluster
    fn is_new(&self) -> bool {
        self.count == 1
    }

    /// Says that playing can start at `time` with the last block, which is of `track`.
    fn cue(&mut self, time: i64, track: u64) {
        let places = [
            unsigned_element(id::CUE_TRACK, track),
            unsigned_element(id::CUE_CLUSTER, self.at - self.content),
        ];
        let places = element(id::CUE_PLACES, &[&places.concat()]);
        let time = unsigned_element(id::CUE_TIME, time.max(0) as u64);
        self.cues.extend(element(id::CUE, &[&time, &places]));
    }

    fn flush(&mut self) -> Result<()> {
        let blocks = std::mem::take(&mut self.cluster);
        let time = unsigned_element(id::TIME, self.time as u64);
        self.count = 0;
        self.write(&element(id::CLUSTER, &[&time, &blocks]))
    }

    fn finish(mut self) -> Result<()> {
        if self.count > 0 {
            self.flush()?;
        }
        if self.cues.is_empty() {
            return Err(Error::Nothing);
        }
        self.places.push((id::CUES, self.at - self.content));
        let cues = element(id::CUES, &[&self.cues]);
        self.write(&cues)?;
        self.out.seek(SeekFrom::Start(self.segment))?;
        self.out.write_all(&Self::segment(self.at - self.content))?;
        self.out.write_all(&Self::seek_head(&self.places))?;
        self.out.seek(SeekFrom::Start(self.at))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;
    use crate::media::tests::{data, made, withstands};

    fn read(file: &[u8]) -> Film {
        Film::read(&mut Cursor::new(file)).unwrap()
    }

    /// The blocks of the track `number`, counted from 0.
    fn blocks(file: &[u8], number: usize) -> Vec<Block> {
        let film = read(file);
        let mut walk = Walk::new(Cursor::new(file), film.clusters[0].at).unwrap();
        let blocks = std::iter::from_fn(|| walk.block().unwrap());
        let track = film.tracks[number].number;
        blocks.filter(|block| block.track == track).collect()
    }

    /// When the frames of a track are shown, and what is in them
    fn shown(file: &[u8], number: usize) -> Vec<(i64, Vec<u8>)> {
        let blocks = blocks(file, number).into_iter();
        let frames = blocks.map(|block| (block.time, block.frames().unwrap().concat()));
        frames.collect()
    }

    #[test]
    fn a_film_says_what_it_holds() {
        let film = read(&data("film.mkv"));
        let about = film.about();
        assert!((3.99..4.1).contains(&about.seconds), "{}", about.seconds);
        assert!(about.pictures);
        let languages = about.sounds.iter().map(|it| it.language.as_deref());
        assert!(languages.eq([Some("eng"), Some("deu")]));
        assert_eq!(film.keys.len(), 4);
        let endings = [Keep::All, Keep::Sound(0), Keep::Sound(1)].map(|keep| film.ending(keep));
        assert_eq!(endings, ["mkv", "m4a", "opus"]);
    }

    #[test]
    fn a_part_starts_with_a_whole_picture() {
        let film = data("film.mkv");
        // It is a frame of sound late.
        let start = read(&film).start(Keep::All, 2.7);
        assert_eq!(start, 2.023);
        assert_eq!(read(&film).start(Keep::Sound(0), 2.7), 2.7);
        assert_eq!(read(&film).starts(), [0.023, 1.023, 2.023, 3.023]);
        let part = made(&film, Keep::All, Some(2.7..start + 1.5)).unwrap();
        assert_eq!(read(&part).about().seconds, 1.5);
        assert_eq!(read(&part).about().sounds, read(&film).about().sounds);

        let moved = |number: usize| -> Vec<(i64, Vec<u8>)> {
            let shown = shown(&film, number).into_iter();
            let shown = shown.filter(|it| (2023..3523).contains(&it.0));
            shown.map(|(time, bytes)| (time - 2023, bytes)).collect()
        };
        // Some pictures are made from ones that are shown after the end.
        let pictures = shown(&part, 0).into_iter();
        let (inside, after): (Vec<_>, Vec<_>) = pictures.partition(|it| it.0 < 1500);
        assert_eq!(inside, moved(0));
        assert_eq!(inside.len(), 15);
        assert!(after.len() <= 2);
        assert_eq!(shown(&part, 1), moved(1));
        assert_eq!(shown(&part, 2), moved(2));
    }

    #[test]
    fn it_is_known_where_playing_can_start() {
        let film = data("film.mkv");
        for part in [Some(1.2..3.8), None] {
            let file = made(&film, Keep::All, part).unwrap();
            let start = read(&file);
            let segment = file
                .windows(4)
                .position(|it| it == id::SEGMENT.to_be_bytes())
                .unwrap();
            let content = &file[segment + 12..];
            let places = find(content, id::SEEK_HEAD).unwrap();
            let places = elements(places).map(|(_, it)| {
                let at = find(it, id::SEEK_POSITION).and_then(unsigned).unwrap() as usize;
                assert!(content[at..].starts_with(find(it, id::SEEK_ID).unwrap()));
                find(it, id::SEEK_ID).unwrap()
            });
            assert!(places.eq([id::INFO, id::TRACKS, id::CUES].map(u32::to_be_bytes)));
            let cues = find(content, id::CUES).unwrap();
            let cued = start.cued(cues, segment as u64 + 12);
            let keys = blocks(&file, 0).into_iter().filter(|it| it.key);
            assert!(keys.map(|it| it.time).eq(cued.iter().map(|it| it.time)));
        }
    }

    #[test]
    fn subtitles_and_chapters_are_cut_with_the_film() {
        // One is shown from 0.5 to 2.5, and one from 3 to 3.8, of which 23 ms pass before it starts.
        let film = data("film.mkv");
        let part = made(&film, Keep::All, Some(1.1..3.523)).unwrap();
        let texts = blocks(&part, 3).into_iter().map(|it| (it.time, it.length));
        assert_eq!(
            texts.collect::<Vec<_>>(),
            [(0, Some(1500)), (2000, Some(500))]
        );

        let chapters = read(&part).chapters;
        let chapters = find(&chapters, id::EDITION).unwrap();
        let chapters = elements(chapters).filter(|it| it.0 == id::CHAPTER);
        let times = chapters.map(|(_, it)| {
            let time = |name| find(it, name).and_then(unsigned).unwrap() / 1_000_000;
            (time(id::CHAPTER_START), time(id::CHAPTER_END))
        });
        assert_eq!(times.collect::<Vec<_>>(), [(0, 477), (477, 2500)]);
    }

    #[test]
    fn a_sound_comes_out_as_it_is() {
        let film = data("film.mkv");
        let joined = |file: &[u8], number| -> Vec<u8> {
            shown(file, number)
                .into_iter()
                .flat_map(|it| it.1)
                .collect()
        };
        let song = made(&film, Keep::Sound(0), None).unwrap();
        let sound = joined(&film, 1);
        assert!(song.windows(sound.len()).any(|it| it == sound));
        let about = crate::media::Media::read(&mut Cursor::new(song))
            .unwrap()
            .about();
        assert!((3.99..4.1).contains(&about.seconds) && !about.pictures);

        let song = made(&film, Keep::Sound(1), Some(1.5..2.75)).unwrap();
        let about = crate::media::Media::read(&mut Cursor::new(song))
            .unwrap()
            .about();
        assert!((about.seconds - 1.25).abs() < 0.001, "{}", about.seconds);
    }

    #[test]
    fn a_film_without_an_index_is_gone_through() {
        let film = data("film.mkv");
        let whole = read(&film);
        // As it is written live: nobody knew then how long its clusters are.
        let mut live = film.clone();
        for cluster in &whole.clusters {
            let at = cluster.at as usize;
            let (_, _, start) = head(&live[at..]).unwrap();
            live[at + 4..at + start].fill(0xff);
            live[at + 4] = 0xff >> (start - 5);
        }
        let live = read(&live);
        let marks = |marks: &[Mark]| marks.iter().map(|it| (it.time, it.at)).collect::<Vec<_>>();
        assert_eq!(marks(&live.clusters), marks(&whole.clusters));
        assert_eq!(marks(&live.keys), marks(&whole.keys));
        // One that broke off still has what is there.
        let short = made(&film[..film.len() / 2], Keep::Silent, None).unwrap();
        assert!(shown(&film, 0).starts_with(&shown(&short, 0)));
    }

    #[test]
    fn frames_are_told_apart() {
        let frames = |flags: u8, content: &[u8]| {
            let content = [&[0x81, 0, 0, flags], content].concat();
            let block = Block::read(id::SIMPLE_BLOCK, &content, 0).unwrap();
            let frames = block.frames()?.into_iter().map(<[u8]>::to_vec);
            Some(frames.collect::<Vec<_>>())
        };
        let long = [7; 300];
        let sizes = |sizes: &[u8]| [sizes, &long, b"ab", b"cde"].concat();
        let expected = Some(vec![long.to_vec(), b"ab".to_vec(), b"cde".to_vec()]);
        assert_eq!(frames(2, &sizes(&[2, 255, 45, 2])), expected);
        // 300, then 298 fewer
        assert_eq!(frames(6, &sizes(&[2, 0x41, 0x2c, 0x5e, 0xd5])), expected);
        let same = vec![b"ab".to_vec(), b"cd".to_vec()];
        assert_eq!(frames(4, b"\x01abcd"), Some(same));
        assert_eq!(frames(0, b"abc"), Some(vec![b"abc".to_vec()]));
        assert_eq!(frames(2, &[3, 200, 0]), None);
    }

    #[test]
    fn damaged_files_do_no_harm() {
        withstands(&data("film.mkv"));
    }
}
