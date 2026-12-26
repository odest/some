//! MP4, M4A, and MOV files, as in ISO/IEC 14496-12 and Apple's QuickTime File Format. How pictures
//! and sound are coded doesn't matter: what a file says of it goes into the new one as it is.

use std::{
    io::{Cursor, Read, Seek, SeekFrom, Write},
    ops::Range,
};

use super::{About, Error, Fields, Keep, Make, Result, Sound, Work, copy};
use crate::mp4::{Chunk as Pictures, Format, Frame, boxed, full, table};

/// The units of a second in which a new file says when its tracks play
const UNITS: u32 = 90_000;
/// More pictures and sounds than a day of video has
const MOST: usize = 12_000_000;
/// How many seconds of a track lie together in a new file
const TOGETHER: f64 = 0.5;
/// How much of `moov` is read at most. That of a film of three hours has some 10 MB.
const LONGEST: u64 = 512 << 20;

/// Later than anything in a file, in any units
const LATEST: i64 = 1 << 60;

/// Whether a file that starts with `start` is one of these. Old MOV files don't say so, but start
/// with one of the other boxes.
pub(super) fn is(start: &[u8]) -> bool {
    let kind = start.get(4..8).unwrap_or_default();
    [&b"ftyp"[..], b"moov", b"mdat", b"wide", b"free", b"skip"].contains(&kind)
}

/// Shorthand for what is wrong with most broken files
const TABLES: Error = Error::Broken("its tables don't fit together");
const SHORT: Error = Error::Broken("it ends too early");

/// `time` as a number to reckon with
fn known(time: u64) -> Result<i64> {
    let time = i64::try_from(time).ok().filter(|time| *time < LATEST);
    time.ok_or(TABLES)
}

/// The boxes in `bytes`: their kind, and what is in them.
fn boxes(mut bytes: &[u8]) -> impl Iterator<Item = (&[u8; 4], &[u8])> {
    std::iter::from_fn(move || {
        let size = u32::from_be_bytes(*bytes.first_chunk()?) as usize;
        let kind = bytes.get(4..8)?.first_chunk()?;
        let (head, size) = match size {
            0 => (8, bytes.len()),
            1 => {
                let size = u64::from_be_bytes(*bytes.get(8..)?.first_chunk()?);
                (16, size.try_into().ok()?)
            }
            size => (8, size),
        };
        let content = bytes.get(head..size)?;
        bytes = &bytes[size..];
        Some((kind, content))
    })
}

/// What is in the first box of `kind` in `bytes`.
fn find<'a>(bytes: &'a [u8], kind: &[u8; 4]) -> Option<&'a [u8]> {
    boxes(bytes).find(|(it, _)| *it == kind).map(|(_, it)| it)
}

fn need<'a>(bytes: &'a [u8], kind: &[u8; 4]) -> Result<&'a [u8]> {
    find(bytes, kind).ok_or(Error::Broken("something is missing in it"))
}

/// The version and the fields of a box that starts with one.
fn versioned(bytes: &[u8]) -> Result<(u8, Fields<'_>)> {
    let mut fields = Fields(bytes);
    let version = fields.number(1)? as u8;
    fields.bytes(3)?;
    Ok((version, fields))
}

/// The entries of a table, each with `each` numbers.
fn entries<const EACH: usize>(
    bytes: &[u8],
) -> Result<impl Iterator<Item = [u32; EACH]> + Clone + '_> {
    let (_, mut fields) = versioned(bytes)?;
    let count = fields.u32()? as usize;
    let size = count.checked_mul(4 * EACH).ok_or(TABLES)?;
    let entries = fields.bytes(size)?.chunks_exact(4 * EACH);
    Ok(entries.map(|entry| {
        std::array::from_fn(|at| {
            let number = entry[4 * at..].first_chunk();
            u32::from_be_bytes(*number.expect("an entry has all its numbers"))
        })
    }))
}

/// A picture, a frame of sound, or a text, or many frames of plain sound.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sample {
    /// Where it is in the file
    at: u64,
    size: u32,
    /// When it is decoded, in units of its track
    time: i64,
    length: u32,
    /// How much later it is shown
    delay: i32,
    /// How many it stands for
    count: u32,
    /// Which of the descriptions in `stsd` it goes by
    format: u32,
    /// Whether it needs none of those before it
    key: bool,
}

