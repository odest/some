//! Opus files: frames of RFC 6716 in the pages of RFC 3533, as RFC 7845 has it.

use std::io::{Read, Seek, SeekFrom, Write};

use super::{About, Ahead, Error, Make, Result, Sound, Work};

/// How many samples a second Opus always counts
pub(super) const RATE: u64 = 48_000;
/// How long a decoder has to run before what it gives is right: 80 ms
pub(super) const LEAD: u64 = 3840;
/// The sound a page has at most, so that players can go to any moment quickly
const PAGE: u64 = RATE;
const PAGE_BYTES: usize = 48 << 10;
/// The longest page there can be
const LONGEST: usize = 27 + 255 + 255 * 255;
/// Later than anything in a file
const LATEST: u64 = 1 << 60;
/// No packet ends on a page with this time.
const NOWHERE: u64 = u64::MAX;
/// More than the names and the cover of a song take
const LONGEST_PACKET: usize = 64 << 20;

pub(super) fn is(start: &[u8]) -> bool {
    start.starts_with(b"OggS")
}

/// How many samples `packet` holds, which its first bytes tell.
pub(super) fn length(packet: &[u8]) -> u64 {
    let Some(first) = packet.first() else {
        return 0;
    };
    let shape = first >> 3;
    let frame = match (shape, shape & 3) {
        (0..12, length) => [480, 960, 1920, 2880][usize::from(length)],
        (12..16, length) => [480, 960][usize::from(length & 1)],
        (_, length) => 120 << length,
    };
    let count = match first & 3 {
        0 => 1,
        1 | 2 => 2,
        _ => packet.get(1).map_or(0, |count| u64::from(count & 0x3f)),
    };
    frame * count
}

/// The checksum of a page
fn checksum(bytes: &[u8]) -> u32 {
    const TABLE: [u32; 256] = {
        let mut table = [0; 256];
        let mut at = 0;
        while at < 256 {
            let mut sum = (at as u32) << 24;
            let mut bit = 0;
            while bit < 8 {
                sum = sum << 1 ^ if sum >> 31 == 1 { 0x04c1_1db7 } else { 0 };
                bit += 1;
            }
            table[at] = sum;
            at += 1;
        }
        table
    };
    let next = |sum: u32, byte: &u8| sum << 8 ^ TABLE[(sum >> 24) as usize ^ usize::from(*byte)];
    bytes.iter().fold(0, next)
}

/// Writes an Opus file.
pub(super) struct Writer<'a, W> {
    out: &'a mut W,
    /// How many pages it has
    pages: u32,
    /// The sizes of the parts of the packets on this page, and what is in them
    sizes: Vec<u8>,
    content: Vec<u8>,
    /// Whether it starts in the middle of a packet
    goes_on: bool,
    /// The samples until the last packet that ends on this page, and until this page
    until: u64,
    before: u64,
}

impl<'a, W: Write> Writer<'a, W> {
    /// Starts one that is described by `head`, of whose sound the first `skipped` samples aren't
    /// heard, and that says `tags` about itself.
    pub fn new(out: &'a mut W, head: &[u8], skipped: u64, tags: &[u8]) -> Result<Self> {
        let mut head = head.to_vec();
        let skipped = u16::try_from(skipped).unwrap_or(u16::MAX);
        head.get_mut(10..12)
            .ok_or(Error::Broken("its sound isn't described"))?
            .copy_from_slice(&skipped.to_le_bytes());
        let mut writer = Self {
            out,
            pages: 0,
            sizes: Vec::new(),
            content: Vec::new(),
            goes_on: false,
            until: 0,
            before: 0,
        };
        // Both have pages of their own.
        writer.packet(&head, 0)?;
        writer.page(false)?;
        writer.packet(tags, 0)?;
        writer.page(false)?;
        Ok(writer)
    }

    /// Adds `packet` of `length` samples.
    pub fn packet(&mut self, packet: &[u8], length: u64) -> Result<()> {
        let long = self.content.len() + packet.len() > PAGE_BYTES;
        if !self.sizes.is_empty() && (long || self.until - self.before >= PAGE) {
            self.page(false)?;
        }
        let mut rest = packet;
        loop {
            let (part, after) = rest.split_at(rest.len().min(255));
            if self.sizes.len() == 255 {
                self.page(false)?;
                self.goes_on = rest.len() < packet.len();
            }
            self.sizes.push(part.len() as u8);
            self.content.extend(part);
            rest = after;
            // One of 255 bytes ends with an empty part.
            if part.len() < 255 {
                break;
            }
        }
        self.until += length;
        Ok(())
    }

