//! MP3 files: frames of ISO/IEC 11172-3 and 13818-3 with an ID3 tag before them, and the frame of
//! Xing and LAME that says how long it is and what of it isn't heard.

use std::io::{Read, Seek, SeekFrom, Write};

use super::{About, Ahead, Error, Make, Result, Sound, Work, copy};

/// What every decoder adds before the sound
const DECODER: u64 = 529;
/// What the 12 bits of LAME can leave out at the start and the end
const HIDDEN: u64 = 4095;
/// The kbit/s by the number in the header, of MPEG-1 and of the versions after it
const RATES: [[u32; 14]; 2] = [
    [
        32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
    ],
    [8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160],
];

/// What the four bytes at the start of a frame say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Header {
    bytes: [u8; 4],
    /// Whether it is MPEG-1, rather than 2 or 2.5
    first: bool,
    /// How many samples a second it has
    rate: u32,
    mono: bool,
    /// How many bytes the frame has with these
    size: u32,
}

impl Header {
    fn read(bytes: [u8; 4]) -> Option<Self> {
        let [sync, version, shape, mode] = bytes;
        // Synchronized, and of layer III
        if sync != 0xff || version & 0xe6 != 0xe2 {
            return None;
        }
        let halved = match version >> 3 & 3 {
            3 => 0,
            2 => 1,
            0 => 2,
            _ => return None,
        };
        let first = halved == 0;
        let rate = *[44_100, 48_000, 32_000].get(usize::from(shape >> 2 & 3))? >> halved;
        let speed = usize::from(shape >> 4).checked_sub(1)?;
        let speed = *RATES[usize::from(!first)].get(speed)? * 1000;
        let bytes_each = if first { 144 } else { 72 };
        Some(Self {
            bytes,
            first,
            rate,
            mono: mode >> 6 == 3,
            size: bytes_each * speed / rate + u32::from(shape >> 1 & 1),
        })
    }

    /// Whether a frame with `other` can follow one with this in the same song
    fn goes_with(&self, other: &Self) -> bool {
        (self.first, self.rate) == (other.first, other.rate)
    }

    /// How many samples it holds
    fn samples(&self) -> u64 {
        if self.first { 1152 } else { 576 }
    }

    /// Where its sound starts, after its header, its checksum, and how to read it
    fn head(&self) -> usize {
        let checked = if self.bytes[1] & 1 == 0 { 2 } else { 0 };
        4 + checked + self.side()
    }

    fn side(&self) -> usize {
        match (self.first, self.mono) {
            (true, false) => 32,
            (true, true) | (false, false) => 17,
            (false, true) => 9,
        }
    }
}

struct Frame {
    at: u64,
    size: u32,
    /// How many bytes of the frames before it it uses
    borrows: u16,
    /// How many bytes it has for sound
    sound: u16,
}

pub(super) struct Song {
    /// The tag before the sound
    tag: Vec<u8>,
    /// The tag after it, which is a short one of ID3v1
    end: Vec<u8>,
    header: Header,
    frames: Vec<Frame>,
    /// The samples at its start and its end that aren't heard, if it says so
    hidden: Option<(u64, u64)>,
    /// What LAME says of itself, and of how loud the song is
    encoder: [u8; 9],
    loudness: [u8; 8],
    /// Whether all frames have the same size
    steady: bool,
}

/// How long the ID3v2 tag at `start` is, or 0.
fn tag_size(start: &[u8]) -> u64 {
    match start {
        [b'I', b'D', b'3', version, _, flags, a, b, c, d, ..] if *version < 0xff => {
            let size = [a, b, c, d].into_iter();
            let size = size.fold(0, |size, byte| size << 7 | u64::from(byte & 0x7f));
            // Some have a copy of their start at their end.
            size + if flags & 0x10 != 0 { 20 } else { 10 }
        }
        _ => 0,
    }
}