impl Sample {
    fn shown(&self) -> i64 {
        self.time + i64::from(self.delay)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Pictures,
    Sound,
    /// Subtitles, or the names of chapters
    Text,
    Other,
}

struct Track {
    kind: Kind,
    id: u32,
    flags: u32,
    /// The end of `tkhd`: its place among the others, volume, rotation, and size
    looks: Vec<u8>,
    units: u32,
    language: [u8; 2],
    /// The boxes `hdlr` and the one of its kind, such as `vmhd`
    handler: Vec<u8>,
    header: Vec<u8>,
    /// What is in `stsd`
    formats: Vec<u8>,
    /// What it is called
    names: Vec<u8>,
    /// The tracks with the names of its chapters
    chapters: Vec<u32>,
    /// The time of the track at which the file starts
    zero: i64,
    /// The time of the track at which it stops, if that is before its end
    until: Option<i64>,
    samples: Vec<Sample>,
}

impl Track {
    fn read(bytes: &[u8], units: u32, whole: u64) -> Result<Self> {
        let media = need(bytes, b"mdia")?;
        let info = need(media, b"minf")?;
        let tables = need(info, b"stbl")?;

        let header = need(bytes, b"tkhd")?;
        let flags = u32::from_be_bytes(*header.first_chunk().ok_or(TABLES)?) & 0xff_ffff;
        let (version, mut fields) = versioned(header)?;
        let wide = if version == 1 { 8 } else { 4 };
        fields.bytes(2 * wide)?;
        let id = fields.u32()?;
        fields.bytes(4 + wide)?;
        let looks = fields.bytes(60)?.to_vec();

        let (version, mut fields) = versioned(need(media, b"mdhd")?)?;
        let wide = if version == 1 { 8 } else { 4 };
        fields.bytes(2 * wide)?;
        let own = fields.u32()?;
        if own == 0 {
            return Err(TABLES);
        }
        fields.bytes(wide)?;
        let language = *fields.bytes(2)?.first_chunk().ok_or(TABLES)?;

        let handler = need(media, b"hdlr")?;
        let kind = match handler.get(8..12).unwrap_or_default() {
            b"vide" => Kind::Pictures,
            b"soun" => Kind::Sound,
            b"text" | b"sbtl" | b"subt" | b"clcp" => Kind::Text,
            _ => Kind::Other,
        };
        let known = [b"vmhd", b"smhd", b"nmhd", b"sthd", b"gmhd"];
        let header = boxes(info).find(|(kind, _)| known.contains(kind));
        let header = header.map_or_else(Vec::new, |(kind, it)| boxed(kind, &[it]));
        let names = find(bytes, b"udta").map_or_else(Vec::new, |it| boxed(b"udta", &[it]));
        let chapters = find(bytes, b"tref").and_then(|it| find(it, b"chap"));
        let (chapters, _) = chapters.unwrap_or_default().as_chunks::<4>();

        let mut track = Self {
            kind,
            id,
            flags,
            looks,
            units: own,
            language,
            handler: boxed(b"hdlr", &[handler]),
            header,
            formats: need(tables, b"stsd")?.to_vec(),
            names,
            chapters: chapters.iter().map(|id| u32::from_be_bytes(*id)).collect(),
            zero: 0,
            until: None,
            samples: Vec::new(),
        };
        if kind == Kind::Other {
            return Ok(track);
        }
        if track.formats().any(|(kind, _)| kind.starts_with(b"enc")) {
            return Err(Error::Unsupported("a protected file"));
        }
        track.place(bytes, units)?;
        track.samples = samples(tables, own, whole)?;
        Ok(track)
    }

    /// The descriptions of how it is coded
    fn formats(&self) -> impl Iterator<Item = (&[u8; 4], &[u8])> {
        boxes(self.formats.get(8..).unwrap_or_default())
    }

    /// Reads which part of it plays when, in a file of `units` a second.
    fn place(&mut self, bytes: &[u8], units: u32) -> Result<()> {
        let Some(edits) = find(bytes, b"edts").and_then(|it| find(it, b"elst")) else {
            return Ok(());
        };
        let own = |time: u64| {
            let time = u128::from(time) * u128::from(self.units) / u128::from(units.max(1));
            known(u64::try_from(time).map_err(|_| TABLES)?)
        };
        let (version, mut fields) = versioned(edits)?;
        let (mut wait, mut plays) = (0, None::<(i64, i64)>);
        for _ in 0..fields.u32()? {
            let (length, start) = if version == 1 {
                (
                    fields.number(8)?,
                    (fields.number(8)? as i64).clamp(-LATEST, LATEST),
                )
            } else {
                (fields.number(4)?, i64::from(fields.u32()? as i32))
            };
            let (length, speed) = (own(length)?, fields.u32()?);
            // A length of 0 is until the end, as in files that were written while recording.
            let end = start + if length == 0 { LATEST } else { length };
            // What the units of the file round off
            let near = i64::from(self.units / units.max(1)) + 1;
            match &mut plays {
                None if start < 0 => wait = known((wait + length) as u64)?,
                None if speed == 1 << 16 => plays = Some((start, end)),
                // It goes on where it was.
                Some((_, last)) if speed == 1 << 16 && (start - *last).abs() <= near => {
                    *last = end;
                }
                _ => return Err(Error::Unsupported("a file put together from parts")),
            }
        }
        if let Some((start, end)) = plays {
            self.zero = start - wait;
            self.until = Some(end);
        }
        Ok(())
    }

    /// When `time` of its own is in the file, in seconds
    fn seconds(&self, time: i64) -> f64 {
        (time - self.zero) as f64 / f64::from(self.units)
    }

    /// The time of its own at `seconds` of the file
    fn time(&self, seconds: f64) -> i64 {
        // Rounded, since `seconds` is often what `Self::seconds` gave.
        self.zero + (seconds * f64::from(self.units)).round() as i64
    }

    /// Where it stops
    fn end(&self) -> i64 {
        // Pictures aren't in the order they are shown in, but the last one is among the last.
        let last = self.samples.iter().rev().take(32);
        let last = last.map(|it| it.shown() + i64::from(it.length)).max();
        let last = last.unwrap_or(self.zero);
        self.until.map_or(last, |until| until.min(last))
    }

    /// The last picture shown until `time` that needs none before it, or else the first.
    fn key(&self, time: i64) -> usize {
        let before = self.samples.partition_point(|it| it.time <= time);
        let known = |at: &usize| self.samples[*at].key && self.samples[*at].shown() <= time;
        let first = || self.samples.iter().position(|it| it.key);
        (0..before).rev().find(known).or_else(first).unwrap_or(0)
    }

    /// What of it is needed to play it from `start` until `end`.
    fn between(&self, start: i64, end: i64) -> Vec<Sample> {
        let ends = |it: &Sample| it.shown() + i64::from(it.length);
        let samples = &self.samples;
        let from = match self.kind {
            Kind::Pictures => self.key(start),
            Kind::Sound => {
                let first = samples.partition_point(|it| ends(it) <= start);
                let first = first.saturating_sub(self.lead());
                (0..=first)
                    .rev()
                    .find(|at| samples.get(*at).is_some_and(|it| it.key))
                    .unwrap_or(first)
            }
            _ => samples.partition_point(|it| ends(it) <= start),
        };
        let Some(first) = samples.get(from) else {
            return Vec::new();
        };
        let until = samples.iter().rposition(|it| it.shown() < end);
        let taken = &samples[from..until.map_or(from, |last| last + 1).max(from)];
        // Pictures that come after the first but are shown before it need some that aren't there.
        let whole = |it: &&Sample| self.kind != Kind::Pictures || it.shown() >= first.shown();
        taken.iter().filter(whole).copied().collect()
    }

