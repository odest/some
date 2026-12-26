//! What the tools do with the user's own files: cutting songs and videos, taking the sound out of a
//! video or off it, and correcting what a song says about itself.
//!
//! Pictures and sound are never coded anew. They are copied as they are, so nothing of their quality
//! is lost and it takes as long as copying the file. The price is that a video can only start at a
//! picture that needs no other, see [`Media::start`].

mod details;
mod flac;
mod matroska;
mod mp3;
mod mp4;
mod ogg;
mod wave;

use std::{
    fmt,
    io::{self, BufWriter, Read, Seek, SeekFrom, Write},
    ops::Range,
    sync::atomic::{AtomicBool, Ordering},
};

pub use details::{Cover, Details, correct, cover};
pub(crate) use mp4::pictures;

/// Why a file couldn't be worked on.
#[derive(Debug)]
pub enum Error {
    /// It is of a kind we can't read, or uses something of its kind that we don't know.
    Unsupported(&'static str),
    /// It is damaged, or not all of it is there.
    Broken(&'static str),
    /// Nothing would be in the new file, such as with the sound of a silent video.
    Nothing,
    /// There is no room left for the new file.
    Full,
    /// It couldn't be read or written.
    Io(io::Error),
    /// It was told to stop.
    Stopped,
}

pub type Result<T> = std::result::Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported(what) => write!(f, "not supported: {what}"),
            Self::Broken(what) => write!(f, "the file is damaged: {what}"),
            Self::Nothing => write!(f, "nothing would be left"),
            Self::Full => write!(f, "no room left"),
            Self::Io(error) => write!(f, "couldn't read or write: {error}"),
            Self::Stopped => write!(f, "stopped"),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => Self::Full,
            io::ErrorKind::UnexpectedEof => Self::Broken("it ends too early"),
            _ => Self::Io(error),
        }
    }
}

/// What a file holds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct About {
    pub seconds: f64,
    /// Whether it is a video
    pub pictures: bool,
    /// In the order of the file. A film can have one for each language.
    pub sounds: Vec<Sound>,
}

/// One of the sounds of a file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sound {
    /// As ISO 639 calls it, in two or three letters
    pub language: Option<String>,
    /// What the file calls it, such as "Commentary"
    pub name: Option<String>,
    pub channels: u16,
}

/// What of a file goes into the new one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keep {
    All,
    /// One of its sounds alone, by its place in [`About::sounds`]
    Sound(usize),
    /// Everything but its sounds
    Silent,
}

/// What to make of a file.
#[derive(Clone, Debug, PartialEq)]
pub struct Make {
    pub keep: Keep,
    /// The seconds to keep, or else all of them. Where it starts can change: see [`Media::start`].
    pub part: Option<Range<f64>>,
}

/// How far the work is, and whether to go on with it.
pub struct Work<'a> {
    pub stop: &'a AtomicBool,
    /// Told how much is done, from 0 to 1
    pub progress: &'a dyn Fn(f32),
}

impl Work<'_> {
    /// Says that `done` of `whole` is done, unless it was told to stop.
    fn did(&self, done: u64, whole: u64) -> Result<()> {
        if self.stop.load(Ordering::Relaxed) {
            return Err(Error::Stopped);
        }
        (self.progress)((done as f64 / whole.max(1) as f64).min(1.) as f32);
        Ok(())
    }
}

/// What is known of a song or a video that something can be made of. The file itself isn't kept, so
/// this can be asked while it is being worked on.
pub struct Media(Held);

enum Held {
    Flac(flac::Song),
    Matroska(matroska::Film),
    Mp3(mp3::Song),
    Mp4(mp4::Movie),
    Opus(ogg::Song),
    Wave(wave::Song),
}

impl Media {
    /// Finds out what `file` holds. What it is called doesn't matter.
    pub fn read(file: &mut (impl Read + Seek)) -> Result<Self> {
        let mut start = Vec::new();
        file.seek(SeekFrom::Start(0))?;
        file.by_ref().take(16).read_to_end(&mut start)?;
        let held = if mp4::is(&start) {
            Held::Mp4(mp4::Movie::read(file)?)
        } else if mp3::is(&start) {
            Held::Mp3(mp3::Song::read(file)?)
        } else if matroska::is(&start) {
            Held::Matroska(matroska::Film::read(file)?)
        } else if ogg::is(&start) {
            Held::Opus(ogg::Song::read(file)?)
        } else if flac::is(&start) {
            Held::Flac(flac::Song::read(file)?)
        } else if wave::is(&start) {
            Held::Wave(wave::Song::read(file)?)
        } else {
            return Err(Error::Unsupported("this kind of file"));
        };
        Ok(Self(held))
    }

