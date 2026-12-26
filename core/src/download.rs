//! Saves videos and songs as files. They come through the same HLS streams as for playing: the
//! addresses of whole files break off after the first megabyte.

use std::{
    ffi::OsStr,
    fs::{self, File},
    io::{self, BufWriter},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

use crate::{
    Error, Http, Result,
    hls::{self, Part, Quality},
    mp4::Mp4,
    segments::{Pictures, Sound},
    youtube::{Stream, YouTube},
};

/// How many parts are fetched at once
const AT_ONCE: usize = 5;
/// How many times the addresses of a stream are asked for again, as they stop working after some
/// hours
const RENEWALS: u32 = 3;
/// The seconds to wait before asking for a part again. Together they outlast a short loss of the
/// connection.
const WAITS: [u64; 5] = [1, 2, 4, 8, 16];

/// What to save of a video.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Saving {
    /// Its sound alone, as M4A
    Sound,
    /// The video with its sound, as MP4, in the quality [`hls::Tracks::save_at_most`] chose
    Video,
}

/// Which track a part is of
#[derive(Clone, Copy, PartialEq, Eq)]
enum Of {
    Pictures,
    Sound,
}

/// A part to save, and where it is kept once it has come.
struct Piece {
    of: Of,
    part: Part,
    kept: Option<PathBuf>,
}

impl Piece {
    /// Its bytes, which may have come before.
    fn bytes(&self, http: &Http, stopped: &dyn Fn() -> bool) -> Result<Vec<u8>> {
        let Some(kept) = &self.kept else {
            return patiently(http, &self.part.url, stopped);
        };
        if stopped() {
            return Err(Error::Stopped);
        }
        if let Ok(bytes) = fs::read(kept) {
            return Ok(bytes);
        }
        let bytes = patiently(http, &self.part.url, stopped)?;
        // Kept whole or not at all, even if the app ends right now
        let coming = kept.with_extension("new");
        fs::write(&coming, &bytes)?;
        fs::rename(&coming, kept)?;
        Ok(bytes)
    }
}

impl YouTube {
    /// Writes `stream` into `file`, which is empty, and says how far it has come, from 0 to 1. What
    /// the folder `kept` has of it isn't fetched, and what is fetched is kept there. It ends with
    /// [`Error::Stopped`] once `stop` is set, and leaves what it has written.
    pub fn save(
        &self,
        stream: &Stream,
        saving: Saving,
        file: File,
        kept: Option<&Path>,
        stop: &AtomicBool,
        progress: &dyn Fn(f32),
    ) -> Result<()> {
        let mut pictures = stream
            .tracks
            .saved
            .as_ref()
            .map(|quality| Pictures::new(quality.width, quality.height));
        let mut sound = Sound::default();
        let file = BufWriter::with_capacity(1 << 20, file);
        let mut file = Mp4::new(file, saving == Saving::Sound)?;
        self.each(stream, saving, kept, stop, progress, |of, bytes| {
            let (chunk, format) = match (of, &mut pictures) {
                (Of::Pictures, Some(pictures)) => (pictures.read(&bytes)?, &pictures.format),
                _ => (sound.read(&bytes)?, &sound.format),
            };
            match format {
                Some(format) => Ok(file.write(format, &chunk)?),
                None => Ok(()),
            }
        })?;
        let file = file.finish()?;
        file.into_inner()
            .map_err(|error| error.into_error())?
            .sync_all()?;
        Ok(())
    }

    /// Fetches into the folder `kept` what it doesn't have of `stream` yet, for [`Self::save`] to
    /// write a file from. One that was cut short goes on where it was.
    pub fn keep(
        &self,
        stream: &Stream,
        saving: Saving,
        kept: &Path,
        stop: &AtomicBool,
        progress: &dyn Fn(f32),
    ) -> Result<()> {
        fs::create_dir_all(kept)?;
        self.each(stream, saving, Some(kept), stop, progress, |_, _| Ok(()))
    }