    /// How many frames before the one that is heard first it takes to decode that one
    fn lead(&self) -> usize {
        match self.formats().next() {
            // 80 ms, as RFC 7845 has it
            Some((b"Opus", _)) => 4,
            // Lossless ones stand for themselves, as plain sound does.
            Some((b"alac" | b"fLaC", _)) => 0,
            _ if self.samples.iter().any(|it| it.count > 1) => 0,
            _ => 1,
        }
    }
}

/// What the tables of a track with `units` a second say about its samples, in a file of `whole` bytes.
fn samples(tables: &[u8], units: u32, whole: u64) -> Result<Vec<Sample>> {
    let (_, mut sizes) = versioned(find(tables, b"stsz").ok_or(Error::Unsupported("stz2"))?)?;
    let (same, total) = (sizes.u32()?, sizes.u32()? as usize);
    let sizes = if same == 0 {
        sizes.bytes(total.checked_mul(4).ok_or(TABLES)?)?
    } else {
        &[]
    };
    let size = |at: usize| match sizes.get(4 * at..).and_then(|rest| rest.first_chunk()) {
        Some(size) => u32::from_be_bytes(*size),
        None => same,
    };

    let mut lengths = entries::<2>(need(tables, b"stts")?)?;
    let mut delays = find(tables, b"ctts").map(entries::<2>).transpose()?;
    let keys = find(tables, b"stss").map(entries::<1>).transpose()?;
    let mut keys = keys.map(|keys| keys.map(|[key]| key).peekable());

    // Plain sound has one for every moment, so fifty of them a second are made of it.
    let mut once = lengths.clone();
    let (first, more) = (once.next(), once.next());
    let together = match (first, more) {
        (Some([_, length]), None) if same > 0 && delays.is_none() && keys.is_none() => {
            (units / 50 / length.max(1)).max(1)
        }
        _ => 1,
    };
    if total / together as usize > MOST {
        return Err(Error::Unsupported("a file this long"));
    }

    let places: Box<dyn Iterator<Item = u64>> = match find(tables, b"co64") {
        Some(places) => Box::new(
            entries::<2>(places)?.map(|[high, low]| u64::from(high) << 32 | u64::from(low)),
        ),
        None => Box::new(entries::<1>(need(tables, b"stco")?)?.map(|[place]| place.into())),
    };
    let mut spans = entries::<3>(need(tables, b"stsc")?)?.peekable();
    let mut span = [0; 3];

    let mut samples = Vec::new();
    let (mut done, mut time) = (0, 0);
    let (mut length, mut delay) = ([0, 0], [0, 0]);
    for (number, place) in (1..).zip(places) {
        if let Some(next) = spans.next_if(|[from, ..]| *from == number) {
            span = next;
        }
        let (mut at, mut left) = (place, span[1]);
        while left > 0 && done < total {
            while length[0] == 0 {
                // The last ones are missing in some files, and last as long as those before.
                length = match lengths.next() {
                    Some(next) => next,
                    None => [u32::MAX, length[1]],
                };
            }
            if let Some(delays) = &mut delays {
                while delay[0] == 0 {
                    delay = delays.next().unwrap_or([u32::MAX, 0]);
                }
                delay[0] -= 1;
            }
            let count = together.min(left).min((total - done) as u32).min(length[0]);
            let key = match &mut keys {
                Some(keys) => keys.next_if(|key| *key as usize == done + 1).is_some(),
                None => true,
            };
            let sample = Sample {
                at,
                size: size(done).checked_mul(count).ok_or(TABLES)?,
                time,
                length: length[1].checked_mul(count).ok_or(TABLES)?,
                delay: delay[1] as i32,
                count,
                format: span[2],
                key,
            };
            at = at.saturating_add(sample.size.into());
            if at > whole {
                return Err(SHORT);
            }
            time += i64::from(sample.length);
            length[0] -= count;
            left -= count;
            done += count as usize;
            samples.push(sample);
        }
    }
    if done < total {
        return Err(TABLES);
    }
    Ok(samples)
}

/// What a file holds.
pub(super) struct Movie {
    /// The box `ftyp`
    brands: Vec<u8>,
    /// When it was made and last changed, as the file says it
    made: [u64; 2],
    /// The boxes `udta` and `meta`: what it is called, who made it, its cover
    names: Vec<(&'static [u8; 4], Vec<u8>)>,
    tracks: Vec<Track>,
}

impl Movie {
    pub fn read(file: &mut (impl Read + Seek)) -> Result<Self> {
        let whole = file.seek(SeekFrom::End(0))?;
        let (mut brands, mut movie) = (Vec::new(), None);
        let mut fragments = Vec::new();
        let mut at = 0;
        while at + 8 <= whole {
            file.seek(SeekFrom::Start(at))?;
            let mut head = [0; 16];
            file.read_exact(&mut head[..8])?;
            let mut fields = Fields(&head[..8]);
            let (mut size, kind) = (fields.number(4)?, fields.number(4)? as u32);
            let mut start = 8;
            match size {
                0 => size = whole - at,
                1 => {
                    file.read_exact(&mut head[8..])?;
                    (size, start) = (Fields(&head[8..]).number(8)?, 16);
                }
                _ => {}
            }
            let kind = kind.to_be_bytes();
            let needed = [b"ftyp", b"moov", b"moof"].contains(&&kind);
            if size < start || (needed && size > whole - at) {
                return Err(SHORT);
            }
            if needed {
                if size > LONGEST {
                    return Err(Error::Unsupported("a file this long"));
                }
                let mut content = vec![0; (size - start) as usize];
                file.read_exact(&mut content)?;
                match &kind {
                    b"ftyp" => brands = boxed(b"ftyp", &[&content]),
                    b"moov" => movie = Some(content),
                    _ => fragments.push((at, content)),
                }
            }
            at = at.saturating_add(size);
        }
        let movie = movie.ok_or(Error::Broken("it was never finished"))?;

        let (version, mut fields) = versioned(need(&movie, b"mvhd")?)?;
        let wide = if version == 1 { 8 } else { 4 };
        let made = [fields.number(wide)?, fields.number(wide)?];
        let units = fields.u32()?;
        let tracks = boxes(&movie).filter(|(kind, _)| *kind == b"trak");
        let mut tracks = tracks
            .map(|(_, track)| Track::read(track, units, whole))
            .collect::<Result<Vec<Track>>>()?;
        if let Some(extends) = find(&movie, b"mvex") {
            for (at, fragment) in &fragments {
                add(&mut tracks, extends, *at, fragment, whole)?;
            }
        }
        tracks.retain(|track| !track.samples.is_empty());
        let names = [b"udta", b"meta"].map(|kind| Some((kind, find(&movie, kind)?.to_vec())));
        Ok(Self {
            brands,
            made,
            names: names.into_iter().flatten().collect(),
            tracks,
        })
    }

