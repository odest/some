//! One frame of a video as a picture, for the videos Windows has no thumbnails of: it can't read HEVC
//! before something for it is installed.

use std::{
    env, fs,
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicU64, Ordering::Relaxed},
    time::{Duration, Instant},
};

use super::mpv::{Event, Mpv};

/// How long a video may take.
const PATIENCE: Duration = Duration::from_secs(10);

/// A folder of its own for one picture, which is gone with it.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let count = COUNT.fetch_add(1, Relaxed);
        Self(env::temp_dir().join(format!("some-still-{}-{count}", process::id())))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

/// A frame of the video at `path` as a JPEG that is at most `side` pixels wide and high.
pub fn still(path: &Path, side: u32) -> Result<Vec<u8>, String> {
    let folder = Folder::new();
    let size = format!("lavfi=[scale={side}:{side}:force_original_aspect_ratio=decrease]");
    let mpv = Mpv::new(&[
        ("vo", "image"),
        ("vo-image-format", "jpg"),
        ("vo-image-outdir", &folder.0.to_string_lossy()),
        ("vf", &size),
        ("frames", "1"),
        // Past a black start, at the nearest frame that is whole by itself.
        ("start", "10%"),
        ("hr-seek", "no"),
        ("aid", "no"),
        ("sid", "no"),
        ("sub-auto", "no"),
        ("audio-file-auto", "no"),
        ("ytdl", "no"),
        ("load-scripts", "no"),
    ])?;
    mpv.command(0, &["loadfile", &path.to_string_lossy()])?;
    let start = Instant::now();
    loop {
        match mpv.wait(PATIENCE.saturating_sub(start.elapsed())) {
            Some(Event::Ended) => break,
            Some(Event::Failed(error)) => return Err(error),
            None if start.elapsed() >= PATIENCE => return Err("it takes too long".into()),
            _ => {}
        }
    }
    let files = fs::read_dir(&folder.0).map_err(|error| error.to_string())?;
    let file = files.flatten().next().ok_or("it has no frames")?;
    fs::read(file.path()).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "needs libmpv, and a video at SOME_VIDEO"]
    fn a_video_has_a_still() {
        let video = std::env::var("SOME_VIDEO").expect("a video's path");
        let start = Instant::now();
        let picture = still(Path::new(&video), 256).unwrap();
        let picture = image::load_from_memory(&picture).unwrap();
        println!(
            "{:?} took {:?}",
            picture.to_rgb8().dimensions(),
            start.elapsed()
        );
        assert_eq!(picture.width().max(picture.height()), 256);
        assert!(still(Path::new("no such file.mp4"), 256).is_err());
    }
}
