use std::fmt;
use std::fs::File;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, PoisonError};

use some_core::media;

/// Why a file of the user couldn't be worked on. `reason` is for logs.
#[derive(Debug, uniffi::Error)]
pub enum MediaException {
    /// It is of a kind that can't be read.
    Unsupported { reason: String },
    /// It is damaged, or not all of it is there.
    Broken { reason: String },
    /// Nothing would be in the new file.
    Empty,
    /// There is no room left for the new file.
    Full,
    /// It couldn't be read or written.
    Failed { reason: String },
    /// It was told to stop.
    Stopped,
}

impl fmt::Display for MediaException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported { reason } | Self::Broken { reason } | Self::Failed { reason } => {
                f.write_str(reason)
            }
            Self::Empty => f.write_str("nothing would be left"),
            Self::Full => f.write_str("no room left"),
            Self::Stopped => f.write_str("stopped"),
        }
    }
}

impl From<media::Error> for MediaException {
    fn from(error: media::Error) -> Self {
        let reason = error.to_string();
        match error {
            media::Error::Unsupported(_) => Self::Unsupported { reason },
            media::Error::Broken(_) => Self::Broken { reason },
            media::Error::Nothing => Self::Empty,
            media::Error::Full => Self::Full,
            media::Error::Io(_) => Self::Failed { reason },
            media::Error::Stopped => Self::Stopped,
        }
    }
}

type Result<T> = std::result::Result<T, MediaException>;

/// The file that is open as `descriptor`, which is closed with it.
fn opened(descriptor: i32) -> Result<File> {
    crate::download::opened(descriptor).map_err(|error| MediaException::Failed {
        reason: error.to_string(),
    })
}

/// What a file holds.
#[derive(uniffi::Record)]
pub struct MediaAbout {
    pub seconds: f64,
    /// Whether it is a video
    pub pictures: bool,
    /// In the order of the file. A film can have one for each language.
    pub sounds: Vec<MediaSound>,
}

/// One of the sounds of a file.
#[derive(uniffi::Record)]
pub struct MediaSound {
    /// Two or three letters, such as "tr" or "tur"
    pub language: Option<String>,
    /// What the file calls it, such as "Commentary"
    pub name: Option<String>,
    pub channels: i32,
}

/// What of a file goes into the new one.
#[derive(Clone, Copy, uniffi::Enum)]
pub enum MediaKeep {
    All,
    /// One of its sounds alone, by its place in [`MediaAbout::sounds`]
    Sound {
        number: i32,
    },
    /// Everything but its sounds
    Silent,
}

impl From<MediaKeep> for media::Keep {
    fn from(keep: MediaKeep) -> Self {
        match keep {
            MediaKeep::All => Self::All,
            // None has the highest place, so a wrong one is an error.
            MediaKeep::Sound { number } => Self::Sound(number.try_into().unwrap_or(usize::MAX)),
            MediaKeep::Silent => Self::Silent,
        }
    }
}

/// The seconds of a file to keep.
#[derive(Clone, Copy, uniffi::Record)]
pub struct MediaPart {
    pub from: f64,
    pub until: f64,
}

/// How far the making of a file is, and what stops it.
#[derive(Default, uniffi::Object)]
pub struct MediaWork {
    stop: AtomicBool,
    /// How much is done, as the bits of a number from 0 to 1
    fraction: AtomicU32,
}

#[uniffi::export]
impl MediaWork {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self::default()
    }

    /// How much is done, from 0 to 1
    pub fn fraction(&self) -> f32 {
        f32::from_bits(self.fraction.load(Ordering::Relaxed))
    }

    /// Ends [`MediaFile::make`] with [`MediaException::Stopped`].
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// A song or a video of the user, to make something of. See `some_core::media`.
#[derive(uniffi::Object)]
pub struct MediaFile {
    media: media::Media,
    /// Only one thing at a time is made of it. The rest doesn't wait for that.
    file: Mutex<File>,
}

#[uniffi::export]
impl MediaFile {
    /// Finds out what the file that is open as `descriptor` holds. It is closed with this.
    #[uniffi::constructor]
    pub fn open(descriptor: i32) -> Result<Self> {
        let mut file = opened(descriptor)?;
        Ok(Self {
            media: media::Media::read(&mut file)?,
            file: Mutex::new(file),
        })
    }