    fn sounds(&self) -> impl Iterator<Item = &Track> {
        self.tracks.iter().filter(|it| it.kind == Kind::Sound)
    }

    fn pictures(&self) -> Option<&Track> {
        self.tracks.iter().find(|it| it.kind == Kind::Pictures)
    }

    pub fn about(&self) -> About {
        let ends = self.tracks.iter().filter(|it| it.kind != Kind::Text);
        let ends = ends.map(|track| track.seconds(track.end()));
        About {
            seconds: ends.fold(0., f64::max),
            pictures: self.pictures().is_some(),
            sounds: self.sounds().map(Track::sound).collect(),
        }
    }

    pub fn start(&self, keep: Keep, from: f64) -> f64 {
        let sound = matches!(keep, Keep::Sound(_));
        match self.pictures().filter(|_| !sound) {
            Some(track) => {
                let key = track.samples[track.key(track.time(from))];
                track.seconds(key.shown()).max(0.)
            }
            None => from,
        }
    }

    pub fn starts(&self) -> Vec<f64> {
        let keys = self.pictures().map(|track| {
            let keys = track.samples.iter().filter(|it| it.key);
            keys.map(|key| track.seconds(key.shown()).max(0.))
        });
        keys.into_iter().flatten().collect()
    }

    pub fn ending(&self, keep: Keep) -> &'static str {
        let sound = matches!(keep, Keep::Sound(_)) || self.pictures().is_none();
        match self.brands.get(8..12) {
            _ if sound => "m4a",
            Some(b"qt  ") | None => "mov",
            Some(brand) if brand.starts_with(b"3g") => "3gp",
            _ => "mp4",
        }
    }

    /// The tracks that go into the new file
    fn kept(&self, keep: Keep) -> Result<Vec<&Track>> {
        let kept: Vec<&Track> = match keep {
            Keep::All => self.tracks.iter().collect(),
            Keep::Sound(number) => self.sounds().nth(number).into_iter().collect(),
            Keep::Silent => {
                let silent = self.tracks.iter().filter(|it| it.kind != Kind::Sound);
                silent.collect()
            }
        };
        let any = kept.iter().any(|it| it.kind != Kind::Text);
        if any { Ok(kept) } else { Err(Error::Nothing) }
    }

    pub fn make(
        &self,
        file: &mut (impl Read + Seek),
        make: &Make,
        out: &mut impl Write,
        work: &Work,
    ) -> Result<()> {
        let kept = self.kept(make.keep)?;
        let span = match &make.part {
            Some(part) => self.start(make.keep, part.start)..part.end,
            None => 0. ..f64::INFINITY,
        };
        let mut parts: Vec<Part> = kept.iter().map(|track| Part::new(track, &span)).collect();
        parts.retain(|part| !part.samples.is_empty());
        if parts.iter().all(|part| part.track.kind == Kind::Text) {
            return Err(Error::Nothing);
        }
        let chunks = chunks(&mut parts);

        let sound = matches!(make.keep, Keep::Sound(_));
        let brands = match &self.brands[..] {
            _ if sound => boxed(b"ftyp", &[b"M4A \0\0\x02\0M4A mp42isom"]),
            brands => brands.to_vec(),
        };
        let names = self.names(sound, make.part.is_some());
        // Where the media starts depends on how long this is, but not the other way round.
        let about = |media: u64| describe(&parts, &chunks, self.made, &names, media);
        let size: u64 = chunks.iter().map(|chunk| chunk.size).sum();
        let media = (brands.len() + about(0).len()) as u64 + 16;
        out.write_all(&brands)?;
        out.write_all(&about(media))?;
        out.write_all(&[0, 0, 0, 1])?;
        out.write_all(b"mdat")?;
        out.write_all(&(size + 16).to_be_bytes())?;

        let (mut done, mut buffer) = (0, Vec::new());
        for chunk in &chunks {
            for run in runs(&parts[chunk.part].samples[chunk.samples.clone()]) {
                work.did(done, size)?;
                file.seek(SeekFrom::Start(run.start))?;
                copy(file, out, run.end - run.start, &mut buffer)?;
                done += run.end - run.start;
            }
        }
        Ok(())
    }