    /// Gives the parts of `stream` to `take` in the order of the file.
    fn each(
        &self,
        stream: &Stream,
        saving: Saving,
        kept: Option<&Path>,
        stop: &AtomicBool,
        progress: &dyn Fn(f32),
        mut take: impl FnMut(Of, Vec<u8>) -> Result<()>,
    ) -> Result<()> {
        if stream.live {
            return Err(Error::Unavailable("it is live".to_owned()));
        }
        let mut pieces = self.pieces(stream, saving, kept, stop)?;
        let whole: f64 = pieces.iter().map(|piece| piece.part.seconds).sum();
        let (mut saved, mut done) = (0., 0);
        for renewal in 0.. {
            let rest = &pieces[done..];
            let take = |piece: &Piece, bytes: Vec<u8>| {
                take(piece.of, bytes)?;
                done += 1;
                saved += piece.part.seconds;
                progress((saved / whole.max(1.)) as f32);
                Ok(())
            };
            match fetch(self.http(), rest, stop, take) {
                Err(Error::Status(status)) if renewal < RENEWALS => {
                    log::info!("a part of {} answered {status}, asking anew", stream.id);
                    let mut again = self.stream(&stream.id)?;
                    let same = |quality: &Quality| (quality.name(), quality.is_h264());
                    let quality = stream.tracks.saved.as_ref();
                    if let Some(quality) = quality {
                        again.tracks.save_at_most(quality.lines());
                    }
                    let is_same = again.tracks.saved.as_ref().map(same) == quality.map(same);
                    let anew = self.pieces(&again, saving, kept, stop)?;
                    if !is_same || anew.len() != pieces.len() {
                        return Err(Error::unreadable("it isn't the same video anymore"));
                    }
                    pieces = anew;
                }
                Err(error) => return Err(error),
                Ok(()) => break,
            }
        }
        Ok(())
    }

    /// The parts to save of `stream`, in the order of the file: by when they start.
    fn pieces(
        &self,
        stream: &Stream,
        saving: Saving,
        kept: Option<&Path>,
        stop: &AtomicBool,
    ) -> Result<Vec<Piece>> {
        let tracks = &stream.tracks;
        let stopped = || stop.load(Ordering::Relaxed);
        let list = |url: &str| -> Result<Vec<Part>> {
            let list = patiently(self.http(), url, &stopped)?;
            let parts = hls::parts(&String::from_utf8_lossy(&list));
            if parts.is_empty() {
                return Err(Error::unreadable("a stream without parts"));
            }
            Ok(parts)
        };
        let none = || Error::unreadable("nothing that can be saved");
        let parts = match saving {
            Saving::Sound => vec![(Of::Sound, list(tracks.sound_url(None).ok_or_else(none)?)?)],
            Saving::Video => {
                let quality = tracks.saved.as_ref().ok_or_else(none)?;
                let (pictures, sound) = tracks.urls(quality, None);
                let sound = sound.map(|sound| list(&sound)).transpose()?;
                let sound = sound.map(|sound| (Of::Sound, sound));
                let pictures = (Of::Pictures, list(&pictures)?);
                [Some(pictures), sound].into_iter().flatten().collect()
            }
        };
        let quality = tracks.saved.as_ref().map(Quality::name);
        let pieces = |(of, parts): (Of, Vec<Part>)| {
            // Parts of another quality, or cut elsewhere, don't fit together.
            let track = match of {
                Of::Pictures => quality.clone().unwrap_or_default(),
                Of::Sound => "sound".to_owned(),
            };
            let track = format!("{track}-{}", parts.len());
            parts
                .into_iter()
                .enumerate()
                .map(move |(number, part)| Piece {
                    of,
                    part,
                    kept: kept.map(|kept| kept.join(format!("{track}-{number}"))),
                })
        };
        let mut pieces: Vec<Piece> = parts.into_iter().flat_map(pieces).collect();
        pieces.sort_by(|one, other| one.part.start.total_cmp(&other.part.start));
        Ok(pieces)
    }
}

const AGENT: [(&str, &str); 1] = [("User-Agent", YouTube::STREAM_AGENT)];

