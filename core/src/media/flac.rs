//! FLAC files, as in RFC 9639. They are cut between frames, which are about a tenth of a second long:
//! inside of one, its sound would have to be coded anew.

use std::io::{Read, Seek, SeekFrom, Write};

use super::{About, Ahead, Error, Make, Result, Sound, Work, copy};

/// More than a frame of 8 channels with 65535 samples of 32 bits takes
const LONGEST: usize = 65_535 * 8 * 4 + (1 << 16);
/// The longest start of a frame
const HEADER: usize = 16;
/// How long a tag of ID3v1 is, which some programs put at the end
const TAG: u64 = 128;

/// The kinds of blocks before the sound that are used here
const SHAPE: u8 = 0;
const FILLING: u8 = 1;
const PLACES: u8 = 3;
const CUES: u8 = 5;

struct Frame {
    at: u64,
    size: u32,
    /// How many samples there are before it
    time: u64,
    samples: u32,
}

pub(super) struct Song {
    /// The blocks before the sound, with their kinds. The first one describes the sound.
    blocks: Vec<(u8, Vec<u8>)>,
    rate: u32,
    channels: u16,
    frames: Vec<Frame>,
}

/// What the start of a frame says.
struct Header {
    /// Whether the frames differ in length, so that they count samples and not frames
    varies: bool,
    samples: u32,
    /// Where its number is
    counted: std::ops::Range<usize>,
    /// How long it is, with its checksum
    size: usize,
}

pub(super) fn is(start: &[u8]) -> bool {
    start.starts_with(b"fLaC")
}

/// The checksum of the start of a frame
fn short_sum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0, |sum, byte| {
        (0..8).fold(sum ^ byte, |sum: u8, _| {
            sum << 1 ^ if sum >> 7 == 1 { 7 } else { 0 }
        })
    })
}

/// The checksum of a frame, going on from that of what is before `bytes`
fn long_sum(sum: u16, bytes: &[u8]) -> u16 {
    const TABLE: [u16; 256] = {
        let mut table = [0; 256];
        let mut at = 0;
        while at < 256 {
            let mut sum = (at as u16) << 8;
            let mut bit = 0;
            while bit < 8 {
                sum = sum << 1 ^ if sum >> 15 == 1 { 0x8005 } else { 0 };
                bit += 1;
            }
            table[at] = sum;
            at += 1;
        }
        table
    };
    let next = |sum: u16, byte: &u8| sum << 8 ^ TABLE[usize::from((sum >> 8) as u8 ^ byte)];
    bytes.iter().fold(sum, next)
}

/// `number` written as UTF-8 would write it, but up to 36 bits long
fn counted(number: u64) -> Vec<u8> {
    if number < 0x80 {
        return vec![number as u8];
    }
    let more = (1..7)
        .find(|more| number < 1 << (5 * more + 6))
        .unwrap_or(6);
    let rest = (0..more)
        .rev()
        .map(|at| 0x80 | (number >> (6 * at) & 0x3f) as u8);
    let first = (0xff00u16 >> (more + 1)) as u8 | (number >> (6 * more)) as u8;
    [first].into_iter().chain(rest).collect()
}

impl Header {
    /// Reads the start of a frame, if it is one.
    fn read(bytes: &[u8]) -> Option<Self> {
        let [0xff, second @ (0xf8 | 0xf9), third, fourth, ..] = *bytes else {
            return None;
        };
        if fourth & 1 != 0 || third & 15 == 15 {
            return None;
        }
        let first = *bytes.get(4)?;
        let more = match first.leading_ones() as usize {
            0 => 0,
            ones @ 2..=7 => ones - 1,
            _ => return None,
        };
        let mut at = 5 + more;
        let samples = match third >> 4 {
            1 => 192,
            code @ 2..=5 => 576 << (code - 2),
            6 => {
                at += 1;
                u32::from(*bytes.get(at - 1)?) + 1
            }
            7 => {
                at += 2;
                u32::from(u16::from_be_bytes(*bytes.get(at - 2..)?.first_chunk()?)) + 1
            }
            code @ 8.. => 256 << (code - 8),
            _ => return None,
        };
        at += match third & 15 {
            12 => 1,
            13 | 14 => 2,
            _ => 0,
        };
        let sum = *bytes.get(at)?;
        (short_sum(&bytes[..at]) == sum).then_some(Self {
            varies: second & 1 == 1,
            samples,
            counted: 4..5 + more,
            size: at + 1,
        })
    }
}

