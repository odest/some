//! Reads the parts of YouTube's HLS streams: H.264 in MPEG-TS (ISO/IEC 13818-1), VP9 in pieces of an
//! MP4 file, and bare AAC with its headers (ADTS, ISO/IEC 13818-7) after an ID3 tag that says when it
//! plays.

use crate::mp4::{Chunk, FRAME, Format, Frame};
use crate::{Error, Result, media};

/// The size of an MPEG-TS packet
const PACKET: usize = 188;
/// Times in MPEG-TS have 33 bits, which is a day and some hours.
const CLOCK: u64 = 1 << 33;

/// `stamp` on a clock that doesn't start again, being the closest to `near`.
fn unwrapped(stamp: u64, near: u64) -> u64 {
    let ahead = stamp.wrapping_sub(near) % CLOCK;
    if ahead < CLOCK / 2 || near + ahead < CLOCK {
        near + ahead
    } else {
        near + ahead - CLOCK
    }
}

/// The pictures of a stream, from one part to the next.
pub(crate) struct Pictures {
    width: u16,
    height: u16,
    /// Known from the first part with pictures on
    pub format: Option<Format>,
    /// How the MP4 file starts whose pieces the parts are
    start: Vec<u8>,
    /// When the last picture was decoded
    last: Option<u64>,
}

impl Pictures {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width: width as u16,
            height: height as u16,
            format: None,
            start: Vec::new(),
            last: None,
        }
    }

    /// The pictures in `part`.
    pub fn read(&mut self, part: &[u8]) -> Result<Chunk> {
        let mut chunk = Chunk::default();
        if part.get(4..8) == Some(b"ftyp") {
            self.start = part.to_vec();
            return Ok(chunk);
        }
        if !self.start.is_empty() {
            return self.read_piece(part);
        }
        for picture in packed(part)? {
            self.add(&picture, &mut chunk)?;
        }
        Ok(chunk)
    }

    /// The pictures in `piece` of an MP4 file.
    fn read_piece(&mut self, piece: &[u8]) -> Result<Chunk> {
        let file = [&self.start, piece].concat();
        let read = media::pictures(&file);
        let (format, chunk) = read.map_err(|error| Error::unreadable(error.to_string()))?;
        if *self.format.get_or_insert_with(|| format.clone()) != format {
            return Err(Error::unreadable("pictures that change on the way"));
        }
        for frame in &chunk.frames {
            if self.last.is_some_and(|last| frame.time <= last) {
                return Err(Error::unreadable("pictures out of order"));
            }
            self.last = Some(frame.time);
        }
        Ok(chunk)
    }

    /// Adds `picture` to `chunk`: its bytes with their times before them.
    fn add(&mut self, picture: &[u8], chunk: &mut Chunk) -> Result<()> {
        let short = || Error::unreadable("a picture without a time");
        let times = picture.get(7).ok_or_else(short)? >> 6;
        let length = usize::from(*picture.get(8).ok_or_else(short)?);
        let stamp = |at: usize| Some(stamp(picture.get(at..at + 5)?));
        let shown = (times & 2 != 0)
            .then(|| stamp(9))
            .flatten()
            .ok_or_else(short)?;
        // Without a time of its own it is decoded when it is shown.
        let decoded = (times == 3).then(|| stamp(14)).flatten().unwrap_or(shown);
        let time = unwrapped(decoded, self.last.unwrap_or(0));
        if self.last.is_some_and(|last| time <= last) {
            return Err(Error::unreadable("pictures out of order"));
        }
        self.last = Some(time);

        let start = chunk.bytes.len();
        let (mut key, mut starts) = (false, 0);
        let (mut sps, mut pps) = (None, None);
        for unit in units(picture.get(9 + length..).ok_or_else(short)?) {
            match unit[0] & 0x1f {
                5 => key = true,
                7 if self.format.is_none() && sps.is_none() => {
                    sps = Some(unit);
                    continue;
                }
                8 if self.format.is_none() && pps.is_none() => {
                    pps = Some(unit);
                    continue;
                }
                // MP4 has them once for the whole file. Others than those stay where they are.
                7 | 8 if self.is_known(unit) => continue,
                // What marks the start of a picture, and what only fills space
                9 => {
                    starts += 1;
                    continue;
                }
                12 => continue,
                _ => {}
            }
            chunk.bytes.extend((unit.len() as u32).to_be_bytes());
            chunk.bytes.extend(unit);
        }
        if starts > 1 {
            return Err(Error::unreadable("pictures without a time"));
        }
        if self.format.is_none() {
            let (Some(sps), Some(pps)) = (sps.filter(|sps| sps.len() > 3), pps) else {
                return Err(Error::unreadable(
                    "pictures that don't say how to read them",
                ));
            };
            self.format = Some(Format::H264 {
                width: self.width,
                height: self.height,
                sps: sps.to_vec(),
                pps: pps.to_vec(),
            });
        }
        chunk.frames.push(Frame {
            size: (chunk.bytes.len() - start) as u32,
            time,
            delay: (shown.wrapping_sub(decoded) % CLOCK) as u32,
            key,
        });
        Ok(())
    }

    /// Whether `unit` is one of the parameter sets the file has already.
    fn is_known(&self, unit: &[u8]) -> bool {
        matches!(&self.format, Some(Format::H264 { sps, pps, .. }) if unit == sps || unit == pps)
    }
}