    /// The boxes with what the new file is called and who made it. That of a sound doesn't say where
    /// its video was taken, and that of a part has no chapters by the times of the whole.
    fn names(&self, sound: bool, part: bool) -> Vec<u8> {
        let own = matches!(self.brands.get(8..12), Some(b"qt  ") | None);
        let kept = self.names.iter().filter(|_| !(sound && own));
        let kept = kept.map(|(kind, names)| {
            if *kind != b"udta" {
                return boxed(kind, &[names]);
            }
            let kept = boxes(names).filter(|(kind, _)| match *kind {
                b"meta" => true,
                b"chpl" => !part && !sound,
                _ => !sound,
            });
            let kept: Vec<Vec<u8>> = kept.map(|(kind, it)| boxed(kind, &[it])).collect();
            boxed(b"udta", &[&kept.concat()])
        });
        kept.collect::<Vec<_>>().concat()
    }
}

impl Track {
    fn sound(&self) -> Sound {
        let language = u16::from_be_bytes(self.language);
        // Three letters of five bits each. Lower numbers are QuickTime's own.
        let letters = [10, 5, 0].map(|shift| (language >> shift & 0x1f) as u8 + 0x60);
        let language = (language >= 0x400).then(|| String::from_utf8_lossy(&letters).into_owned());
        let name = boxes(&self.names).find_map(|(_, names)| find(names, b"name"));
        let name = name.map(|name| String::from_utf8_lossy(name).into_owned());
        let shape = self.formats().next().map(|(_, format)| format);
        let channels = shape.and_then(|shape| shape.get(16..)?.first_chunk());
        Sound {
            language: language
                .filter(|it| it != "und" && it.bytes().all(|b| b.is_ascii_lowercase())),
            name: name.filter(|name| !name.trim().is_empty()),
            channels: shape
                .and_then(dolby)
                .or(channels.map(|channels| u16::from_be_bytes(*channels)))
                .unwrap_or(0),
        }
    }
}

/// How many channels the sound that `format` describes has, if it is one of Dolby's. Of those the usual
/// place always says 2.
fn dolby(format: &[u8]) -> Option<u16> {
    let about = format.get(28..)?;
    // Three bits for how many are in front and behind, and one for the bass
    let shape = if let Some(ac3) = find(about, b"dac3") {
        ac3.get(1)? >> 2
    } else {
        *find(about, b"dec3")?.get(3)?
    };
    let around = [2, 1, 2, 3, 3, 4, 4, 5][usize::from(shape >> 1 & 7)];
    Some(around + u16::from(shape & 1))
}

/// Adds the samples in the box `moof` at `place` to their tracks, in a file of `whole` bytes. Files
/// that are written while recording have many of those in place of one table.
fn add(
    tracks: &mut [Track],
    extends: &[u8],
    place: u64,
    fragment: &[u8],
    whole: u64,
) -> Result<()> {
    let mut next = place;
    for (_, part) in boxes(fragment).filter(|(kind, _)| *kind == b"traf") {
        let header = need(part, b"tfhd")?;
        let flags = u32::from_be_bytes(*header.first_chunk().ok_or(TABLES)?);
        let (_, mut fields) = versioned(header)?;
        let id = fields.u32()?;
        let base = match flags {
            flags if flags & 1 != 0 => fields.number(8)?,
            flags if flags & 0x2_0000 != 0 => place,
            _ => next,
        };
        let common = boxes(extends).filter(|(kind, _)| *kind == b"trex");
        let mut common = common.filter_map(|(_, it)| Some(versioned(it).ok()?.1));
        let common = common.find_map(|mut it| (it.u32().ok()? == id).then_some(it));
        let mut common = common.ok_or(TABLES)?;
        let mut usual = [0; 4];
        for (value, flag) in usual.iter_mut().zip([2, 8, 0x10, 0x20]) {
            let own = common.u32()?;
            *value = if flags & flag != 0 {
                fields.u32()?
            } else {
                own
            };
        }
        let [format, length, size, about] = usual;

        let track = tracks.iter_mut().find(|track| track.id == id);
        let track = track.ok_or(TABLES)?;
        let mut time = match find(part, b"tfdt") {
            Some(time) => {
                let (version, mut fields) = versioned(time)?;
                let time = fields.number(if version == 1 { 8 } else { 4 })?;
                known(time)?
            }
            None => track
                .samples
                .last()
                .map_or(0, |it| it.time + i64::from(it.length)),
        };
        let mut at = base;
        for (_, run) in boxes(part).filter(|(kind, _)| *kind == b"trun") {
            let flags = u32::from_be_bytes(*run.first_chunk().ok_or(TABLES)?);
            let (_, mut fields) = versioned(run)?;
            let count = fields.u32()?;
            if flags & 1 != 0 {
                let offset = i64::from(fields.u32()? as i32);
                at = base.checked_add_signed(offset).ok_or(TABLES)?;
            }
            let first = (flags & 4 != 0).then(|| fields.u32()).transpose()?;
            for number in 0..count {
                let mut own = |flag: u32, usual: u32| match flags & flag {
                    0 => Ok(usual),
                    _ => fields.u32(),
                };
                let (length, size) = (own(0x100, length)?, own(0x200, size)?);
                let about = own(0x400, first.filter(|_| number == 0).unwrap_or(about))?;
                let delay = own(0x800, 0)? as i32;
                let sample = Sample {
                    at,
                    size,
                    time,
                    length,
                    delay,
                    count: 1,
                    format,
                    key: about & 0x1_0000 == 0,
                };
                at = at.saturating_add(size.into());
                if at > whole {
                    return Err(SHORT);
                }
                if size == 0 {
                    return Err(TABLES);
                }
                time += i64::from(length);
                if track.kind != Kind::Other {
                    track.samples.push(sample);
                }
                if track.samples.len() > MOST {
                    return Err(Error::Unsupported("a file this long"));
                }
            }
        }
        next = at;
    }
    Ok(())
}

/// The pictures in `file`, a whole one that is held in memory, and how they are coded.
pub(crate) fn pictures(file: &[u8]) -> Result<(Format, Pictures)> {
    let movie = Movie::read(&mut Cursor::new(file))?;
    let track = movie.pictures().ok_or(Error::Nothing)?;
    let (kind, about) = track.formats().next().ok_or(TABLES)?;
    let mut fields = Fields(about);
    // What is the same in the description of all pictures
    fields.bytes(24)?;
    let format = Format::Described {
        width: fields.number(2)? as u16,
        height: fields.number(2)? as u16,
        units: track.units,
        entry: boxed(kind, &[about]),
    };
    let mut pictures = Pictures::default();
    for sample in &track.samples {
        let start = usize::try_from(sample.at).map_err(|_| TABLES)?;
        let bytes = file
            .get(start..)
            .and_then(|it| it.get(..sample.size as usize));
        pictures.bytes.extend(bytes.ok_or(SHORT)?);
        pictures.frames.push(Frame {
            size: sample.size,
            time: sample.time.try_into().map_err(|_| TABLES)?,
            delay: sample.delay.try_into().map_err(|_| TABLES)?,
            key: sample.key,
        });
    }
    Ok((format, pictures))
}

/// What of a track goes into a new file.
struct Part<'a> {
    track: &'a Track,
    samples: Vec<Sample>,
    /// How long nothing of it is played at first, in seconds
    wait: f64,
    /// The time of the first sample that is played from, and how many seconds from there on are
    from: i64,
    plays: f64,
    /// Where each of its chunks starts, in order
    chunks: Vec<Range<usize>>,
}