    pub fn about(&self) -> MediaAbout {
        let about = self.media.about();
        let sounds = about.sounds.into_iter().map(|sound| MediaSound {
            language: sound.language,
            name: sound.name,
            channels: sound.channels.into(),
        });
        MediaAbout {
            seconds: about.seconds,
            pictures: about.pictures,
            sounds: sounds.collect(),
        }
    }

    /// Where a part that should start at `from` really does: a video can only start at some of its
    /// pictures. It is quick enough to be asked while the user is choosing.
    pub fn start(&self, keep: MediaKeep, from: f64) -> f64 {
        self.media.start(keep.into(), from)
    }

    /// Every place a part of a video can start at, the first one first. A song has none, as it can
    /// start anywhere.
    pub fn starts(&self) -> Vec<f64> {
        self.media.starts()
    }

    /// The ending of the name of what is made of it, such as "m4a"
    pub fn ending(&self, keep: MediaKeep) -> String {
        self.media.ending(keep.into()).into()
    }

    /// Writes a new file into the empty one that is open as `descriptor`, and closes it. All of it is
    /// kept without a `part`. If it fails, what was written is of no use.
    pub fn make(
        &self,
        keep: MediaKeep,
        part: Option<MediaPart>,
        descriptor: i32,
        work: &MediaWork,
    ) -> Result<()> {
        let mut out = opened(descriptor)?;
        let make = media::Make {
            keep: keep.into(),
            part: part.map(|part| part.from..part.until),
        };
        let work = media::Work {
            stop: &work.stop,
            progress: &|fraction| work.fraction.store(fraction.to_bits(), Ordering::Relaxed),
        };
        let mut file = self.file.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(self.media.make(&mut *file, &make, &mut out, &work)?)
    }
}

/// What a song says about itself, as far as it can be corrected.
#[derive(uniffi::Record)]
pub struct SongDetails {
    pub title: Option<String>,
    /// All of them, in one line
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub year: Option<i32>,
    /// Its number on the album
    pub track: Option<i32>,
}

impl From<media::Details> for SongDetails {
    fn from(details: media::Details) -> Self {
        Self {
            title: details.title,
            artist: details.artist,
            album: details.album,
            album_artist: details.album_artist,
            year: details.year.map(i32::from),
            track: details.track.and_then(|track| track.try_into().ok()),
        }
    }
}

impl From<SongDetails> for media::Details {
    fn from(details: SongDetails) -> Self {
        Self {
            title: details.title,
            artist: details.artist,
            album: details.album,
            album_artist: details.album_artist,
            year: details.year.and_then(|year| year.try_into().ok()),
            track: details.track.and_then(|track| track.try_into().ok()),
        }
    }
}

/// What becomes of the cover of a song.
#[derive(uniffi::Enum)]
pub enum SongCover {
    Keep,
    Remove,
    /// This JPEG or PNG takes its place.
    Replace {
        picture: Vec<u8>,
    },
}

/// What the song that is open as `descriptor` says about itself. The descriptor is closed.
#[uniffi::export]
pub fn song_details(descriptor: i32) -> Result<SongDetails> {
    Ok(media::Details::read(&mut opened(descriptor)?)?.into())
}

/// The cover in the song that is open as `descriptor`, which is closed.
#[uniffi::export]
pub fn song_cover(descriptor: i32) -> Result<Option<Vec<u8>>> {
    Ok(media::cover(&mut opened(descriptor)?)?)
}

/// Writes the song that is open as `descriptor` with these `details` into the empty file that is open
/// as `into` for reading and writing, and closes both. What it says beyond that stays.
#[uniffi::export]
pub fn correct_song(
    descriptor: i32,
    details: SongDetails,
    cover: SongCover,
    into: i32,
) -> Result<()> {
    let (mut song, mut into) = (opened(descriptor)?, opened(into)?);
    let cover = match &cover {
        SongCover::Keep => media::Cover::Keep,
        SongCover::Remove => media::Cover::Remove,
        SongCover::Replace { picture } => media::Cover::Replace(picture),
    };
    Ok(media::correct(
        &mut song,
        &details.into(),
        cover,
        &mut into,
    )?)
}