/// The time in the five bytes of `bytes`, between which some bits are always set.
fn stamp(bytes: &[u8]) -> u64 {
    let part = |at: usize| u64::from(bytes[at]);
    (part(0) >> 1 & 7) << 30 | part(1) << 22 | (part(2) >> 1) << 15 | part(3) << 7 | part(4) >> 1
}

/// The packets of pictures in a transport stream, put together from the packets they are split
/// into.
fn packed(part: &[u8]) -> Result<Vec<Vec<u8>>> {
    let (packets, []) = part.as_chunks::<PACKET>() else {
        return Err(Error::unreadable("a part is cut off"));
    };
    let mut pictures: Vec<Vec<u8>> = Vec::new();
    // Which packets are of the pictures
    let mut id = None;
    for packet in packets {
        if packet[0] != 0x47 {
            return Err(Error::unreadable("a part isn't MPEG-TS"));
        }
        let its_id = u16::from_be_bytes([packet[1] & 0x1f, packet[2]]);
        let (is_start, kind) = (packet[1] & 0x40 != 0, packet[3] >> 4 & 3);
        // What is before the content, if there is content
        let before = match kind {
            1 => 4,
            3 => 5 + usize::from(packet[4]),
            _ => continue,
        };
        let content = packet.get(before..).unwrap_or_default();
        let is_picture =
            content.starts_with(&[0, 0, 1]) && content.get(3).is_some_and(|kind| kind >> 4 == 0xe);
        if is_start && is_picture && id.is_none_or(|id| id == its_id) {
            id = Some(its_id);
            pictures.push(content.to_vec());
        } else if id == Some(its_id)
            && let Some(picture) = pictures.last_mut()
        {
            picture.extend(content);
        }
    }
    Ok(pictures)
}

/// The units of H.264 in `bytes`, which start after each 0, 0, 1.
fn units(bytes: &[u8]) -> Vec<&[u8]> {
    let mut starts = Vec::new();
    let mut at = 0;
    while at + 3 <= bytes.len() {
        // The third byte says how far the next start can be, so most bytes aren't looked at.
        match bytes[at + 2] {
            0 => at += 1,
            1 if bytes[at..].starts_with(&[0, 0, 1]) => {
                starts.push(at + 3);
                at += 3;
            }
            _ => at += 3,
        }
    }
    let ends = starts.iter().skip(1).map(|start| start - 3);
    let ends = ends.chain(std::iter::once(bytes.len()));
    let units = starts.iter().zip(ends).map(|(start, end)| {
        let unit = &bytes[*start..end];
        // A unit never ends in 0, which only fills space.
        let end = unit
            .iter()
            .rposition(|byte| *byte != 0)
            .map_or(0, |at| at + 1);
        &unit[..end]
    });
    units.filter(|unit| !unit.is_empty()).collect()
}

/// The sound of a stream, from one part to the next.
#[derive(Default)]
pub(crate) struct Sound {
    /// Known from the first part on
    pub format: Option<Format>,
    /// When the next frame plays, in samples
    next: u64,
}