/// Samples of a part that lie together in the new file.
struct Chunk {
    part: usize,
    samples: Range<usize>,
    size: u64,
    seconds: f64,
}

impl<'a> Part<'a> {
    /// What of `track` plays in the seconds `span`.
    fn new(track: &'a Track, span: &Range<f64>) -> Self {
        let start = track.time(span.start);
        let end = track.end();
        let end = if track.seconds(end) > span.end {
            track.time(span.end)
        } else {
            end
        };
        let mut samples = if end > start {
            track.between(start, end)
        } else {
            Vec::new()
        };
        if track.kind == Kind::Text {
            // Texts last for long, and not every player hides what lies outside of the part.
            for text in &mut samples {
                let ends = text.time + i64::from(text.length);
                text.time = text.time.max(start);
                text.length = (ends.min(end) - text.time).max(0) as u32;
            }
        }
        let first = samples.iter().take(32).map(Sample::shown).min();
        let from = first.unwrap_or(start).max(start);
        let units = f64::from(track.units);
        Self {
            track,
            samples,
            wait: (from - start) as f64 / units,
            from,
            plays: (end - from).max(0) as f64 / units,
            chunks: Vec::new(),
        }
    }

    /// How long each sample lasts in the new file, and for how many that is so
    fn lengths(&self) -> impl Iterator<Item = (u32, u32)> {
        let next = self.samples.iter().skip(1).map(Some);
        let pairs = self.samples.iter().zip(next.chain([None]));
        pairs.map(|(it, next)| {
            let length = next.map_or(it.length, |next| (next.time - it.time) as u32);
            (it.count, length / it.count)
        })
    }

    /// The box `trak` of the new file, whose media starts at `media`, with `places` telling where in
    /// it the chunks are. Its chapters are named by the tracks `others`.
    fn describe(&self, places: &[u64], media: u64, others: &[u32]) -> Vec<u8> {
        let track = self.track;
        let units = |seconds: f64| (seconds * f64::from(UNITS)).ceil() as u64;
        let (wait, plays) = (units(self.wait), units(self.plays));
        let header = full(
            b"tkhd",
            1,
            track.flags,
            &[
                &[0; 16],
                &track.id.to_be_bytes(),
                &[0; 4],
                &(wait + plays).to_be_bytes(),
                &track.looks,
            ],
        );

        let speed = [0, 1, 0, 0];
        let first = self.samples.first().map_or(0, |it| it.time);
        let mut edits = Vec::new();
        if wait > 0 {
            edits.push([&wait.to_be_bytes()[..], &(-1i64).to_be_bytes(), &speed].concat());
        }
        let from = (self.from - first).to_be_bytes();
        edits.push([&plays.to_be_bytes()[..], &from, &speed].concat());
        let count = (edits.len() as u32).to_be_bytes();
        let edits = boxed(b"edts", &[&full(b"elst", 1, 0, &[&count, &edits.concat()])]);

        let named = track.chapters.iter().filter(|id| others.contains(id));
        let named: Vec<u8> = named.flat_map(|id| id.to_be_bytes()).collect();
        let named = match &named[..] {
            [] => Vec::new(),
            named => boxed(b"tref", &[&boxed(b"chap", &[named])]),
        };

        let length: u64 = self
            .lengths()
            .map(|(count, length)| u64::from(count) * u64::from(length))
            .sum();
        let about = full(
            b"mdhd",
            1,
            0,
            &[
                &[0; 16],
                &track.units.to_be_bytes(),
                &length.to_be_bytes(),
                &track.language,
                &[0; 2],
            ],
        );
        let here = full(b"url ", 0, 1, &[]);
        let here = full(b"dref", 0, 0, &[&1u32.to_be_bytes(), &here]);
        let info = boxed(
            b"minf",
            &[
                &track.header,
                &boxed(b"dinf", &[&here]),
                &self.tables(places, media),
            ],
        );
        let content = boxed(b"mdia", &[&about, &track.handler, &info]);
        boxed(b"trak", &[&header, &edits, &named, &content, &track.names])
    }