/// Whether a file that starts with `start` is one of these.
pub(super) fn is(start: &[u8]) -> bool {
    let header = start.first_chunk().copied().and_then(Header::read);
    start.starts_with(b"ID3") || header.is_some()
}

impl Song {
    pub fn read(file: &mut (impl Read + Seek)) -> Result<Self> {
        let whole = file.seek(SeekFrom::End(0))?;
        file.seek(SeekFrom::Start(0))?;
        let mut tag = Vec::new();
        // Some have more than one.
        loop {
            let from = tag.len();
            file.by_ref().take(10).read_to_end(&mut tag)?;
            let size = tag_size(&tag[from..]);
            if size == 0 {
                tag.truncate(from);
                break;
            }
            if from as u64 + size > whole {
                return Err(Error::Broken("it ends too early"));
            }
            let rest = size - (tag.len() - from) as u64;
            file.by_ref().take(rest).read_to_end(&mut tag)?;
        }

        let at = tag.len() as u64;
        file.seek(SeekFrom::Start(at))?;
        let mut input = Ahead::new(&mut *file, at);
        let mut song: Option<Self> = None;
        while let Some(header) = next(&mut input, song.as_ref().map(|it| it.header))? {
            let (at, bytes) = (input.at, input.see(header.size as usize)?);
            match &mut song {
                Some(song) => song.add(header, at, bytes),
                None => {
                    let mut first = Self {
                        tag: std::mem::take(&mut tag),
                        end: Vec::new(),
                        header,
                        frames: Vec::new(),
                        hidden: None,
                        encoder: *b"LAME     ",
                        loudness: [0; 8],
                        steady: true,
                    };
                    if !first.is_about(bytes) {
                        first.add(header, at, bytes);
                    }
                    song = Some(first);
                }
            }
            input.skip(header.size as usize);
        }
        let mut song = song
            .filter(|song| !song.frames.is_empty())
            .ok_or(Error::Unsupported("this kind of file"))?;

        if whole >= 128 {
            file.seek(SeekFrom::Start(whole - 128))?;
            file.read_to_end(&mut song.end)?;
            if !song.end.starts_with(b"TAG") {
                song.end.clear();
            }
        }
        Ok(song)
    }

    fn add(&mut self, header: Header, at: u64, bytes: &[u8]) {
        let side = header.head() - header.side();
        let borrows = match bytes.get(side..side + 2) {
            Some([high, low]) if header.first => u16::from(*high) << 1 | u16::from(low >> 7),
            Some([high, _]) => u16::from(*high),
            _ => 0,
        };
        let size = |header: Header| header.size - u32::from(header.bytes[2] >> 1 & 1);
        self.steady &= size(header) == size(self.header);
        self.frames.push(Frame {
            at,
            size: header.size,
            borrows,
            sound: bytes.len().saturating_sub(header.head()) as u16,
        });
    }

    /// Whether the frame `bytes` has no sound but says how long the song is, and if so, reads what
    /// else it says.
    fn is_about(&mut self, bytes: &[u8]) -> bool {
        let at = 4 + self.header.side();
        if bytes.get(4 + 32..4 + 36) == Some(b"VBRI") {
            return true;
        }
        let Some((b"Xing" | b"Info", about)) =
            bytes.get(at..).and_then(|it| it.split_at_checked(4))
        else {
            return false;
        };
        let flags = about.get(3).copied().unwrap_or(0);
        let parts = [(1, 4), (2, 4), (4, 100), (8, 4)];
        let parts = parts.into_iter().filter(|(flag, _)| flags & flag != 0);
        let lame = 4 + parts.map(|(_, size)| size).sum::<usize>();
        let Some(lame) = about.get(lame..lame + 24) else {
            return true;
        };
        if lame.starts_with(b"LAME") || lame.starts_with(b"Lav") {
            let [high, middle, low] = [lame[21], lame[22], lame[23]].map(u64::from);
            self.hidden = Some((high << 4 | middle >> 4, (middle & 15) << 8 | low));
            self.encoder.copy_from_slice(&lame[..9]);
            self.loudness.copy_from_slice(&lame[11..19]);
        }
        true
    }

