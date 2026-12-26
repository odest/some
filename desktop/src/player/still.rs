//! What is in a file, to be looked at without playing it: one frame of a video, a strip of them, and
//! how loud a song is. mpv writes that to a folder as fast as it can.

use std::{
    env,
    fs::{self, File},
    io::{BufReader, Read},
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    time::{Duration, Instant},
};

use super::mpv::{Event, Mpv};

/// How long one frame may take.
const PATIENCE: Duration = Duration::from_secs(10);
/// How long a strip or a song may take, which can be hours long or on a slow disk.
const LONG_PATIENCE: Duration = Duration::from_secs(120);

/// A folder of its own for what mpv writes, which is gone with it.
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

/// Has mpv open the file at `path` with these `options` and tells `follow` what it does, until that
/// says that it is done.
fn go_through(
    path: &Path,
    options: &[(&str, &str)],
    patience: Duration,
    stop: &AtomicBool,
    mut follow: impl FnMut(&Mpv, &Event) -> Result<bool, String>,
) -> Result<(), String> {
    /// How soon it notices that it should stop
    const LOOKS: Duration = Duration::from_millis(100);
    let mut all = vec![
        ("sid", "no"),
        ("sub-auto", "no"),
        ("audio-file-auto", "no"),
        ("ytdl", "no"),
        ("load-scripts", "no"),
    ];
    all.extend(options);
    let mpv = Mpv::new(&all)?;
    mpv.command(0, &["loadfile", &path.to_string_lossy()])?;
    let start = Instant::now();
    loop {
        match mpv.wait(LOOKS) {
            Some(Event::Failed(error)) => return Err(error),
            Some(event) if follow(&mpv, &event)? => return Ok(()),
            _ if stop.load(Relaxed) => return Err("it was told to stop".into()),
            _ if start.elapsed() >= patience => return Err("it takes too long".into()),
            _ => {}
        }
    }
}

/// What has mpv write the frames it comes to into `folder` as JPEGs, scaled to what FFmpeg calls
/// `size`. It goes to those that are whole by themselves, which is much quicker.
fn as_pictures<'a>(folder: &'a str, scale: &'a str) -> Vec<(&'a str, &'a str)> {
    vec![
        ("vo", "image"),
        ("vo-image-format", "jpg"),
        ("vo-image-outdir", folder),
        ("vf", scale),
        ("hr-seek", "no"),
        ("aid", "no"),
    ]
}

/// A frame of the video at `path` as a JPEG that is at most `side` pixels wide and high, for the
/// videos Windows has no thumbnails of: it can't read HEVC before something for it is installed.
pub fn still(path: &Path, side: u32) -> Result<Vec<u8>, String> {
    let folder = Folder::new();
    let into = folder.0.to_string_lossy();
    let scale = format!("lavfi=[scale={side}:{side}:force_original_aspect_ratio=decrease]");
    let mut options = as_pictures(&into, &scale);
    // Past a black start.
    options.extend([("frames", "1"), ("start", "10%")]);
    let never = AtomicBool::new(false);
    go_through(path, &options, PATIENCE, &never, |_, event| {
        Ok(matches!(event, Event::Ended))
    })?;
    let mut files = fs::read_dir(&folder.0).map_err(|error| error.to_string())?;
    let file = files
        .next()
        .and_then(Result::ok)
        .ok_or("it has no frames")?;
    fs::read(file.path()).map_err(|error| error.to_string())
}

/// Tells `each` the frames of the video at `path` around these `times` as JPEGs that are `height`
/// pixels high, one after the other.
pub fn strip(
    path: &Path,
    times: &[f64],
    height: u32,
    stop: &AtomicBool,
    mut each: impl FnMut(Vec<u8>),
) -> Result<(), String> {
    let Some(first) = times.first() else {
        return Ok(());
    };
    let folder = Folder::new();
    let into = folder.0.to_string_lossy();
    let (scale, first) = (format!("lavfi=[scale=-2:{height}]"), first.to_string());
    let mut options = as_pictures(&into, &scale);
    options.extend([("pause", "yes"), ("keep-open", "yes"), ("start", &first)]);
    let read = |number: usize| {
        // mpv numbers them.
        let file = folder.0.join(format!("{number:08}.jpg"));
        fs::read(file).map_err(|error| error.to_string())
    };
    let mut there = 0;
    go_through(path, &options, LONG_PATIENCE, stop, |mpv, event| {
        if !matches!(event, Event::Restarted) {
            return Ok(matches!(event, Event::Ended));
        }
        // It has begun with this one. Those before are written.
        if there > 0 {
            each(read(there)?);
        }
        there += 1;
        if let Some(time) = times.get(there) {
            mpv.command(0, &["seek", &time.to_string(), "absolute+keyframes"])?;
        }
        Ok(there == times.len())
    })?;
    // mpv is gone by now, after it has written the last one.
    each(read(there)?);
    Ok(())
}