    fn tables(&self, places: &[u64], media: u64) -> Vec<u8> {
        let samples = &self.samples;
        let mut tables = vec![boxed(b"stsd", &[&self.track.formats])];
        tables.push(table(b"stts", 2, &counted(self.lengths())));
        if samples.iter().any(|it| it.delay != 0) {
            let delays = samples.iter().map(|it| (it.count, it.delay as u32));
            let version = u8::from(samples.iter().any(|it| it.delay < 0));
            let mut delays = table(b"ctts", 2, &counted(delays));
            delays[8] = version;
            tables.push(delays);
        }
        if samples.iter().any(|it| !it.key) {
            let keys = (1..).zip(samples).filter(|(_, it)| it.key);
            let keys: Vec<u32> = keys.map(|(number, _)| number).collect();
            tables.push(table(b"stss", 1, &keys));
        }

        // Which chunk has how many samples, where that changes
        let mut spans: Vec<u32> = Vec::new();
        for (number, chunk) in (1..).zip(&self.chunks) {
            let samples = &samples[chunk.clone()];
            let count = samples.iter().map(|it| it.count).sum();
            let shape = [count, samples[0].format];
            if !spans.ends_with(&shape) || spans.is_empty() {
                spans.extend([number, shape[0], shape[1]]);
            }
        }
        tables.push(table(b"stsc", 3, &spans));

        let total: u32 = samples.iter().map(|it| it.count).sum();
        let total = total.to_be_bytes();
        tables.push(if samples.iter().any(|it| it.count > 1) {
            let same = samples[0].size / samples[0].count;
            full(b"stsz", 0, 0, &[&same.to_be_bytes(), &total])
        } else {
            let sizes = samples.iter().flat_map(|it| it.size.to_be_bytes());
            let sizes: Vec<u8> = sizes.collect();
            full(b"stsz", 0, 0, &[&[0; 4], &total, &sizes])
        });

        let count = (places.len() as u32).to_be_bytes();
        let places = places
            .iter()
            .flat_map(|place| (media + place).to_be_bytes());
        let places: Vec<u8> = places.collect();
        tables.push(full(b"co64", 0, 0, &[&count, &places]));
        boxed(b"stbl", &[&tables.concat()])
    }
}

/// `values` with the same ones in a row counted: how many, then which.
fn counted(values: impl Iterator<Item = (u32, u32)>) -> Vec<u32> {
    let mut runs = Vec::new();
    for (more, value) in values {
        match runs[..] {
            [.., ref mut count, last] if last == value => *count += more,
            _ => runs.extend([more, value]),
        }
    }
    runs
}

/// Where the bytes of `samples` are in their file, with those that follow each other joined.
fn runs(samples: &[Sample]) -> Vec<Range<u64>> {
    let mut runs: Vec<Range<u64>> = Vec::new();
    for sample in samples {
        let end = sample.at + u64::from(sample.size);
        match runs.last_mut() {
            Some(run) if run.end == sample.at => run.end = end,
            _ => runs.push(sample.at..end),
        }
    }
    runs
}

/// Splits `parts` into chunks, in the order they play in, so that a player finds what belongs
/// together close by.
fn chunks(parts: &mut [Part]) -> Vec<Chunk> {
    let mut chunks = Vec::new();
    for (number, part) in parts.iter_mut().enumerate() {
        let units = f64::from(part.track.units);
        let mut from = 0;
        while let Some(first) = part.samples.get(from) {
            let near = |it: &&Sample| {
                it.format == first.format && ((it.time - first.time) as f64) < TOGETHER * units
            };
            let count = part.samples[from..].iter().take_while(near).count();
            let samples = from..from + count;
            part.chunks.push(samples.clone());
            chunks.push(Chunk {
                part: number,
                size: part.samples[samples.clone()]
                    .iter()
                    .map(|it| u64::from(it.size))
                    .sum(),
                samples,
                seconds: part.track.seconds(first.time),
            });
            from += count;
        }
    }
    chunks.sort_by(|one, other| one.seconds.total_cmp(&other.seconds));
    chunks
}

