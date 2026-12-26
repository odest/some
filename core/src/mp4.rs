//! Writes MP4 files of pictures and sound in AAC, without touching either. The layout is that of
//! ISO/IEC 14496-12, -14 and -15.

use std::io::{Result, Seek, SeekFrom, Write};

/// How many units of a second the times of pictures are in, as in MPEG-TS
pub(crate) const PICTURE_UNITS: u32 = 90_000;
/// How many samples a frame of AAC holds
pub(crate) const FRAME: u32 = 1024;
/// The units of the times that aren't a track's own
const UNITS: u32 = 1000;
const HEADER: u64 = 8;

/// What a player has to know to read a track.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Format {
    H264 {
        width: u16,
        height: u16,
        /// The sequence parameter set
        sps: Vec<u8>,
        /// The picture parameter set
        pps: Vec<u8>,
    },
    /// Pictures in any other way, such as VP9, which come with the box that describes them
    Described {
        width: u16,
        height: u16,
        /// How many units of a second their times are in
        units: u32,
        entry: Vec<u8>,
    },
    Aac {
        /// The AudioSpecificConfig
        config: Vec<u8>,
        rate: u32,
        channels: u16,
    },
}

/// Pictures or sound that follow each other, which lie together in the file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Chunk {
    pub bytes: Vec<u8>,
    pub frames: Vec<Frame>,
}

/// A picture, or a frame of sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Frame {
    pub size: u32,
    /// When it is decoded, in units of its track
    pub time: u64,
    /// How much later it is shown
    pub delay: u32,
    /// Whether playing can start here
    pub key: bool,
}

struct Track {
    format: Format,
    frames: Vec<Frame>,
    /// Where each chunk starts, and how many frames it has
    chunks: Vec<(u64, u32)>,
}

/// An MP4 file being written.
pub(crate) struct Mp4<W> {
    out: W,
    /// Where the media starts, and where the file ends so far
    media: u64,
    end: u64,
    tracks: Vec<Track>,
}

/// A box with `parts` in it.
pub(crate) fn boxed(kind: &[u8; 4], parts: &[&[u8]]) -> Vec<u8> {
    let size = HEADER as usize + parts.iter().map(|part| part.len()).sum::<usize>();
    let mut bytes = Vec::with_capacity(size);
    bytes.extend((size as u32).to_be_bytes());
    bytes.extend(kind);
    parts.iter().for_each(|part| bytes.extend(*part));
    bytes
}

/// A box that starts with its version and flags.
pub(crate) fn full(kind: &[u8; 4], version: u8, flags: u32, parts: &[&[u8]]) -> Vec<u8> {
    let start = (u32::from(version) << 24 | flags).to_be_bytes();
    let parts: Vec<&[u8]> = [&start[..]]
        .into_iter()
        .chain(parts.iter().copied())
        .collect();
    boxed(kind, &parts)
}

/// A box with a list of numbers, which is preceded by how many entries of `each` numbers it has.
pub(crate) fn table(kind: &[u8; 4], each: usize, numbers: &[u32]) -> Vec<u8> {
    let count = (numbers.len() / each) as u32;
    let bytes: Vec<u8> = numbers
        .iter()
        .flat_map(|number| number.to_be_bytes())
        .collect();
    full(kind, 0, 0, &[&count.to_be_bytes(), &bytes])
}

/// `values` with the same ones in a row counted: how many, then which.
fn runs(values: impl Iterator<Item = u32>) -> Vec<u32> {
    let mut runs = Vec::new();
    for value in values {
        match runs[..] {
            [.., ref mut count, last] if last == value => *count += 1,
            _ => runs.extend([1, value]),
        }
    }
    runs
}

/// A descriptor of ISO/IEC 14496-1. Ours are all shorter than 128 bytes.
fn descriptor(tag: u8, parts: &[&[u8]]) -> Vec<u8> {
    let content = parts.concat();
    [&[tag, content.len() as u8], &content[..]].concat()
}

