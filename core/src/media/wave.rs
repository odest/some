//! WAV files: plain sound in the chunks of RIFF.

use std::io::{Read, Seek, SeekFrom, Write};

use super::{About, Error, Make, Result, Sound, Work, copy};

/// How much is copied before it is asked whether to go on
const AT_ONCE: u64 = 1 << 20;
/// How long a chunk beside the sound can be, such as one with a cover
const LONGEST: u64 = 64 << 20;

pub(super) struct Song {
    /// The chunks before and after the sound, as they are in the file. Those that say where something
    /// is in it aren't among them.
    before: Vec<u8>,
    after: Vec<u8>,
    channels: u16,
    /// How many of these it has a second, and how many bytes each takes
    rate: u32,
    each: u64,
    /// Where the sound is, and how many bytes it takes
    at: u64,
    size: u64,
}

pub(super) fn is(start: &[u8]) -> bool {
    start.starts_with(b"RIFF") && start.get(8..12) == Some(b"WAVE")
}

impl Song {
    pub fn read(file: &mut (impl Read + Seek)) -> Result<Self> {
        let whole = file.seek(SeekFrom::End(0))?;
        let mut song = Self {
            before: Vec::new(),
            after: Vec::new(),
            channels: 0,
            rate: 0,
            each: 0,
            at: 0,
            size: 0,
        };
        let mut at = 12;
        while at + 8 <= whole {
            file.seek(SeekFrom::Start(at))?;
            let mut head = [0; 8];
            file.read_exact(&mut head)?;
            let [kind, size] = [0, 4].map(|from| [0, 1, 2, 3].map(|byte| head[from + byte]));
            // One that was written while recording doesn't know how long its sound is.
            let size = u64::from(u32::from_le_bytes(size)).min(whole - at - 8);
            if &kind == b"data" {
                (song.at, song.size) = (at + 8, size);
            } else if size > LONGEST {
                return Err(Error::Broken("a part of it is too long"));
            } else if ![b"cue ", b"smpl", b"plst", b"bext", b"fact"].contains(&&kind) {
                let chunks = if song.at == 0 {
                    &mut song.before
                } else {
                    &mut song.after
                };
                let from = chunks.len() + 8;
                chunks.extend(head);
                file.by_ref().take(size).read_to_end(chunks)?;
                if &kind == b"fmt " {
                    let shape = &chunks[from..];
                    let number = |at| {
                        shape
                            .get(at..at + 2)
                            .map_or(0, |it| u16::from_le_bytes([it[0], it[1]]))
                    };
                    song.channels = number(2);
                    song.rate = u32::from(number(4)) | u32::from(number(6)) << 16;
                    song.each = number(12).into();
                    // Others than plain numbers can need what is before them.
                    if ![1, 3, 6, 7, 0xfffe].contains(&number(0)) {
                        return Err(Error::Unsupported("the sound in this WAV file"));
                    }
                }
                if size % 2 == 1 {
                    chunks.push(0);
                }
            }
            at += 8 + size + size % 2;
        }
        if song.rate == 0 || song.each == 0 {
            return Err(Error::Broken("its sound isn't described"));
        }
        song.size -= song.size % song.each;
        Ok(song)
    }

    pub fn about(&self) -> About {
        About {
            seconds: (self.size / self.each) as f64 / f64::from(self.rate),
            pictures: false,
            sounds: vec![Sound {
                channels: self.channels,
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
            let samples = (seconds * f64::from(self.rate)).round() as u64;
            samples.saturating_mul(self.each).min(self.size)
        };
        let (start, end) = match &make.part {
            Some(part) => (place(part.start), place(part.end)),
            None => (0, self.size),
        };
        let size = end.saturating_sub(start);
        if size == 0 {
            return Err(Error::Nothing);
        }
        let filled = size + size % 2;
        let all = 4 + self.before.len() as u64 + 8 + filled + self.after.len() as u64;
        out.write_all(b"RIFF")?;
        out.write_all(&(all as u32).to_le_bytes())?;
        out.write_all(b"WAVE")?;
        out.write_all(&self.before)?;
        out.write_all(b"data")?;
        out.write_all(&(size as u32).to_le_bytes())?;
        file.seek(SeekFrom::Start(self.at + start))?;
        let (mut done, mut buffer) = (0, Vec::new());
        while done < size {
            work.did(done, size)?;
            let some = AT_ONCE.min(size - done);
            copy(file, out, some, &mut buffer)?;
            done += some;
        }
        out.write_all(&vec![0; (filled - size) as usize])?;
        out.write_all(&self.after)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;
    use crate::media::{Keep, tests::made, tests::withstands};

    /// A file of two channels with 100 samples a second, each of which is its number
    fn song() -> Vec<u8> {
        let chunk = |kind: &[u8], content: &[u8]| {
            let size = (content.len() as u32).to_le_bytes();
            let filler = &[0][..content.len() % 2];
            [kind, &size, content, filler].concat()
        };
        let shape = [1, 0, 2, 0, 100, 0, 0, 0, 0x90, 1, 0, 0, 4, 0, 16, 0];
        let sound: Vec<u8> = (0..300u32).flat_map(u32::to_le_bytes).collect();
        let content = [
            b"WAVE".to_vec(),
            chunk(b"fmt ", &shape),
            chunk(b"cue ", b"1234"),
            chunk(b"data", &sound),
            chunk(b"LIST", b"INFOodd"),
        ];
        chunk(b"RIFF", &content.concat())
    }

    #[test]
    fn a_part_has_the_samples_of_its_time() {
        let read = |file: &[u8]| Song::read(&mut Cursor::new(file)).unwrap();
        let song = song();
        assert_eq!(read(&song).about().seconds, 3.);
        let part = made(&song, Keep::All, Some(0.5..2.25)).unwrap();
        let about = read(&part);
        assert_eq!((about.about().seconds, about.channels), (1.75, 2));
        let sound = &part[about.at as usize..][..about.size as usize];
        let (samples, _) = sound.as_chunks::<4>();
        assert!(samples.iter().map(|it| u32::from_le_bytes(*it)).eq(50..225));
        assert!(part.ends_with(b"LIST\x07\0\0\0INFOodd\0"));
        assert_eq!(
            part.len() as u32 - 8,
            u32::from_le_bytes(*part[4..].first_chunk().unwrap())
        );
        assert!(!part.windows(4).any(|it| it == b"cue "));
    }

    #[test]
    fn damaged_files_do_no_harm() {
        withstands(&song());
    }
}