    /// The samples of its frames that are heard
    fn heard(&self) -> (u64, u64) {
        let all = self.frames.len() as u64 * self.header.samples();
        match self.hidden {
            Some((start, end)) => {
                let start = (start + DECODER).min(all);
                (start, (all + DECODER).saturating_sub(end).clamp(start, all))
            }
            None => (0, all),
        }
    }

    pub fn about(&self) -> About {
        let (start, end) = self.heard();
        About {
            seconds: (end - start) as f64 / f64::from(self.header.rate),
            pictures: false,
            sounds: vec![Sound {
                channels: if self.header.mono { 1 } else { 2 },
                ..Sound::default()
            }],
        }
    }

    pub fn make(
        &self,
        file: &mut (impl Read + Seek),
        make: &Make,
        out: &mut impl Write,
        work: &Work,
    ) -> Result<()> {
        let each = self.header.samples();
        let (heard, last) = self.heard();
        let place = |seconds: f64| {
            let samples = (seconds * f64::from(self.header.rate)).round() as u64;
            heard.saturating_add(samples).min(last)
        };
        let (start, end) = match &make.part {
            Some(part) => (place(part.start), place(part.end)),
            None => (heard, last),
        };
        if end <= start {
            return Err(Error::Nothing);
        }

        // Where a song starts can be said to the sample, but only with what the decoder adds.
        let from = self.needed(start);
        let skipped = start - from as u64 * each;
        let until = end.div_ceil(each);
        let frames = &self.frames[from..until as usize];
        let ends = until * each + DECODER - end;
        let hidden = (skipped >= DECODER).then(|| (skipped - DECODER, ends.min(HIDDEN)));

        match &make.part {
            Some(_) => out.write_all(&untimed(&self.tag))?,
            None => out.write_all(&self.tag)?,
        }
        out.write_all(&self.describe(frames, hidden))?;
        let size: u64 = frames.iter().map(|frame| u64::from(frame.size)).sum();
        let (mut done, mut buffer) = (0, Vec::new());
        // Frames follow each other, but for what other programs left between them.
        let joined = |one: &Frame, other: &Frame| one.at + u64::from(one.size) == other.at;
        for run in frames.chunk_by(joined) {
            file.seek(SeekFrom::Start(run[0].at))?;
            for some in run.chunks(1000) {
                work.did(done, size)?;
                let size = some.iter().map(|frame| u64::from(frame.size)).sum();
                copy(file, out, size, &mut buffer)?;
                done += size;
            }
        }
        out.write_all(&self.end)?;
        Ok(())
    }

    /// The first frame it takes to hear the sample `start` as it was: that before its own, and those
    /// it uses bytes of, as far as they can be hidden.
    fn needed(&self, start: u64) -> usize {
        let each = self.header.samples();
        let hides = |from: usize| start - from as u64 * each <= HIDDEN + DECODER;
        let mut from = ((start / each) as usize).saturating_sub(1);
        let mut borrowed = usize::from(self.frames[from].borrows);
        while from > 0
            && hides(from - 1)
            && (borrowed > 0 || start - (from as u64 * each) < DECODER)
        {
            from -= 1;
            borrowed = borrowed.saturating_sub(self.frames[from].sound.into());
        }
        from
    }