/// No rotation, and no scaling
const MATRIX: [u32; 9] = [1 << 16, 0, 0, 0, 1 << 16, 0, 0, 0, 1 << 30];

fn matrix() -> Vec<u8> {
    MATRIX
        .iter()
        .flat_map(|number| number.to_be_bytes())
        .collect()
}

impl Format {
    fn is_picture(&self) -> bool {
        matches!(self, Self::H264 { .. } | Self::Described { .. })
    }

    /// How many units of a second its times are in
    fn units(&self) -> u32 {
        match self {
            Self::H264 { .. } => PICTURE_UNITS,
            Self::Described { units, .. } => *units,
            Self::Aac { rate, .. } => *rate,
        }
    }

    /// The box that describes it, for sound of `bits` a second.
    fn entry(&self, bits: u32) -> Vec<u8> {
        // Reserved, and that the media is in this file
        let start = [0, 0, 0, 0, 0, 0, 0, 1];
        match self {
            Self::H264 {
                width,
                height,
                sps,
                pps,
            } => {
                let sizes = [width.to_be_bytes(), height.to_be_bytes()].concat();
                // 72 dots an inch, one frame a sample, no name, 24 bits deep
                let mut rest = vec![0, 0x48, 0, 0, 0, 0x48, 0, 0, 0, 0, 0, 0, 0, 1];
                rest.extend([0; 32]);
                rest.extend([0, 0x18, 0xff, 0xff]);
                let length = |set: &[u8]| (set.len() as u16).to_be_bytes();
                let mut config = vec![1, sps[1], sps[2], sps[3], 0xff, 0xe1];
                config.extend(length(sps));
                config.extend(sps);
                config.push(1);
                config.extend(length(pps));
                config.extend(pps);
                // The High profile is 4:2:0 in 8 bits, which has to be said again.
                if sps[1] == 100 {
                    config.extend([0xfd, 0xf8, 0xf8, 0]);
                }
                let config = boxed(b"avcC", &[&config]);
                boxed(b"avc1", &[&start, &[0; 16], &sizes, &rest, &config])
            }
            Self::Described { entry, .. } => entry.clone(),
            Self::Aac {
                config,
                rate,
                channels,
            } => {
                let bits = bits.to_be_bytes();
                // AAC, as sound, with no buffer size named
                let decoder = descriptor(
                    4,
                    &[
                        &[0x40, 0x15, 0, 0, 0],
                        &bits,
                        &bits,
                        &descriptor(5, &[config]),
                    ],
                );
                let stream = descriptor(3, &[&[0, 0, 0], &decoder, &descriptor(6, &[&[2]])]);
                let stream = full(b"esds", 0, 0, &[&stream]);
                // 16 bits a sample; the rate has 16 bits after the point.
                let shape = [&channels.to_be_bytes()[..], &[0, 16, 0, 0, 0, 0]].concat();
                let rate = (rate << 16).to_be_bytes();
                boxed(b"mp4a", &[&start, &[0; 8], &shape, &rate, &stream])
            }
        }
    }
}

impl Track {
    /// How long each frame lasts. The last one lasts as long as the one before it.
    fn lengths(&self) -> impl Iterator<Item = u32> {
        let between = self
            .frames
            .windows(2)
            .map(|pair| (pair[1].time - pair[0].time) as u32);
        between.chain(std::iter::once(self.last()))
    }

    fn last(&self) -> u32 {
        match &self.frames[..] {
            [.., before, last] if self.format.is_picture() => (last.time - before.time) as u32,
            _ if self.format.is_picture() => self.format.units() / 30,
            _ => FRAME,
        }
    }

    /// How long it is from its first frame to its end, in its own units
    fn length(&self) -> u64 {
        let ends = |frames: &[Frame]| Some(frames.last()?.time - frames.first()?.time);
        ends(&self.frames).unwrap_or(0) + u64::from(self.last())
    }