    pub fn about(&self) -> About {
        match &self.0 {
            Held::Flac(song) => song.about(),
            Held::Matroska(film) => film.about(),
            Held::Mp3(song) => song.about(),
            Held::Mp4(movie) => movie.about(),
            Held::Opus(song) => song.about(),
            Held::Wave(song) => song.about(),
        }
    }

    /// Where a part that should start at `from` really does. In a video it is the last picture until
    /// then that can be shown without those before it, often a few seconds earlier. Songs start where
    /// they should, but for FLAC, whose frames are a tenth of a second long.
    pub fn start(&self, keep: Keep, from: f64) -> f64 {
        match &self.0 {
            Held::Flac(song) => song.start(from),
            Held::Matroska(film) => film.start(keep, from),
            Held::Mp4(movie) => movie.start(keep, from),
            Held::Mp3(_) | Held::Opus(_) | Held::Wave(_) => from,
        }
    }

    /// Every place a part of a video can start at, the first one first. A song has none, as it can
    /// start anywhere.
    pub fn starts(&self) -> Vec<f64> {
        let mut starts = match &self.0 {
            Held::Matroska(film) => film.starts(),
            Held::Mp4(movie) => movie.starts(),
            Held::Flac(_) | Held::Mp3(_) | Held::Opus(_) | Held::Wave(_) => Vec::new(),
        };
        starts.sort_by(f64::total_cmp);
        starts.dedup();
        starts
    }

    /// The ending of the name of what is made of it, such as "m4a"
    pub fn ending(&self, keep: Keep) -> &'static str {
        match &self.0 {
            Held::Flac(_) => "flac",
            Held::Matroska(film) => film.ending(keep),
            Held::Mp3(_) => "mp3",
            Held::Mp4(movie) => movie.ending(keep),
            Held::Opus(_) => "opus",
            Held::Wave(_) => "wav",
        }
    }

    /// Writes a new file to `out`, which is empty, from the `file` this was read of. If it fails, what
    /// was written is of no use.
    pub fn make(
        &self,
        file: &mut (impl Read + Seek),
        make: &Make,
        out: &mut (impl Write + Seek),
        work: &Work,
    ) -> Result<()> {
        if let Some(part) = &make.part
            && !(part.start >= 0. && part.start < part.end.min(self.about().seconds))
        {
            return Err(Error::Nothing);
        }
        let about = self.about();
        let left = match make.keep {
            Keep::All => true,
            Keep::Sound(number) => number < about.sounds.len(),
            Keep::Silent => about.pictures,
        };
        if !left {
            return Err(Error::Nothing);
        }
        // A picture or a frame of sound is written in several small parts.
        let mut out = BufWriter::with_capacity(1 << 18, out);
        let out = &mut out;
        match &self.0 {
            Held::Flac(song) => song.make(file, make, out, work)?,
            Held::Matroska(film) => film.make(file, make, out, work)?,
            Held::Mp3(song) => song.make(file, make, out, work)?,
            Held::Mp4(movie) => movie.make(file, make, out, work)?,
            Held::Opus(song) => song.make(file, make, out, work)?,
            Held::Wave(song) => song.make(file, make, out, work)?,
        }
        out.flush()?;
        work.did(1, 1)
    }
}

/// Copies `size` bytes from where `file` is.
fn copy(file: &mut impl Read, out: &mut impl Write, size: u64, buffer: &mut Vec<u8>) -> Result<()> {
    let mut left = size;
    while left > 0 {
        buffer.resize(left.min(1 << 20) as usize, 0);
        file.read_exact(buffer)?;
        out.write_all(buffer)?;
        left -= buffer.len() as u64;
    }
    Ok(())
}

/// A file that is read from its start to its end, looking ahead.
struct Ahead<R> {
    file: R,
    /// Where it is in the file
    at: u64,
    bytes: Vec<u8>,
    /// How many of `bytes` lie behind
    past: usize,
}

impl<R: Read> Ahead<R> {
    /// Goes on with `file`, which is at `at`.
    fn new(file: R, at: u64) -> Self {
        Self {
            file,
            at,
            bytes: Vec::new(),
            past: 0,
        }
    }

    /// The next `count` bytes, or fewer at the end of the file
    fn see(&mut self, count: usize) -> Result<&[u8]> {
        if self.bytes.len() - self.past < count {
            self.bytes.drain(..self.past);
            self.past = 0;
            let more = count.max(1 << 16) - self.bytes.len();
            let more = self.file.by_ref().take(more as u64);
            { more }.read_to_end(&mut self.bytes)?;
        }
        let seen = &self.bytes[self.past..];
        Ok(&seen[..count.min(seen.len())])
    }

    /// Goes past `count` of the bytes that were seen.
    fn skip(&mut self, count: usize) {
        self.past += count;
        self.at += count as u64;
    }
}