    /// The frame before `frames` that says how long they are, and what of them isn't heard.
    fn describe(&self, frames: &[Frame], hidden: Option<(u64, u64)>) -> Vec<u8> {
        const TABLE: usize = 100;
        let needed = 4 + self.header.side() + 20 + TABLE + 36;
        // Without a checksum, and as small as it can be
        let mut head = self.header.bytes;
        head[1] |= 1;
        let sizes = (1..15).filter_map(|speed| {
            head[2] = speed << 4 | head[2] & 0b1100;
            Header::read(head)
        });
        let header = { sizes }.find(|header| header.size as usize >= needed);
        let Some(header) = header else {
            return Vec::new();
        };

        let sound: u64 = frames.iter().map(|frame| u64::from(frame.size)).sum();
        let size = sound + u64::from(header.size);
        let mut frame = header.bytes.to_vec();
        frame.resize(4 + header.side(), 0);
        frame.extend(if self.steady { b"Info" } else { b"Xing" });
        frame.extend([0, 0, 0, 0b1111]);
        frame.extend((frames.len() as u32).to_be_bytes());
        frame.extend((size as u32).to_be_bytes());
        // How far into the file each hundredth of the song is, in 256ths
        let (mut at, mut next) = (u64::from(header.size), 0);
        for percent in 0..TABLE {
            let until = percent * frames.len() / TABLE;
            at += { &frames[next..until] }
                .iter()
                .map(|it| u64::from(it.size))
                .sum::<u64>();
            next = until;
            frame.push((at * 256 / size).min(255) as u8);
        }
        // How good it is, which isn't known
        frame.extend([0; 4]);
        if let Some((start, end)) = hidden {
            frame.extend(self.encoder);
            // The version of this, with a steady or an unknown changing speed, and no lowpass named
            frame.extend([if self.steady { 1 } else { 0 }, 0]);
            frame.extend(self.loudness);
            frame.extend([0, 0]);
            frame.extend([
                (start >> 4) as u8,
                (start << 4) as u8 | (end >> 8) as u8,
                end as u8,
            ]);
            frame.extend([0; 4]);
            frame.extend((size as u32).to_be_bytes());
            frame.extend([0; 2]);
            let sum = checksum(&frame);
            frame.extend(sum.to_be_bytes());
        }
        frame.resize(header.size as usize, 0);
        frame
    }
}

/// Goes to the next frame in `input` that can follow `like`.
fn next(input: &mut Ahead<impl Read>, like: Option<Header>) -> Result<Option<Header>> {
    let mut follows = like.is_some();
    while let Some(head) = input.see(4)?.first_chunk() {
        let fits = |header: &Header| like.is_none_or(|like| like.goes_with(header));
        if let Some(header) = Header::read(*head).filter(fits) {
            let size = header.size as usize;
            let bytes = input.see(size + 4)?;
            if bytes.len() < size {
                return Ok(None);
            }
            // Other bytes can look like a header, but not twice.
            let next = bytes[size..].first_chunk().copied().map(Header::read);
            if follows || next.is_none_or(|next| next.is_some_and(|it| it.goes_with(&header))) {
                return Ok(Some(header));
            }
        }
        follows = false;
        input.skip(1);
    }
    Ok(None)
}

/// The ID3v2 tag `tag` without what is only true for the whole song: its length and its chapters.
fn untimed(tag: &[u8]) -> Vec<u8> {
    const TIMED: [&[u8]; 9] = [
        b"TLEN", b"CHAP", b"CTOC", b"MLLT", b"ASPI", b"ETCO", b"SYTC", b"SYLT", b"SEEK",
    ];
    let whole = || tag.to_vec();
    // In others the frames are stored in other ways.
    let size = match tag {
        [_, _, _, 3 | 4, _, 0, ..] => tag_size(tag) as usize,
        _ => return whole(),
    };
    let digit = if tag[3] == 4 { 7 } else { 8 };
    let mut kept = tag[..10].to_vec();
    let mut rest = &tag[10..size];
    while let [first, _, _, _, length @ .., _, _] = rest.get(..10).unwrap_or_default()
        && *first != 0
    {
        let length = length
            .iter()
            .fold(0, |size, byte| size << digit | usize::from(*byte));
        let Some((frame, after)) = rest.split_at_checked(10 + length) else {
            return whole();
        };
        if !TIMED.contains(&&frame[..4]) {
            kept.extend(frame);
        }
        rest = after;
    }
    // What was left out is filled up, so the size stays right.
    kept.resize(size, 0);
    kept.extend(&tag[size..]);
    kept
}