impl Song {
    pub fn read(file: &mut (impl Read + Seek)) -> Result<Self> {
        let whole = file.seek(SeekFrom::End(0))?;
        let mut end = Vec::new();
        file.seek(SeekFrom::Start(whole.saturating_sub(TAG)))?;
        file.read_to_end(&mut end)?;
        let end = if end.starts_with(b"TAG") {
            whole - TAG
        } else {
            whole
        };
        file.seek(SeekFrom::Start(4))?;
        let mut input = Ahead::new(file.take(end.saturating_sub(4)), 4);
        let short = Error::Broken("it ends too early");
        let mut blocks = Vec::new();
        loop {
            let Some([kind, size @ ..]) = input.see(4)?.first_chunk::<4>().copied() else {
                return Err(short);
            };
            input.skip(4);
            let size = size
                .iter()
                .fold(0, |size, byte| size << 8 | usize::from(*byte));
            let block = input.see(size)?.to_vec();
            if block.len() < size {
                return Err(short);
            }
            input.skip(size);
            blocks.push((kind & 0x7f, block));
            if kind & 0x80 != 0 {
                break;
            }
        }
        let shape = match blocks.first() {
            Some((SHAPE, shape)) if shape.len() == 34 => shape,
            _ => return Err(Error::Broken("its sound isn't described")),
        };
        let rate = u32::from_be_bytes([0, shape[10], shape[11], shape[12]]) >> 4;
        let channels = u16::from(shape[12] >> 1 & 7) + 1;
        let samples = u32::from_be_bytes([shape[14], shape[15], shape[16], shape[17]]);
        let samples = u64::from(shape[13] & 15) << 32 | u64::from(samples);
        if rate == 0 {
            return Err(Error::Broken("its sound isn't described"));
        }
        let mut song = Self {
            rate,
            channels,
            blocks,
            frames: Vec::new(),
        };
        song.find_frames(&mut input)?;
        if song.end() < samples {
            return Err(Error::Broken("some of its sound is missing"));
        }
        Ok(song)
    }

    /// Finds where the frames are. Nothing says how long one is, but its checksum is right only where it
    /// ends.
    fn find_frames(&mut self, input: &mut Ahead<impl Read>) -> Result<()> {
        let mut time = 0;
        let mut size = 1 << 14;
        while let Some(header) = Header::read(input.see(HEADER)?) {
            // The sum of the bytes until `at`, which are of this frame
            let (mut sum, mut at) = (0, 0);
            let ends = loop {
                let bytes = input.see(size)?;
                let last = bytes.len() < size;
                let until = if last { bytes.len() } else { size - HEADER };
                let next = (at.max(header.size)..until).find(|next| {
                    if bytes[*next] != 0xff || Header::read(&bytes[*next..]).is_none() {
                        return false;
                    }
                    sum = long_sum(sum, &bytes[at..*next]);
                    at = *next;
                    // With its own sum at the end it is 0.
                    sum == 0
                });
                match next {
                    Some(next) => break next,
                    None if last && long_sum(sum, &bytes[at..]) == 0 => break bytes.len(),
                    None if last || size > LONGEST => break 0,
                    None => size *= 2,
                }
            };
            if ends == 0 {
                break;
            }
            self.frames.push(Frame {
                at: input.at,
                size: ends as u32,
                time,
                samples: header.samples,
            });
            time += u64::from(header.samples);
            input.skip(ends);
            size = size.min(4 * ends + 64).max(1 << 12);
        }
        match self.frames.is_empty() {
            true => Err(Error::Nothing),
            false => Ok(()),
        }
    }

    fn end(&self) -> u64 {
        let last = self.frames.last();
        last.map_or(0, |it| it.time + u64::from(it.samples))
    }

    pub fn about(&self) -> About {
        About {
            seconds: self.end() as f64 / f64::from(self.rate),
            pictures: false,
            sounds: vec![Sound {
                channels: self.channels,
                ..Sound::default()
            }],
        }
    }

    /// The first frame of a part that should start at `from`
    fn first(&self, from: f64) -> usize {
        let from = (from * f64::from(self.rate)).round() as u64;
        self.frames
            .partition_point(|it| it.time <= from)
            .saturating_sub(1)
    }

    pub fn start(&self, from: f64) -> f64 {
        self.frames[self.first(from)].time as f64 / f64::from(self.rate)
    }

    pub fn make(
        &self,
        file: &mut (impl Read + Seek),
        make: &Make,
        out: &mut impl Write,
        work: &Work,
    ) -> Result<()> {
        let frames = match &make.part {
            Some(part) => {
                let end = (part.end * f64::from(self.rate)).round() as u64;
                let first = self.first(part.start);
                &self.frames[first..self.frames.partition_point(|it| it.time < end).max(first)]
            }
            None => &self.frames[..],
        };
        let (Some(first), Some(last)) = (frames.first(), frames.last()) else {
            return Err(Error::Nothing);
        };
        let samples = last.time + u64::from(last.samples) - first.time;
        out.write_all(b"fLaC")?;
        out.write_all(&self.describe(samples, make.part.is_some()))?;

        let (mut buffer, mut start) = (Vec::new(), Vec::new());
        for (number, frame) in (0..).zip(frames) {
            work.did(number, frames.len() as u64)?;
            file.seek(SeekFrom::Start(frame.at))?;
            if make.part.is_none() {
                copy(file, out, frame.size.into(), &mut buffer)?;
                continue;
            }
            buffer.resize(frame.size as usize, 0);
            file.read_exact(&mut buffer)?;
            let header = Header::read(&buffer).ok_or(Error::Broken("it changed"))?;
            let number = if header.varies {
                frame.time - first.time
            } else {
                number
            };
            start.clear();
            start.extend(&buffer[..header.counted.start]);
            start.extend(counted(number));
            start.extend(&buffer[header.counted.end..header.size - 1]);
            start.push(short_sum(&start));
            let sound = &buffer[header.size..buffer.len() - 2];
            out.write_all(&start)?;
            out.write_all(sound)?;
            out.write_all(&long_sum(long_sum(0, &start), sound).to_be_bytes())?;
        }
        Ok(())
    }