/// Fetches some of `pieces` at once, and gives them to `take` in their order.
fn fetch(
    http: &Http,
    pieces: &[Piece],
    stop: &AtomicBool,
    mut take: impl FnMut(&Piece, Vec<u8>) -> Result<()>,
) -> Result<()> {
    let over = AtomicBool::new(false);
    let stopped = || stop.load(Ordering::Relaxed) || over.load(Ordering::Relaxed);
    thread::scope(|scope| {
        // Each thread fetches every fifth part, and keeps one until it is taken. In 4K one can have
        // more than 20 MB.
        let threads: Vec<mpsc::Receiver<Result<Vec<u8>>>> = (0..AT_ONCE)
            .map(|first| {
                let (send, fetched) = mpsc::sync_channel(0);
                let stopped = &stopped;
                scope.spawn(move || {
                    for piece in pieces.iter().skip(first).step_by(AT_ONCE) {
                        let bytes = piece.bytes(http, stopped);
                        let failed = bytes.is_err();
                        if send.send(bytes).is_err() || failed {
                            break;
                        }
                    }
                });
                fetched
            })
            .collect();
        let mut threads_in_turn = threads.iter().cycle();
        let result = pieces.iter().try_for_each(|piece| {
            let fetched = threads_in_turn.next().and_then(|thread| thread.recv().ok());
            take(piece, fetched.unwrap_or(Err(Error::Stopped))?)
        });
        // The threads end when nobody listens anymore, and don't read to the end before that.
        over.store(true, Ordering::Relaxed);
        drop(threads);
        result
    })
}

/// The bytes at `url`, asked for again if the connection or the server fails.
fn patiently(http: &Http, url: &str, stopped: &dyn Fn() -> bool) -> Result<Vec<u8>> {
    let mut waits = WAITS.iter();
    loop {
        let answer = http.unless(url, &AGENT, stopped);
        let is_passing = match &answer {
            Err(Error::Network(_)) => true,
            Err(Error::Status(status)) => *status == 429 || *status >= 500,
            _ => false,
        };
        let Some(wait) = waits.next().filter(|_| is_passing) else {
            return answer;
        };
        for _ in 0..wait * 10 {
            if stopped() {
                return Err(Error::Stopped);
            }
            thread::sleep(Duration::from_millis(100));
        }
    }
}

/// `name` as the name of a file, without what Windows doesn't allow in one.
fn file_name(name: &str) -> String {
    const LONGEST: usize = 120;
    let allowed = |letter: char| match letter {
        '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
        letter if letter.is_control() => '_',
        letter => letter,
    };
    let name: String = name.trim().chars().map(allowed).take(LONGEST).collect();
    let name = name.trim_end_matches([' ', '.']);
    let start = name.split('.').next().unwrap_or_default().trim_end();
    let numbered = |device: &str| {
        let number = start.get(3..).unwrap_or_default();
        start
            .get(..3)
            .is_some_and(|start| start.eq_ignore_ascii_case(device))
            && matches!(number.as_bytes(), [b'1'..=b'9'])
    };
    let is_device = ["con", "prn", "aux", "nul"]
        .iter()
        .any(|device| start.eq_ignore_ascii_case(device));
    if name.is_empty() {
        "Some".to_owned()
    } else if is_device || numbered("com") || numbered("lpt") {
        // Windows takes these for devices.
        format!("_{name}")
    } else {
        name.to_owned()
    }
}

/// Moves the file `from` into `folder` as `name`, with a number after it if there is one already.
/// It is made if it isn't there. Says where the file is now.
pub fn place(from: &Path, folder: &Path, name: &str, ending: &str) -> io::Result<PathBuf> {
    put(from, folder, &file_name(name), &format!(".{ending}"))
}

/// As [`place`], for a file whose `name` can stay as it is, with its ending if it has one.
pub fn place_file(from: &Path, folder: &Path, name: &str) -> io::Result<PathBuf> {
    let ending = Path::new(name).extension().and_then(OsStr::to_str);
    let ending = ending.map_or(0, |ending| ending.len() + 1);
    let (name, ending) = name.split_at(name.len() - ending);
    put(from, folder, name, ending)
}