    fn page(&mut self, last: bool) -> Result<()> {
        let ends = self.sizes.iter().any(|size| *size < 255);
        let until = if ends { self.until } else { NOWHERE };
        let first = self.pages == 0;
        let kind = u8::from(self.goes_on) | u8::from(first) << 1 | u8::from(last) << 2;
        let mut page = b"OggS\0".to_vec();
        page.push(kind);
        page.extend(until.to_le_bytes());
        // Which of several streams it is of, but there is only one.
        page.extend(1u32.to_le_bytes());
        page.extend(self.pages.to_le_bytes());
        page.extend([0; 4]);
        page.push(self.sizes.len() as u8);
        page.append(&mut self.sizes);
        page.append(&mut self.content);
        let sum = checksum(&page).to_le_bytes();
        page[22..26].copy_from_slice(&sum);
        self.out.write_all(&page)?;
        self.pages += 1;
        self.goes_on = false;
        self.before = self.until;
        Ok(())
    }

    /// Ends it after `samples` of its sound, with what isn't heard of it.
    pub fn finish(mut self, samples: u64) -> Result<()> {
        self.until = samples.min(self.until);
        self.page(true)
    }
}

/// What a file says about itself if it says nothing
pub(super) fn no_tags() -> Vec<u8> {
    let name = b"Some";
    let size = (name.len() as u32).to_le_bytes();
    [&b"OpusTags"[..], &size, name, &[0; 4]].concat()
}

/// The packets of a file, one after the other
struct Packets<R> {
    file: Ahead<R>,
    /// Which stream they are of
    stream: Option<[u8; 4]>,
    /// The sizes of the parts that are left on this page
    sizes: std::vec::IntoIter<u8>,
    /// The samples until the end of this page
    until: u64,
}

impl<R: Read + Seek> Packets<R> {
    fn new(file: R) -> Self {
        Self {
            file: Ahead::new(file, 0),
            stream: None,
            sizes: Vec::new().into_iter(),
            until: 0,
        }
    }

    /// Goes to the next page of its stream.
    fn page(&mut self) -> Result<bool> {
        loop {
            let page = self.file.see(27)?;
            if page.len() < 27 {
                return Ok(false);
            }
            if !page.starts_with(b"OggS") {
                self.file.skip(1);
                continue;
            }
            let stream = page[14..18].first_chunk().copied();
            let until = page[6..14].first_chunk().copied().map(u64::from_le_bytes);
            let (first, count) = (page[5] & 2 != 0, usize::from(page[26]));
            let sizes = self.file.see(27 + count)?[27..].to_vec();
            self.file.skip(27 + sizes.len());
            if self.stream.is_none() {
                self.stream = stream;
            } else if first {
                return Err(Error::Unsupported("several songs in one file"));
            }
            if self.stream == stream {
                self.sizes = sizes.into_iter();
                self.until = until.unwrap_or(0);
                return Ok(true);
            }
            self.file.pass(sizes.iter().copied().map(u64::from).sum())?;
        }
    }

    /// The next packet, unless there is none left
    fn next(&mut self) -> Result<Option<Vec<u8>>> {
        let mut packet = Vec::new();
        loop {
            let Some(size) = self.sizes.next() else {
                if !self.page()? {
                    return Ok(None);
                }
                continue;
            };
            let size = usize::from(size);
            let part = self.file.see(size)?;
            if part.len() < size {
                return Ok(None);
            }
            packet.extend(part);
            self.file.skip(size);
            if size < 255 {
                return Ok(Some(packet));
            }
            if packet.len() > LONGEST_PACKET {
                return Err(Error::Broken("a part of it is too long"));
            }
        }
    }
}

pub(super) struct Song {
    head: Vec<u8>,
    tags: Vec<u8>,
    /// The samples at its start that aren't heard
    skipped: u64,
    /// The samples until its end
    until: u64,
}