    /// The blocks before the sound of a new file with `samples`, which is a `part` of this one.
    fn describe(&self, samples: u64, part: bool) -> Vec<u8> {
        // What says where something is in the song is only right for the whole.
        let kept = |kind: u8| !part || ![PLACES, CUES, FILLING].contains(&kind);
        let kept = self.blocks.iter().filter(|(kind, _)| kept(*kind));
        let mut kept: Vec<(u8, Vec<u8>)> = kept.cloned().collect();
        if part {
            let shape = &mut kept[0].1;
            // The smallest and the largest frame aren't known, nor is the sum of all samples.
            shape[4..10].fill(0);
            shape[13] = shape[13] & 0xf0 | (samples >> 32) as u8 & 15;
            shape[14..18].copy_from_slice(&(samples as u32).to_be_bytes());
            shape[18..].fill(0);
        }
        let last = kept.len() - 1;
        let blocks = kept.iter().enumerate().map(|(at, (kind, block))| {
            let head = (u32::from(*kind) | if at == last { 0x80 } else { 0 }) << 24;
            [&(head | block.len() as u32).to_be_bytes()[..], block].concat()
        });
        blocks.collect::<Vec<_>>().concat()
    }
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

    /// What is in the frames, but for how they start and their sums
    fn sound(file: &[u8]) -> Vec<Vec<u8>> {
        let frames = read(file).frames.into_iter().map(|frame| {
            let bytes = &file[frame.at as usize..][..frame.size as usize];
            bytes[Header::read(bytes).unwrap().size..bytes.len() - 2].to_vec()
        });
        frames.collect()
    }

    #[test]
    fn a_part_starts_with_a_whole_frame() {
        let song = data("song.flac");
        let whole = read(&song);
        assert_eq!(whole.about().seconds, 2.);
        let start = whole.start(0.7);
        assert!((0.6..=0.7).contains(&start) && start > 0., "{start}");

        let part = made(&song, Keep::All, Some(0.7..1.25)).unwrap();
        let seconds = read(&part).about().seconds;
        assert!((1.25 - start..1.35 - start).contains(&seconds), "{seconds}");
        let (all, some) = (sound(&song), sound(&part));
        let from = whole.first(0.7);
        assert_eq!(some, all[from..from + some.len()]);
        for (number, frame) in (0..).zip(read(&part).frames) {
            let frame = &part[frame.at as usize..];
            assert_eq!(frame[Header::read(frame).unwrap().counted], counted(number));
        }
        // The title stays.
        assert!(part.windows(7).any(|it| it == b"Example"));

        assert_eq!(made(&song, Keep::All, None).unwrap(), song);
    }

    #[test]
    fn what_other_programs_put_at_the_end_is_no_sound() {
        let song = data("song.flac");
        let tag = [b"TAG", &[b'x'; 125][..]].concat();
        assert_eq!(sound(&[&song[..], &tag].concat()), sound(&song));
        let short = Song::read(&mut Cursor::new(&song[..song.len() - 100]));
        assert!(matches!(short, Err(Error::Broken(_))));
    }

    #[test]
    fn numbers_are_written_like_letters() {
        for letter in [
            '\0',
            '\x7f',
            '\u{80}',
            '\u{7ff}',
            '\u{800}',
            '\u{ffff}',
            '\u{10ffff}',
        ] {
            assert_eq!(counted(letter.into()), letter.to_string().into_bytes());
        }
        // But they can be longer.
        assert_eq!(
            counted(0xf_ffff_ffff),
            [0xfe, 0xbf, 0xbf, 0xbf, 0xbf, 0xbf, 0xbf]
        );
        for number in [0, 0x7ff, 0x1f_ffff, 0x3ff_ffff, 0x7fff_ffff, 0xf_ffff_ffff] {
            let mut bytes = [&[0xff, 0xf9, 0xc9, 0x18][..], &counted(number)].concat();
            bytes.push(short_sum(&bytes));
            let header = Header::read(&bytes).unwrap();
            assert_eq!((header.samples, header.size), (4096, bytes.len()));
        }
    }

    #[test]
    fn damaged_files_do_no_harm() {
        withstands(&data("song.flac"));
    }
}