fn put(from: &Path, folder: &Path, name: &str, ending: &str) -> io::Result<PathBuf> {
    fs::create_dir_all(folder)?;
    let mut number = 1;
    let to = loop {
        let to = folder.join(match number {
            1 => format!("{name}{ending}"),
            _ => format!("{name} ({number}){ending}"),
        });
        // Taking the name first, so that two files that end together don't get the same one
        match File::create_new(&to) {
            Ok(_) => break to,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => number += 1,
            Err(error) => return Err(error),
        }
    };
    // A file can't be moved to another drive, only copied.
    let moved = fs::rename(from, &to).or_else(|_| {
        fs::copy(from, &to)?;
        fs::remove_file(from)
    });
    if let Err(error) = moved {
        _ = fs::remove_file(&to);
        return Err(error);
    }
    Ok(to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Tags, read_cover, read_tags, write_tags};

    /// A folder for one test, gone with it.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let name = format!("some-{name}-{}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn names_fit_windows() {
        assert_eq!(
            file_name("AC/DC - T.N.T.: \"Live\"?"),
            "AC_DC - T.N.T._ _Live__"
        );
        assert_eq!(file_name(" ... "), "Some");
        assert_eq!(file_name("Aux"), "_Aux");
        assert_eq!(file_name("com1.txt"), "_com1.txt");
        assert_eq!(file_name("Común"), "Común");
        assert_eq!(file_name(&"ş".repeat(300)).chars().count(), 120);
    }

    #[test]
    fn files_with_one_name_are_numbered() {
        let folder = Folder::new("place");
        let to = folder.0.join("Music");
        for (content, name) in [
            ("a", "Song.m4a"),
            ("b", "Song (2).m4a"),
            ("c", "Song (3).m4a"),
        ] {
            let from = folder.0.join("part");
            fs::write(&from, content).unwrap();
            assert_eq!(place(&from, &to, "Song", "m4a").unwrap(), to.join(name));
            assert!(!from.exists());
            assert_eq!(fs::read_to_string(to.join(name)).unwrap(), content);
        }
        assert!(place(&folder.0.join("gone"), &to, "Other", "m4a").is_err());

        for name in [
            "a.tar.gz",
            "a.tar (2).gz",
            "none",
            "none (2)",
            ".dot",
            ".dot (2)",
        ] {
            let from = folder.0.join("part");
            fs::write(&from, "file").unwrap();
            let asked = name.replace(" (2)", "");
            assert_eq!(place_file(&from, &to, &asked).unwrap(), to.join(name));
        }
        assert!(!to.join("Other.m4a").exists());
    }

    #[test]
    fn a_saved_song_says_what_it_is() {
        let folder = Folder::new("song");
        let path = folder.0.join("song.m4a");
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
        let mut sound = Sound::default();
        let mut file = Mp4::new(File::create(&path).unwrap(), true).unwrap();
        let part = fs::read(data.join("sound.aac")).unwrap();
        for _ in 0..8 {
            let chunk = sound.read(&part).unwrap();
            file.write(sound.format.as_ref().unwrap(), &chunk).unwrap();
        }
        file.finish().unwrap();
        let text = |text: &str| Some(text.to_owned());
        let tags = Tags {
            title: text("Kısa Şarkı"),
            artist: text("One, Two"),
            album: text("An album"),
            ..Tags::default()
        };
        let cover = read_cover(&data.join("song.mp3")).unwrap();
        let before = fs::read(&path).unwrap();
        write_tags(&path, &tags, Some(&cover)).unwrap();
        let read = read_tags(&path).unwrap();
        assert_eq!(
            (read.title, read.artist, read.album),
            (tags.title, tags.artist, tags.album)
        );
        // 96 frames of 1024 samples
        assert_eq!(read.seconds, Some(2));
        assert_eq!(read_cover(&path), Some(cover));

        // The sound is where it was.
        let after = fs::read(&path).unwrap();
        let media = before.len().min(4096);
        assert_eq!(before[..media], after[..media]);
    }

    /// Answers each address with its path, and those in `failing` with the status they are paired
    /// with, once. Says where it is.
    fn a_server(failing: &[(&'static str, u16)]) -> String {
        use std::io::{BufRead, BufReader, Write};
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", server.local_addr().unwrap());
        let failing = std::sync::Arc::new(std::sync::Mutex::new(failing.to_vec()));
        thread::spawn(move || {
            for connection in server.incoming().flatten() {
                let failing = failing.clone();
                thread::spawn(move || {
                    let mut lines = BufReader::new(&connection).lines();
                    let first = lines.next().unwrap().unwrap();
                    let path = first.split(' ').nth(1).unwrap().to_owned();
                    while lines
                        .next()
                        .is_some_and(|line| line.is_ok_and(|line| !line.is_empty()))
                    {
                    }
                    let mut failing = failing.lock().unwrap();
                    let fails = failing.iter().position(|(failing, _)| *failing == path);
                    let status = fails.map_or(200, |at| failing.remove(at).1);
                    let length = path.len();
                    let head = format!(
                        "HTTP/1.1 {status} .\r\nContent-Length: {length}\r\nConnection: close"
                    );
                    _ = write!(&connection, "{head}\r\n\r\n{path}");
                });
            }
        });
        address
    }

    /// What is fetched of 12 parts, and how it ends. Parts are kept in the folder `kept`.
    fn fetched(
        failing: &[(&'static str, u16)],
        stop: bool,
        kept: Option<&Path>,
    ) -> (Vec<String>, Result<()>) {
        let server = a_server(failing);
        let piece = |number: usize| Piece {
            of: Of::Sound,
            part: Part {
                start: 0.,
                seconds: 1.,
                url: format!("{server}/{number}"),
            },
            kept: kept.map(|kept| kept.join(number.to_string())),
        };
        let pieces: Vec<Piece> = (0..12).map(piece).collect();
        let mut taken = Vec::new();
        let take = |_: &Piece, bytes: Vec<u8>| {
            taken.push(String::from_utf8(bytes).unwrap());
            Ok(())
        };
        let result = fetch(&Http::default(), &pieces, &AtomicBool::new(stop), take);
        (taken, result)
    }

    #[test]
    fn parts_come_in_order_whatever_fails_on_the_way() {
        let numbers =
            |count: usize| -> Vec<String> { (0..count).map(|it| format!("/{it}")).collect() };
        assert_eq!(fetched(&[("/3", 503)], false, None), (numbers(12), Ok(())));
        // An address that doesn't work anymore isn't asked again.
        let ended = Err(Error::Status(403));
        assert_eq!(fetched(&[("/7", 403)], false, None), (numbers(7), ended));
        assert_eq!(fetched(&[], true, None), (numbers(0), Err(Error::Stopped)));
    }

    #[test]
    fn what_was_cut_short_goes_on_where_it_was() {
        let folder = Folder::new("kept");
        let numbers: Vec<String> = (0..12).map(|it| format!("/{it}")).collect();
        let (taken, ended) = fetched(&[("/7", 403)], false, Some(&folder.0));
        assert_eq!((taken.len(), ended), (7, Err(Error::Status(403))));

        // Those that came aren't asked for again, or these would be missing.
        let gone: Vec<(&str, u16)> = vec![("/0", 403), ("/3", 403), ("/6", 403)];
        let all = fetched(&gone, false, Some(&folder.0));
        assert_eq!(all, (numbers, Ok(())));
    }

    #[test]
    #[ignore = "asks YouTube"]
    fn youtube_still_answers_what_is_saved_this_way() {
        let youtube = YouTube::new(Http::default(), "US");
        // Or the video in $SAVE, which is then left in the folder there to look at, in the most lines
        // named after that
        let (id, folder, lines, _gone) = match std::env::var("SAVE") {
            Ok(save) => {
                let mut save = save.split(',');
                let mut next = || save.next().map(str::to_owned);
                let (id, folder) = (next().unwrap(), next().unwrap().into());
                (id, folder, next(), None)
            }
            Err(_) => {
                let folder = Folder::new("saved");
                let id = "jNQXAC9IVRw".to_owned();
                (id, folder.0.clone(), None, Some(folder))
            }
        };
        fs::create_dir_all(&folder).unwrap();
        let mut stream = youtube.stream(&id).unwrap();
        if let Some(lines) = lines {
            stream.tracks.save_at_most(lines.parse().unwrap());
        }
        for (saving, ending) in [(Saving::Sound, "m4a"), (Saving::Video, "mp4")] {
            let path = folder.join(format!("{id}.{ending}"));
            let start = std::time::Instant::now();
            let last = std::cell::Cell::new(0.);
            let progress = |now: f32| {
                assert!(now >= last.get());
                last.set(now);
            };
            let stop = AtomicBool::new(false);
            // A video goes through its kept parts, as on Android.
            let kept = (saving == Saving::Video).then(|| folder.join("kept"));
            if let Some(kept) = &kept {
                youtube
                    .keep(&stream, saving, kept, &stop, &progress)
                    .unwrap();
                assert!((last.replace(0.) - 1.).abs() < 0.001);
            }
            let file = File::create(&path).unwrap();
            youtube
                .save(&stream, saving, file, kept.as_deref(), &stop, &progress)
                .unwrap();
            assert!((last.get() - 1.).abs() < 0.001);
            let size = fs::metadata(&path).unwrap().len();
            println!("{ending}: {size} bytes in {:?}", start.elapsed());
            let length = read_tags(&path).unwrap().seconds.unwrap();
            assert!(length.abs_diff(stream.seconds.unwrap()) <= 1);
        }
    }
}