impl<R: Read + Seek> Ahead<R> {
    /// Goes past `count` bytes that needn't be seen.
    fn pass(&mut self, count: u64) -> Result<()> {
        if count <= (self.bytes.len() - self.past) as u64 {
            self.skip(count as usize);
            return Ok(());
        }
        self.at = self.at.saturating_add(count);
        self.file.seek(SeekFrom::Start(self.at))?;
        self.bytes.clear();
        self.past = 0;
        Ok(())
    }
}

/// The numbers of a file, one after the other, with the first byte being the highest.
struct Fields<'a>(&'a [u8]);

impl<'a> Fields<'a> {
    fn bytes(&mut self, count: usize) -> Result<&'a [u8]> {
        let (bytes, rest) = self
            .0
            .split_at_checked(count)
            .ok_or(Error::Broken("a part of it is too short"))?;
        self.0 = rest;
        Ok(bytes)
    }

    /// A number of up to 8 bytes
    fn number(&mut self, bytes: usize) -> Result<u64> {
        let bytes = self.bytes(bytes)?.iter();
        Ok(bytes.fold(0, |number, byte| number << 8 | u64::from(*byte)))
    }

    fn u32(&mut self) -> Result<u32> {
        Ok(self.number(4)? as u32)
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    pub(super) fn data(name: &str) -> Vec<u8> {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        std::fs::read(folder.join("tests/data").join(name)).unwrap()
    }

    /// What is made of `file`.
    pub(super) fn made(file: &[u8], keep: Keep, part: Option<Range<f64>>) -> Result<Vec<u8>> {
        let (stop, mut out) = (AtomicBool::new(false), Cursor::new(Vec::new()));
        let work = Work {
            stop: &stop,
            progress: &|done| assert!((0. ..=1.).contains(&done)),
        };
        let mut file = Cursor::new(file);
        let media = Media::read(&mut file)?;
        media.make(&mut file, &Make { keep, part }, &mut out, &work)?;
        Ok(out.into_inner())
    }

    /// Damages `file` in many ways, none of which may do worse than end with an error.
    pub(super) fn withstands(file: &[u8]) {
        for length in (0..file.len()).step_by(file.len() / 60 + 1) {
            let _ = made(&file[..length], Keep::All, Some(0.5..1.5));
        }
        let mut random = 1u32;
        let mut next = |below: usize| {
            random = random.wrapping_mul(0x915f_77f5).wrapping_add(1);
            (random >> 8) as usize % below
        };
        for _ in 0..600 {
            let mut file = file.to_vec();
            for _ in 0..3 {
                let at = next(file.len());
                file[at] = [0, 1, 0x7f, 0xff][next(4)];
            }
            for keep in [Keep::All, Keep::Sound(0)] {
                let _ = made(&file, keep, Some(0.5..1.5));
            }
        }
    }

    #[test]
    fn what_cannot_be_made_says_why() {
        let film = data("film.mp4");
        let none = made(&film, Keep::Sound(2), None);
        assert!(matches!(none, Err(Error::Nothing)));
        for part in [4.5..5., 2. ..2., 3. ..1., -1. ..1., f64::NAN..1.] {
            let none = made(&film, Keep::All, Some(part));
            assert!(matches!(none, Err(Error::Nothing)));
        }
        let page = made(b"<html>not a song</html>", Keep::All, None);
        assert!(matches!(page, Err(Error::Unsupported(_))));
        let short = made(&film[..film.len() / 2], Keep::All, None);
        assert!(matches!(short, Err(Error::Broken(_))));
    }

    #[test]
    fn only_videos_are_bound_to_places_to_start_at() {
        let starts = |name| Media::read(&mut Cursor::new(data(name))).unwrap().starts();
        for name in ["film.mp4", "film_pieces.mp4", "film.mkv"] {
            let (film, starts) = (data(name), starts(name));
            let film = Media::read(&mut Cursor::new(film)).unwrap();
            assert!(starts.len() > 1 && starts.is_sorted());
            for start in starts {
                assert_eq!(film.start(Keep::All, start), start);
                assert_eq!(film.start(Keep::All, start + 0.1), start);
            }
        }
        assert!(
            ["song.m4a", "song.mp3"]
                .iter()
                .all(|name| starts(name).is_empty())
        );
    }

    #[test]
    fn it_stops_when_told_to() {
        let mut file = Cursor::new(data("film.mp4"));
        let media = Media::read(&mut file).unwrap();
        let stop = AtomicBool::new(false);
        let work = Work {
            stop: &stop,
            progress: &|_| stop.store(true, Ordering::Relaxed),
        };
        let make = Make {
            keep: Keep::All,
            part: None,
        };
        let stopped = media.make(&mut file, &make, &mut Cursor::new(Vec::new()), &work);
        assert!(matches!(stopped, Err(Error::Stopped)));
    }
}