impl Sound {
    /// The sound in `part`.
    pub fn read(&mut self, part: &[u8]) -> Result<Chunk> {
        let (starts, mut rest) = tagged(part)?;
        let mut chunk = Chunk::default();
        while !rest.is_empty() {
            let (format, frame, after) = frame(rest)?;
            let format = self.format.get_or_insert(format);
            if chunk.frames.is_empty()
                && let Some(starts) = starts
                && let Format::Aac { rate, .. } = format
            {
                let (rate, units) = (u64::from(*rate), u64::from(crate::mp4::PICTURE_UNITS));
                let starts = unwrapped(starts, self.next * units / rate) * rate / units;
                // Times are rounded. Only what is missing leaves a gap.
                if starts > self.next + u64::from(FRAME) {
                    self.next = starts;
                }
            }
            chunk.bytes.extend(frame);
            chunk.frames.push(Frame {
                size: frame.len() as u32,
                time: self.next,
                delay: 0,
                key: true,
            });
            self.next += u64::from(FRAME);
            rest = after;
        }
        Ok(chunk)
    }
}

/// When the sound in `part` plays, and `part` without the ID3 tag that says so.
fn tagged(part: &[u8]) -> Result<(Option<u64>, &[u8])> {
    const OWNER: &[u8] = b"com.apple.streaming.transportStreamTimestamp\0";
    if !part.starts_with(b"ID3") {
        return Ok((None, part));
    }
    let cut = || Error::unreadable("a part is cut off");
    // Seven bits in each byte
    let size = part.get(6..10).ok_or_else(cut)?;
    let size = size
        .iter()
        .fold(0, |size, byte| size << 7 | usize::from(*byte));
    let (tag, rest) = part.split_at_checked(10 + size).ok_or_else(cut)?;
    let at = tag.windows(OWNER.len()).position(|bytes| bytes == OWNER);
    let stamp = at.and_then(|at| tag.get(at + OWNER.len()..)?.first_chunk::<8>());
    Ok((stamp.map(|stamp| u64::from_be_bytes(*stamp) % CLOCK), rest))
}