/// How loud the song at `path` is in each of `count` parts of it that are as long as each other, from
/// 0 to 1, which its loudest part has.
pub fn loudness(path: &Path, count: usize, stop: &AtomicBool) -> Result<Vec<f32>, String> {
    let folder = Folder::new();
    let failed = |error: std::io::Error| error.to_string();
    fs::create_dir_all(&folder.0).map_err(failed)?;
    let sound = folder.0.join("sound");
    let options = [
        ("vid", "no"),
        ("ao", "pcm"),
        ("ao-pcm-file", &*sound.to_string_lossy()),
        ("ao-pcm-waveheader", "no"),
        // Much less than one hears, but as loud.
        ("audio-format", "s16"),
        ("audio-channels", "mono"),
        ("audio-samplerate", "8000"),
    ];
    go_through(path, &options, LONG_PATIENCE, stop, |_, event| {
        Ok(matches!(event, Event::Ended))
    })?;
    let file = File::open(&sound).map_err(failed)?;
    let samples = file.metadata().map_err(failed)?.len() / 2;
    let mut file = BufReader::with_capacity(1 << 16, file);
    let mut parts = Vec::with_capacity(count);
    let mut sample = [0; 2];
    for part in 0..count as u64 {
        let length = samples * (part + 1) / count as u64 - samples * part / count as u64;
        let mut power = 0.;
        for _ in 0..length {
            file.read_exact(&mut sample).map_err(failed)?;
            power += f64::from(i16::from_le_bytes(sample)).powi(2);
        }
        parts.push((power / length.max(1) as f64).sqrt() as f32);
    }
    let loudest = parts.iter().copied().fold(0., f32::max);
    if loudest > 0. {
        parts.iter_mut().for_each(|part| *part /= loudest);
    }
    Ok(parts)
}

#[cfg(test)]
mod tests {
    use super::*;

    static NEVER: AtomicBool = AtomicBool::new(false);

    fn file(name: &str) -> PathBuf {
        std::env::var_os(name).expect("a file's path").into()
    }

    #[test]
    #[ignore = "needs libmpv, and a video at SOME_VIDEO"]
    fn a_video_has_a_still() {
        let start = Instant::now();
        let picture = still(&file("SOME_VIDEO"), 256).unwrap();
        let picture = image::load_from_memory(&picture).unwrap();
        println!(
            "{:?} took {:?}",
            picture.to_rgb8().dimensions(),
            start.elapsed()
        );
        assert_eq!(picture.width().max(picture.height()), 256);
        assert!(still(Path::new("no such file.mp4"), 256).is_err());
    }

    #[test]
    #[ignore = "needs libmpv, and a video at SOME_VIDEO that is SOME_SECONDS long"]
    fn a_video_has_a_strip() {
        let seconds: f64 = std::env::var("SOME_SECONDS").unwrap().parse().unwrap();
        let times: Vec<f64> = (0..20)
            .map(|at| seconds * (at as f64 + 0.5) / 20.)
            .collect();
        let (start, mut frames) = (Instant::now(), Vec::new());
        strip(&file("SOME_VIDEO"), &times, 128, &NEVER, |frame| {
            println!("after {:?}", start.elapsed());
            frames.push(frame);
        })
        .unwrap();
        let sizes: Vec<_> = frames
            .iter()
            .map(|frame| image::load_from_memory(frame).unwrap().height())
            .collect();
        assert_eq!(sizes, [128; 20]);
        if let Some(folder) = std::env::var_os("SOME_FRAMES").map(PathBuf::from) {
            for (index, frame) in frames.iter().enumerate() {
                fs::write(folder.join(format!("{index:02}.jpg")), frame).unwrap();
            }
        }
        let stop = AtomicBool::new(true);
        assert!(strip(&file("SOME_VIDEO"), &times, 128, &stop, |_| {}).is_err());
    }

    #[test]
    #[ignore = "needs libmpv, and a song at SOME_SONG"]
    fn a_song_is_loud_and_quiet() {
        let start = Instant::now();
        let parts = loudness(&file("SOME_SONG"), 480, &NEVER).unwrap();
        println!("{:.2?} took {:?}", &parts[..40], start.elapsed());
        assert_eq!(parts.len(), 480);
        assert_eq!(parts.iter().copied().fold(0., f32::max), 1.);
        assert!(loudness(Path::new("no such file.mp3"), 480, &NEVER).is_err());
    }
}