    /// `time` of its own in the file's units
    fn common(&self, time: u64) -> u64 {
        time * u64::from(UNITS) / u64::from(self.format.units())
    }

    /// Its start and its length, in the file's units
    fn place(&self) -> (u64, u64) {
        let start = self.frames.first().map_or(0, |frame| frame.time);
        (self.common(start), self.common(self.length()))
    }

    /// What a player has to know of it, as track `id` of a file that starts at `first`.
    fn describe(&self, id: u32, first: u64) -> Vec<u8> {
        let (start, length) = self.place();
        let start = start - first;
        let is_picture = self.format.is_picture();
        let sides = match self.format {
            Format::H264 { width, height, .. } | Format::Described { width, height, .. } => {
                [u32::from(width) << 16, u32::from(height) << 16]
            }
            Format::Aac { .. } => [0, 0],
        };
        let volume: [u8; 2] = if is_picture { [0, 0] } else { [1, 0] };
        let header = full(
            b"tkhd",
            1,
            // It is on, and part of what is played.
            3,
            &[
                &[0; 16],
                &id.to_be_bytes(),
                &[0; 4],
                &(start + length).to_be_bytes(),
                &[0; 12],
                &volume,
                &[0; 2],
                &matrix(),
                &sides.map(u32::to_be_bytes).concat(),
            ],
        );

        // A track's own times start at 0, so one that starts later needs nothing put before it.
        let edits = (start > 0).then(|| {
            let speed = [0, 1, 0, 0];
            let wait = [&start.to_be_bytes()[..], &(-1i64).to_be_bytes(), &speed].concat();
            let play = [&length.to_be_bytes()[..], &[0; 8], &speed].concat();
            boxed(
                b"edts",
                &[&full(b"elst", 1, 0, &[&2u32.to_be_bytes(), &wait, &play])],
            )
        });

        let units = self.format.units().to_be_bytes();
        let media = full(
            b"mdhd",
            1,
            0,
            // In no language, "und"
            &[
                &[0; 16],
                &units,
                &self.length().to_be_bytes(),
                &[0x55, 0xc4, 0, 0],
            ],
        );
        let (kind, about) = if is_picture {
            (b"vide", full(b"vmhd", 0, 1, &[&[0; 8]]))
        } else {
            (b"soun", full(b"smhd", 0, 0, &[&[0; 4]]))
        };
        let handler = full(b"hdlr", 0, 0, &[&[0; 4], kind, &[0; 13]]);
        let here = full(b"url ", 0, 1, &[]);
        let places = boxed(
            b"dinf",
            &[&full(b"dref", 0, 0, &[&1u32.to_be_bytes(), &here])],
        );
        let info = boxed(b"minf", &[&about, &places, &self.tables()]);
        let media = boxed(b"mdia", &[&media, &handler, &info]);
        boxed(b"trak", &[&header, &edits.unwrap_or_default(), &media])
    }

    fn tables(&self) -> Vec<u8> {
        let size: u64 = self.frames.iter().map(|frame| u64::from(frame.size)).sum();
        let bits = size * 8 * u64::from(self.format.units()) / self.length().max(1);
        let entry = self.format.entry(bits as u32);
        let mut tables = vec![
            full(b"stsd", 0, 0, &[&1u32.to_be_bytes(), &entry]),
            table(b"stts", 2, &runs(self.lengths())),
        ];
        if self.frames.iter().any(|frame| frame.delay > 0) {
            let delays = self.frames.iter().map(|frame| frame.delay);
            tables.push(table(b"ctts", 2, &runs(delays)));
        }
        if self.format.is_picture() {
            let keys = (1..).zip(&self.frames).filter(|(_, frame)| frame.key);
            let keys: Vec<u32> = keys.map(|(number, _)| number).collect();
            tables.push(table(b"stss", 1, &keys));
        }

        // Which chunk has how many frames, where that changes
        let mut chunks: Vec<u32> = Vec::new();
        for (number, (_, count)) in (1..).zip(&self.chunks) {
            if chunks.len() < 3 || chunks[chunks.len() - 2] != *count {
                chunks.extend([number, *count, 1]);
            }
        }
        tables.push(table(b"stsc", 3, &chunks));

        let sizes = self
            .frames
            .iter()
            .flat_map(|frame| frame.size.to_be_bytes());
        let sizes: Vec<u8> = sizes.collect();
        let count = (self.frames.len() as u32).to_be_bytes();
        // They aren't all of one size.
        tables.push(full(b"stsz", 0, 0, &[&[0; 4], &count, &sizes]));

        let places = self.chunks.iter().flat_map(|(at, _)| at.to_be_bytes());
        let places: Vec<u8> = places.collect();
        let count = (self.chunks.len() as u32).to_be_bytes();
        tables.push(full(b"co64", 0, 0, &[&count, &places]));
        boxed(b"stbl", &[&tables.concat()])
    }
}

