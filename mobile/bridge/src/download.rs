use std::fs::File;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use some_core::youtube::{Stream, YouTube};
use some_core::{Error, Saving as CoreSaving};

use crate::{Core, Result};

/// What to save of a video.
#[derive(Clone, Copy, uniffi::Enum)]
pub enum Saving {
    /// Its sound alone, as M4A
    Sound,
    /// The video in up to 1080p with its sound, as MP4
    Video,
}

/// A video or a song on its way to a file. Its parts are fetched into a folder, and once all are
/// there, written into the file.
#[derive(uniffi::Object)]
pub struct Download {
    youtube: YouTube,
    stream: Stream,
    saving: CoreSaving,
    stop: AtomicBool,
    /// How much has come, as the bits of a number from 0 to 1
    fraction: AtomicU32,
}

#[uniffi::export]
impl Core {
    /// The video or song `id`, ready to be fetched.
    pub fn download(&self, id: &str, saving: Saving) -> Result<Arc<Download>> {
        Ok(Arc::new(Download {
            youtube: self.youtube.clone(),
            stream: self.youtube.stream(id)?,
            saving: match saving {
                Saving::Sound => CoreSaving::Sound,
                Saving::Video => CoreSaving::Video,
            },
            stop: AtomicBool::new(false),
            fraction: AtomicU32::new(0),
        }))
    }
}

#[uniffi::export]
impl Download {
    pub fn title(&self) -> String {
        self.stream.title.clone()
    }

    /// Whether it is live, which can't be saved.
    pub fn live(&self) -> bool {
        self.stream.live
    }

    /// Fetches what `folder` doesn't have of it yet, so one that was cut short goes on.
    pub fn fetch(&self, folder: &str) -> Result<()> {
        let progress = |fraction: f32| {
            self.fraction.store(fraction.to_bits(), Ordering::Relaxed);
        };
        let folder = Path::new(folder);
        Ok(self
            .youtube
            .keep(&self.stream, self.saving, folder, &self.stop, &progress)?)
    }

    /// How much [`Self::fetch`] has of it, from 0 to 1.
    pub fn fraction(&self) -> f32 {
        f32::from_bits(self.fraction.load(Ordering::Relaxed))
    }

    /// Writes what is in `folder` into the empty file that is open as `descriptor`, and closes it.
    pub fn write(&self, folder: &str, descriptor: i32) -> Result<()> {
        let (file, folder) = (opened(descriptor)?, Some(Path::new(folder)));
        Ok(self
            .youtube
            .save(&self.stream, self.saving, file, folder, &self.stop, &|_| {})?)
    }

    /// Ends what it is doing with [`CoreException::Stopped`](crate::CoreException::Stopped).
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[cfg(unix)]
pub(crate) fn opened(descriptor: i32) -> std::result::Result<File, Error> {
    use std::os::fd::FromRawFd;
    // SAFETY: the app gives away a descriptor nothing else uses.
    Ok(unsafe { File::from_raw_fd(descriptor) })
}

/// Only so that this crate can be checked on Windows.
#[cfg(not(unix))]
pub(crate) fn opened(_: i32) -> std::result::Result<File, Error> {
    Err(Error::Unreadable("no descriptors here".into()))
}