/// The box `moov` of a file with `parts`, whose media starts at `media`.
fn describe(parts: &[Part], chunks: &[Chunk], made: [u64; 2], names: &[u8], media: u64) -> Vec<u8> {
    let mut places = vec![Vec::new(); parts.len()];
    let mut at = 0;
    for chunk in chunks {
        places[chunk.part].push(at);
        at += chunk.size;
    }
    let ids: Vec<u32> = parts.iter().map(|part| part.track.id).collect();
    let tracks = parts.iter().zip(&places);
    let tracks: Vec<Vec<u8>> = tracks
        .map(|(part, places)| part.describe(places, media, &ids))
        .collect();
    let length = parts.iter().map(|part| part.wait + part.plays);
    let length = (length.fold(0., f64::max) * f64::from(UNITS)).ceil() as u64;
    // Not turned and not scaled
    let matrix = [1u32 << 16, 0, 0, 0, 1 << 16, 0, 0, 0, 1 << 30];
    let next = ids.iter().max().map_or(1, |id| id.saturating_add(1));
    let header = full(
        b"mvhd",
        1,
        0,
        &[
            &made.map(u64::to_be_bytes).concat(),
            &UNITS.to_be_bytes(),
            &length.to_be_bytes(),
            // At normal speed and full volume
            &[0, 1, 0, 0, 1, 0],
            &[0; 10],
            &matrix.map(u32::to_be_bytes).concat(),
            &[0; 24],
            &next.to_be_bytes(),
        ],
    );
    boxed(b"moov", &[&header, &tracks.concat(), names])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::tests::{data, made, withstands};

    fn read(file: &[u8]) -> Movie {
        Movie::read(&mut Cursor::new(file)).unwrap()
    }

    /// The samples of the track `number` as they are in `file`, with when each is shown.
    fn shown(file: &[u8], number: usize) -> Vec<(i64, &[u8])> {
        let track = &read(file).tracks[number];
        let samples = track.samples.iter().map(|it| {
            let bytes = &file[it.at as usize..][..it.size as usize];
            let millis = track.seconds(it.shown()) * 1000.;
            (millis.round() as i64, bytes)
        });
        samples.collect()
    }

    /// `samples` as they are when their file starts at `from` and ends at `to`.
    fn moved<'a>(samples: &[(i64, &'a [u8])], from: i64, to: i64) -> Vec<(i64, &'a [u8])> {
        let kept = samples.iter().filter(|it| (from..to).contains(&it.0));
        kept.map(|(time, bytes)| (time - from, *bytes)).collect()
    }

    #[test]
    fn a_film_says_what_it_holds() {
        for name in ["film.mp4", "film_pieces.mp4"] {
            let about = read(&data(name)).about();
            assert!((3.99..4.25).contains(&about.seconds), "{}", about.seconds);
            assert!(about.pictures);
            let languages = about.sounds.iter().map(|it| it.language.as_deref());
            assert!(languages.eq([Some("eng"), Some("deu")]));
            assert!(about.sounds.iter().all(|it| it.channels == 1));
        }
        let song = read(&data("song.m4a")).about();
        assert!(!song.pictures && song.sounds.len() == 1);
    }

    #[test]
    fn a_part_starts_with_a_whole_picture() {
        let film = data("film.mp4");
        assert_eq!(read(&film).start(Keep::All, 2.7), 2.);
        assert_eq!(read(&film).start(Keep::Sound(0), 2.7), 2.7);
        assert_eq!(read(&film).starts(), [0., 1., 2., 3.]);

        let part = made(&film, Keep::All, Some(2.7..3.5)).unwrap();
        let movie = read(&part);
        assert_eq!(movie.about().seconds, 1.5);
        assert_eq!(movie.about().sounds, read(&film).about().sounds);
        assert!(movie.tracks[0].samples[0].key);
        let pictures = shown(&part, 0);
        let pictures: Vec<_> = pictures.into_iter().filter(|it| it.0 < 1500).collect();
        assert_eq!(pictures, moved(&shown(&film, 0), 2000, 3500));
        assert_eq!(pictures.len(), 15);
        // The sound starts at the same moment, with the frame before it.
        for sound in [1, 2] {
            let (whole, part) = (shown(&film, sound), shown(&part, sound));
            let first = whole.iter().position(|it| it.1 == part[0].1).unwrap();
            let same = whole[first..].iter().zip(&part);
            assert!(same.clone().all(|(one, other)| one.1 == other.1));
            assert!(
                same.clone()
                    .all(|(one, other)| (one.0 - other.0 - 2000).abs() <= 1)
            );
            assert!((-47..=-23).contains(&part[0].0));
        }
    }

    #[test]
    fn chapters_are_cut_with_the_film() {
        let film = data("film.mp4");
        let named = |file: &[u8], number: usize| {
            let names = shown(file, number).into_iter();
            let names = names.map(|(time, name)| {
                let length = usize::from(u16::from_be_bytes([name[0], name[1]]));
                (
                    time,
                    String::from_utf8_lossy(&name[2..][..length]).into_owned(),
                )
            });
            names.collect::<Vec<_>>()
        };
        let part = made(&film, Keep::All, Some(1. ..3.)).unwrap();
        assert_eq!(read(&part).tracks[0].chapters, [read(&part).tracks[3].id]);
        let names = [(0, "Opening".to_owned()), (500, "Middle".to_owned())];
        assert_eq!(named(&part, 3), names);
    }

    #[test]
    fn a_sound_comes_out_as_it_is() {
        let film = data("film.mp4");
        let sound = made(&film, Keep::Sound(1), None).unwrap();
        assert_eq!(read(&sound).ending(Keep::All), "m4a");
        assert_eq!(shown(&sound, 0), shown(&film, 2));
        let about = read(&sound).about();
        assert_eq!(about.sounds[0].language.as_deref(), Some("deu"));
        assert!(!about.pictures && (about.seconds - 4.).abs() < 0.03);
        // What the film is called stays with it.
        assert!(sound.windows(13).any(|it| it == b"Example Video"));

        let part = made(&film, Keep::Sound(1), Some(1.234..2.5)).unwrap();
        assert!((read(&part).about().seconds - 1.266).abs() < 0.001);
        assert!(shown(&part, 0)[1].0 <= 0 && shown(&part, 0)[2].0 > 0);
    }

    #[test]
    fn a_silent_film_has_no_sound() {
        let film = data("film.mp4");
        let silent = made(&film, Keep::Silent, None).unwrap();
        assert_eq!(shown(&silent, 0), shown(&film, 0));
        assert_eq!(read(&silent).about().sounds, []);
        assert!(matches!(
            made(&silent, Keep::Sound(0), None),
            Err(Error::Nothing)
        ));
    }

    #[test]
    fn a_film_in_pieces_is_put_together() {
        let (film, pieces) = (data("film.mp4"), data("film_pieces.mp4"));
        let whole = made(&pieces, Keep::Silent, None).unwrap();
        let bytes = |file: &[u8]| -> Vec<Vec<u8>> {
            let samples = shown(file, 0).into_iter();
            samples.map(|it| it.1.to_vec()).collect()
        };
        assert_eq!(bytes(&whole), bytes(&film));
        let keys = |file: &[u8]| -> Vec<bool> {
            let samples = read(file).tracks.swap_remove(0).samples;
            samples.iter().map(|it| it.key).collect()
        };
        assert_eq!(keys(&whole), keys(&film));
    }

    #[test]
    fn dolby_sound_says_how_many_channels_it_has() {
        let format = |kind, about: &[u8]| [vec![0; 28], boxed(kind, &[about])].concat();
        // Three in front, two behind, and the bass
        assert_eq!(dolby(&format(b"dac3", &[0x10, 0x3d, 0xe0])), Some(6));
        assert_eq!(dolby(&format(b"dec3", &[0x0e, 0, 0x20, 0x0f, 0])), Some(6));
        assert_eq!(dolby(&format(b"dac3", &[0x10, 0x11, 0x40])), Some(2));
        assert_eq!(dolby(&format(b"esds", &[0; 4])), None);
    }

    #[test]
    fn damaged_files_do_no_harm() {
        withstands(&data("film.mp4"));
        withstands(&data("film_pieces.mp4"));
        withstands(&data("song.m4a"));
    }
}