/// The first frame of sound in `bytes` without its header, what the header says, and what follows.
fn frame(bytes: &[u8]) -> Result<(Format, &[u8], &[u8])> {
    const RATES: [u32; 13] = [
        96_000, 88_200, 64_000, 48_000, 44_100, 32_000, 24_000, 22_050, 16_000, 12_000, 11_025,
        8_000, 7_350,
    ];
    let broken = || Error::unreadable("sound that isn't AAC");
    let header = bytes.first_chunk::<7>().ok_or_else(broken)?;
    if header[0] != 0xff || header[1] & 0xf6 != 0xf0 {
        return Err(broken());
    }
    let (kind, rate) = ((header[2] >> 6) + 1, header[2] >> 2 & 15);
    let channels = (header[2] & 1) << 2 | header[3] >> 6;
    let size = usize::from(header[3] & 3) << 11
        | usize::from(header[4]) << 3
        | usize::from(header[5]) >> 5;
    // Two more bytes check the rest if this bit isn't set.
    let start = if header[1] & 1 == 1 { 7 } else { 9 };
    let format = Format::Aac {
        config: vec![kind << 3 | rate >> 1, rate << 7 | channels << 3],
        rate: *RATES.get(usize::from(rate)).ok_or_else(broken)?,
        channels: u16::from(channels),
    };
    let (frame, rest) = bytes.split_at_checked(size).ok_or_else(broken)?;
    Ok((format, frame.get(start..).ok_or_else(broken)?, rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(name: &str) -> Vec<u8> {
        std::fs::read(format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    #[test]
    fn pictures_are_taken_out_of_their_packets() {
        let mut pictures = Pictures::new(640, 360);
        let chunk = pictures.read(&read("pictures.ts")).unwrap();
        let times: Vec<(u64, u32)> = chunk.frames.iter().map(|it| (it.time, it.delay)).collect();
        assert_eq!(times.len(), 10);
        // Some are decoded before pictures that are shown sooner.
        assert_eq!(
            &times[..6],
            &[
                (0, 3000),
                (3000, 3000),
                (6000, 3000),
                (9000, 3000),
                (12000, 6000),
                (15000, 0)
            ]
        );
        let keys: Vec<bool> = chunk.frames.iter().map(|it| it.key).collect();
        assert!(keys[0] && !keys[1..].contains(&true));

        // Each unit has its length before it, and nothing is between them.
        let mut rest = &chunk.bytes[..];
        for frame in &chunk.frames {
            let (mut picture, after) = rest.split_at(frame.size as usize);
            while let Some((length, unit)) = picture.split_first_chunk::<4>() {
                let (unit, more) = unit.split_at(u32::from_be_bytes(*length) as usize);
                assert!(matches!(unit[0] & 0x1f, 1 | 5 | 6));
                picture = more;
            }
            rest = after;
        }
        assert!(rest.is_empty());
        let Some(Format::H264 { sps, pps, .. }) = &pictures.format else {
            panic!("no format");
        };
        assert_eq!(
            (sps[0], &sps[1..4], pps[0]),
            (0x67, &[0x4d, 0x40, 0x1e][..], 0x68)
        );

        // The same ones can't come again.
        assert!(pictures.read(&read("pictures.ts")).is_err());
        assert!(pictures.read(b"<html>").is_err());
    }

    #[test]
    fn pictures_come_in_pieces_of_a_file() {
        let file = read("pictures_vp9.mp4");
        let pieces: Vec<usize> = (4..file.len())
            .filter(|at| file[*at..].starts_with(b"moof"))
            .map(|at| at - 4)
            .collect();
        assert_eq!(pieces.len(), 2);
        let mut pictures = Pictures::new(64, 48);
        let start = pictures.read(&file[..pieces[0]]).unwrap();
        assert!(start.frames.is_empty() && pictures.format.is_none());

        let first = pictures.read(&file[pieces[0]..pieces[1]]).unwrap();
        let second = pictures.read(&file[pieces[1]..]).unwrap();
        let Some(Format::Described {
            width,
            height,
            units,
            entry,
        }) = &pictures.format
        else {
            panic!("no format");
        };
        assert_eq!((*width, *height, &entry[4..8]), (64, 48, &b"vp09"[..]));
        let frames: Vec<Frame> = [first.frames, second.frames].concat();
        assert_eq!(frames.len(), 20);
        for (number, frame) in (0..).zip(&frames) {
            assert_eq!(frame.time, number * u64::from(*units) / 10);
            assert_eq!(frame.key, number % 10 == 0);
        }
        let size: u32 = frames[..10].iter().map(|frame| frame.size).sum();
        assert_eq!(first.bytes.len(), size as usize);
        // The same ones can't come again.
        assert!(pictures.read(&file[pieces[1]..]).is_err());
        assert!(pictures.read(b"<html>").is_err());
    }

    #[test]
    fn units_start_after_a_mark() {
        let bytes = [
            0, 0, 0, 1, 9, 0xf0, 0, 0, 1, 1, 2, 0, 0, 3, 1, 0, 0, 0, 1, 5, 0, 1, 0, 0,
        ];
        let expected: [&[u8]; 3] = [&[9, 0xf0], &[1, 2, 0, 0, 3, 1], &[5, 0, 1]];
        assert_eq!(units(&bytes), expected);
        assert!(units(&[0, 0]).is_empty());
    }

    #[test]
    fn sound_starts_when_its_tag_says() {
        let mut sound = Sound::default();
        let part = read("sound.aac");
        let chunk = sound.read(&part).unwrap();
        assert_eq!(chunk.frames.len(), 12);
        // It is the second part of its stream, after 174 frames.
        let first = chunk.frames[0].time;
        assert!(first.abs_diff(174 * 1024) < 5, "{first}");
        assert_eq!(chunk.frames[11].time, first + 11 * 1024);
        let sizes: usize = chunk.frames.iter().map(|frame| frame.size as usize).sum();
        assert_eq!(sizes, chunk.bytes.len());
        assert_eq!(
            sound.format,
            Some(Format::Aac {
                config: vec![0x12, 0x10],
                rate: 44_100,
                channels: 2
            })
        );
        assert!(sound.read(&part[..part.len() - 1]).is_err());
    }

    #[test]
    fn the_clock_goes_on_when_it_starts_again() {
        assert_eq!(unwrapped(5, CLOCK - 5), CLOCK + 5);
        assert_eq!(unwrapped(CLOCK - 5, CLOCK + 5), CLOCK - 5);
        assert_eq!(unwrapped(7, 3 * CLOCK), 3 * CLOCK + 7);
        assert_eq!(unwrapped(5, 90), 5);
    }
}