/// The CRC-16 with which LAME ends its frame
fn checksum(bytes: &[u8]) -> u16 {
    bytes.iter().fold(0, |sum, byte| {
        (0..8).fold(sum ^ u16::from(*byte), |sum, _| match sum & 1 {
            1 => sum >> 1 ^ 0xa001,
            _ => sum >> 1,
        })
    })
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;
    use crate::media::{
        Keep,
        tests::{data, made, withstands},
    };

    fn read(file: &[u8]) -> Song {
        Song::read(&mut Cursor::new(file)).unwrap()
    }

    fn frames(file: &[u8]) -> Vec<Vec<u8>> {
        let frames = read(file).frames.into_iter();
        let bytes = frames.map(|it| file[it.at as usize..][..it.size as usize].to_vec());
        bytes.collect()
    }

    #[test]
    fn a_part_is_as_long_as_it_should_be() {
        let song = data("song.mp3");
        let whole = read(&song);
        assert!(whole.hidden.is_some());
        assert_eq!(whole.about().sounds.len(), 1);
        let seconds = whole.about().seconds;
        assert!((1.9..2.1).contains(&seconds), "{seconds}");

        let part = made(&song, Keep::All, Some(0.7..1.25)).unwrap();
        assert!((read(&part).about().seconds - 0.55).abs() < 0.0001);
        let (all, some) = (frames(&song), frames(&part));
        // It starts with frames that are only there for the first one that is heard.
        let each = whole.header.samples() as f64 / f64::from(whole.header.rate);
        let mut starts = (0..all.len()).filter(|from| (0.5..0.7).contains(&(*from as f64 * each)));
        assert!(starts.any(|from| all[from..].starts_with(&some)));
        // The cover and the title stay.
        assert!(part.starts_with(&untimed(&whole.tag)));

        let again = made(&song, Keep::Sound(0), None).unwrap();
        assert_eq!(frames(&again), all);
        assert_eq!(read(&again).hidden, whole.hidden);
        assert_eq!(read(&again).tag, whole.tag);
    }

    #[test]
    fn what_is_no_sound_is_left_out() {
        let song = data("song.mp3");
        let second = read(&song).frames[1].at as usize;
        let end = [&b"TAG"[..], &[b'x'; 125]].concat();
        let junk = [
            &song[..second],
            &[0xff, 0xfb, 0, 0xff],
            &song[second..],
            &end,
        ]
        .concat();
        assert_eq!(frames(&junk), frames(&song));
        let part = made(&junk, Keep::All, Some(0. ..1.)).unwrap();
        assert!(part.ends_with(&end));
    }

    #[test]
    fn a_part_does_not_say_how_long_the_whole_is() {
        let frame = |kind: &[u8], text: &[u8]| {
            let size = (text.len() as u32).to_be_bytes();
            [kind, &size, &[0, 0], text].concat()
        };
        let title = frame(b"TIT2", b"\0Example Song");
        let length = frame(b"TLEN", b"\x00200000");
        let size = title.len() + length.len() + 20;
        let head = [b"ID3\x03\0\0\0\0\0", &[size as u8][..]].concat();
        let tag = [&head[..], &length, &title, &[0; 20]].concat();
        let kept = untimed(&tag);
        assert_eq!(kept.len(), tag.len());
        assert_eq!(kept, [&head[..], &title, &[0; 37]].concat());
        // One that can't be read is left as it is.
        let odd = [&head[..], &title[..title.len() - 1], &[0xff; 38]].concat();
        assert_eq!(untimed(&odd), odd);
    }

    #[test]
    fn damaged_files_do_no_harm() {
        withstands(&data("song.mp3"));
    }
}