impl<W: Write + Seek> Mp4<W> {
    /// Starts a file: one of music if it is `only_sound`.
    pub fn new(mut out: W, only_sound: bool) -> Result<Self> {
        let brands: &[u8] = if only_sound {
            b"M4A \0\0\x02\0M4A mp42isom"
        } else {
            b"isom\0\0\x02\0isomiso2avc1mp41"
        };
        let start = boxed(b"ftyp", &[brands]);
        out.write_all(&start)?;
        // The size is known at the end, and may need 64 bits.
        out.write_all(&[0, 0, 0, 1])?;
        out.write_all(b"mdat")?;
        out.write_all(&[0; 8])?;
        let media = start.len() as u64;
        Ok(Self {
            out,
            media,
            end: media + 2 * HEADER,
            tracks: Vec::new(),
        })
    }

    /// Adds `chunk` to the track in `format`, which starts with it if there is none yet.
    pub fn write(&mut self, format: &Format, chunk: &Chunk) -> Result<()> {
        if chunk.frames.is_empty() {
            return Ok(());
        }
        let is_picture = format.is_picture();
        let same = |track: &Track| track.format.is_picture() == is_picture;
        let track = self.tracks.iter().position(same).unwrap_or_else(|| {
            self.tracks.push(Track {
                format: format.clone(),
                frames: Vec::new(),
                chunks: Vec::new(),
            });
            self.tracks.len() - 1
        });
        let track = &mut self.tracks[track];
        self.out.write_all(&chunk.bytes)?;
        track.chunks.push((self.end, chunk.frames.len() as u32));
        track.frames.extend(&chunk.frames);
        self.end += chunk.bytes.len() as u64;
        Ok(())
    }