impl Song {
    pub fn read(file: &mut (impl Read + Seek)) -> Result<Self> {
        let whole = file.seek(SeekFrom::End(0))?;
        file.seek(SeekFrom::Start(0))?;
        let mut packets = Packets::new(&mut *file);
        let head = packets.next()?.unwrap_or_default();
        if !head.starts_with(b"OpusHead") || head.len() < 19 {
            return Err(Error::Unsupported("sound that isn't Opus"));
        }
        let tags = packets.next()?.unwrap_or_default();
        // The first page of sound says how much there is at its end.
        let mut length = self::length(&packets.next()?.ok_or(Error::Nothing)?);
        while packets.sizes.len() > 0 {
            let Some(packet) = packets.next()? else {
                break;
            };
            length += self::length(&packet);
        }
        // One that was cut out of something doesn't have to start at 0.
        let before = packets.until.saturating_sub(length);
        let stream = packets.stream;

        let from = whole.saturating_sub(2 * LONGEST as u64);
        file.seek(SeekFrom::Start(from))?;
        let mut end = Vec::new();
        file.by_ref().take(whole - from).read_to_end(&mut end)?;
        let mut pages = end.windows(27).rev();
        let last = pages.find_map(|page| {
            let time = page[6..14].first_chunk().copied().map(u64::from_le_bytes)?;
            let ours = page.starts_with(b"OggS") && page[14..18].first_chunk() == stream.as_ref();
            (ours && time != NOWHERE).then_some(time)
        });
        let until = last.ok_or(Error::Broken("it ends too early"))?;
        if until > LATEST {
            return Err(Error::Broken("a time that can't be"));
        }
        Ok(Self {
            skipped: u16::from_le_bytes([head[10], head[11]]).into(),
            until: until.saturating_sub(before),
            head,
            tags,
        })
    }

    pub fn about(&self) -> About {
        About {
            seconds: self.until.saturating_sub(self.skipped) as f64 / RATE as f64,
            pictures: false,
            sounds: vec![Sound {
                channels: self.head[9].into(),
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
        let place = |seconds: f64| {
            let samples = (seconds * RATE as f64).round() as u64;
            samples.saturating_add(self.skipped).min(self.until)
        };
        let (start, end) = match &make.part {
            Some(part) => (place(part.start), place(part.end)),
            None => (self.skipped, self.until),
        };
        if end <= start {
            return Err(Error::Nothing);
        }
        file.seek(SeekFrom::Start(0))?;
        let mut packets = Packets::new(file);
        packets.next()?;
        packets.next()?;
        let (mut out, mut writer) = (Some(out), None);
        let (mut at, mut first) = (0, 0);
        while at < end
            && let Some(packet) = packets.next()?
        {
            let length = length(&packet);
            at += length;
            if at + LEAD <= start {
                continue;
            }
            if let Some(out) = out.take() {
                first = at - length;
                let skipped = start.saturating_sub(first);
                writer = Some(Writer::new(out, &self.head, skipped, &self.tags)?);
            }
            let writer = writer.as_mut().ok_or(Error::Nothing)?;
            work.did(at.saturating_sub(start), end - start + LEAD)?;
            writer.packet(&packet, length)?;
        }
        let writer = writer.ok_or(Error::Nothing)?;
        writer.finish(end - first)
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

    fn packets(file: &[u8]) -> Vec<Vec<u8>> {
        let mut packets = Packets::new(Cursor::new(file));
        std::iter::from_fn(|| packets.next().unwrap()).collect()
    }

    #[test]
    fn a_part_is_as_long_as_it_should_be() {
        let song = data("song.opus");
        assert!((read(&song).about().seconds - 2.).abs() < 0.01);
        let part = made(&song, Keep::All, Some(0.7..1.25)).unwrap();
        assert!((read(&part).about().seconds - 0.55).abs() < 0.0001);
        let (all, some) = (packets(&song), packets(&part));
        // What it is and says stays the same, but for what isn't heard.
        assert_eq!(
            (&some[0][..10], &some[0][12..]),
            (&all[0][..10], &all[0][12..])
        );
        assert_eq!(some[1], all[1]);
        let from = all.iter().position(|packet| *packet == some[2]).unwrap();
        assert_eq!(some[2..], all[from..][..some.len() - 2]);
        assert!(read(&part).skipped >= LEAD);

        let again = made(&song, Keep::All, None).unwrap();
        assert_eq!(packets(&again), all);
        assert_eq!(read(&again).about(), read(&song).about());
    }

    #[test]
    fn long_packets_go_over_several_pages() {
        let head = [&b"OpusHead"[..], &[1, 2, 0, 0], &[0; 7]].concat();
        for size in [0, 254, 255, 256, 70_000, 200_000] {
            let mut file = Vec::new();
            let writer = Writer::new(&mut file, &head, 312, &vec![b'x'; size]).unwrap();
            writer.finish(0).unwrap();
            let packets = packets(&file);
            assert_eq!(packets[0][10..12], 312u16.to_le_bytes());
            assert_eq!(packets[1].len(), size);
        }
    }

    #[test]
    fn a_packet_says_how_long_it_is() {
        // 20 ms in one frame, 2.5 ms in two, and 60 ms in three
        assert_eq!(
            [&[0xfc][..], &[0xe1], &[0xff, 3], &[]].map(length),
            [960, 240, 2880, 0]
        );
    }

    #[test]
    fn damaged_files_do_no_harm() {
        withstands(&data("song.opus"));
    }
}