    /// Writes what the file holds, without which it can't be played.
    pub fn finish(mut self) -> Result<W> {
        // The stream may have run for hours before.
        let places = self.tracks.iter().map(Track::place);
        let first = places.clone().map(|(start, _)| start).min().unwrap_or(0);
        let last = places.map(|(start, length)| start + length).max();
        let length = last.unwrap_or(0) - first;
        let next = self.tracks.len() as u32 + 1;
        let header = full(
            b"mvhd",
            1,
            0,
            &[
                &[0; 16],
                &UNITS.to_be_bytes(),
                &length.to_be_bytes(),
                // At normal speed and full volume
                &[0, 1, 0, 0, 1, 0],
                &[0; 10],
                &matrix(),
                &[0; 24],
                &next.to_be_bytes(),
            ],
        );
        let tracks = (1..)
            .zip(&self.tracks)
            .map(|(id, track)| track.describe(id, first));
        let tracks: Vec<Vec<u8>> = tracks.collect();
        // The place for tags, which would go before everything else if there was none
        let tags = boxed(b"udta", &[]);
        self.out
            .write_all(&boxed(b"moov", &[&header, &tracks.concat(), &tags]))?;
        self.out.seek(SeekFrom::Start(self.media + HEADER))?;
        self.out.write_all(&(self.end - self.media).to_be_bytes())?;
        self.out.flush()?;
        Ok(self.out)
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    fn number(bytes: &[u8]) -> u64 {
        bytes
            .iter()
            .fold(0, |number, byte| number << 8 | u64::from(*byte))
    }

    /// What is in the box at `path`, whose names are parted by dots.
    fn find<'a>(mut bytes: &'a [u8], path: &str) -> Vec<&'a [u8]> {
        let (kind, rest) = path.split_once('.').unwrap_or((path, ""));
        let mut found = Vec::new();
        while !bytes.is_empty() {
            let size = match number(&bytes[..4]) {
                1 => number(&bytes[8..16]),
                size => size,
            };
            let (this, after) = bytes.split_at(size as usize);
            if &this[4..8] == kind.as_bytes() {
                match rest {
                    "" => found.push(&this[8..]),
                    rest => found.extend(find(&this[8..], rest)),
                }
            }
            bytes = after;
        }
        found
    }

    fn frame(size: u32, time: u64, delay: u32, key: bool) -> Frame {
        Frame {
            size,
            time,
            delay,
            key,
        }
    }

    #[test]
    fn a_file_says_where_each_frame_is() {
        let pictures = Format::H264 {
            width: 640,
            height: 360,
            sps: vec![0x67, 100, 0, 30, 7],
            pps: vec![0x68, 1],
        };
        let sound = Format::Aac {
            config: vec![0x12, 0x10],
            rate: 44_100,
            channels: 2,
        };
        let mut file = Mp4::new(Cursor::new(Vec::new()), false).unwrap();
        let chunk = |bytes: &[u8], frames: &[Frame]| Chunk {
            bytes: bytes.to_vec(),
            frames: frames.to_vec(),
        };
        let first = [
            frame(3, 900_000, 3000, true),
            frame(2, 903_000, 6000, false),
        ];
        file.write(&pictures, &chunk(b"aaabb", &first)).unwrap();
        // The stream has run for ten seconds, and the sound starts a second late.
        let heard = [frame(1, 485_100, 0, true), frame(2, 486_124, 0, true)];
        file.write(&sound, &chunk(b"xyy", &heard)).unwrap();
        file.write(&pictures, &chunk(b"cccc", &[frame(4, 906_000, 0, true)]))
            .unwrap();
        let file = file.finish().unwrap().into_inner();

        assert_eq!(&find(&file, "mdat")[0][8..], b"aaabbxyycccc");
        let numbers = |bytes: &[u8]| -> Vec<u64> { bytes.chunks(4).map(number).collect() };
        let table = |kind: &str| -> Vec<Vec<u64>> {
            let tables = find(&file, &format!("moov.trak.mdia.minf.stbl.{kind}"));
            tables.into_iter().map(numbers).collect()
        };
        assert_eq!(table("stts"), [vec![0, 1, 3, 3000], vec![0, 1, 2, 1024]]);
        assert_eq!(table("ctts"), [vec![0, 3, 1, 3000, 1, 6000, 1, 0]]);
        assert_eq!(table("stss"), [vec![0, 2, 1, 3]]);
        assert_eq!(table("stsz"), [vec![0, 0, 3, 3, 2, 4], vec![0, 0, 2, 1, 2]]);
        assert_eq!(
            table("stsc"),
            [vec![0, 2, 1, 2, 1, 2, 1, 1], vec![0, 1, 1, 2, 1]]
        );
        let media = file.windows(5).position(|bytes| bytes == b"aaabb").unwrap() as u64;
        assert_eq!(
            table("co64"),
            [vec![0, 2, 0, media, 0, media + 8], vec![0, 1, 0, media + 5]]
        );
        let edits = find(&file, "moov.trak.edts.elst");
        assert_eq!(edits.len(), 1);
        assert_eq!(number(&edits[0][8..16]), 1000);
        assert_eq!(number(&find(&file, "moov.mvhd")[0][24..32]), 1046);
    }
}
