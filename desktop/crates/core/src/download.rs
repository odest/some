//! Saves videos and songs as files. They come through the same HLS streams as for playing: the
//! addresses of whole files break off after the first megabyte.

use std::{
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
    hls::{self, Part},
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
    /// The video in up to 1080p with its sound, as MP4
    Video,
}

/// Which track a part is of
#[derive(Clone, Copy, PartialEq, Eq)]
enum Of {
    Pictures,
    Sound,
}

impl YouTube {
    /// Saves `stream` at `path`, and says how far it has come, from 0 to 1. It ends with
    /// [`Error::Stopped`] once `stop` is set, and leaves what it has written.
    pub fn save(
        &self,
        stream: &Stream,
        saving: Saving,
        path: &Path,
        stop: &AtomicBool,
        progress: &dyn Fn(f32),
    ) -> Result<()> {
        if stream.live {
            return Err(Error::Unavailable("it is live".to_owned()));
        }
        let mut parts = self.parts(stream, saving, stop)?;
        let mut pictures = stream
            .tracks
            .to_save
            .as_ref()
            .map(|quality| Pictures::new(quality.width, quality.height));
        let mut sound = Sound::default();
        let file = BufWriter::with_capacity(1 << 20, File::create(path)?);
        let mut file = Mp4::new(file, saving == Saving::Sound)?;
        let length = |parts: &[(Of, Part)]| parts.iter().map(|(_, part)| part.seconds).sum::<f64>();
        let (whole, mut saved, mut done) = (length(&parts), 0., 0);

        for renewal in 0.. {
            let rest = &parts[done..];
            let take = |(of, part): &(Of, Part), bytes: Vec<u8>| {
                let (chunk, format) = match (of, &mut pictures) {
                    (Of::Pictures, Some(pictures)) => (pictures.read(&bytes)?, &pictures.format),
                    _ => (sound.read(&bytes)?, &sound.format),
                };
                if let Some(format) = format {
                    file.write(format, &chunk)?;
                }
                done += 1;
                saved += part.seconds;
                progress((saved / whole.max(1.)) as f32);
                Ok(())
            };
            match fetch(self.http(), rest, stop, take) {
                Err(Error::Status(status)) if renewal < RENEWALS => {
                    log::info!("a part of {} answered {status}, asking anew", stream.id);
                    let anew = self.parts(&self.stream(&stream.id)?, saving, stop)?;
                    if anew.len() != parts.len() {
                        return Err(Error::unreadable("it isn't the same video anymore"));
                    }
                    parts = anew;
                }
                Err(error) => return Err(error),
                Ok(()) => break,
            }
        }
        let file = file.finish()?;
        file.into_inner()
            .map_err(|error| error.into_error())?
            .sync_all()?;
        Ok(())
    }

    /// The parts to save of `stream`, in the order of the file: by when they start.
    fn parts(&self, stream: &Stream, saving: Saving, stop: &AtomicBool) -> Result<Vec<(Of, Part)>> {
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
                let quality = tracks.to_save.as_ref().filter(|it| !it.has_sound());
                let quality = quality.ok_or_else(none)?;
                let (pictures, sound) = tracks.urls(quality, None);
                let sound = sound.map(|sound| list(&sound)).transpose()?;
                let sound = sound.map(|sound| (Of::Sound, sound));
                let pictures = (Of::Pictures, list(&pictures)?);
                [Some(pictures), sound].into_iter().flatten().collect()
            }
        };
        let of = |(of, parts): (Of, Vec<Part>)| parts.into_iter().map(move |part| (of, part));
        let mut parts: Vec<(Of, Part)> = parts.into_iter().flat_map(of).collect();
        parts.sort_by(|(_, one), (_, other)| one.start.total_cmp(&other.start));
        Ok(parts)
    }
}

const AGENT: [(&str, &str); 1] = [("User-Agent", YouTube::STREAM_AGENT)];

/// Fetches some of `parts` at once, and gives them to `take` in their order.
fn fetch(
    http: &Http,
    parts: &[(Of, Part)],
    stop: &AtomicBool,
    mut take: impl FnMut(&(Of, Part), Vec<u8>) -> Result<()>,
) -> Result<()> {
    let over = AtomicBool::new(false);
    let stopped = || stop.load(Ordering::Relaxed) || over.load(Ordering::Relaxed);
    thread::scope(|scope| {
        // Each thread fetches every fifth part, and gets at most two ahead.
        let threads: Vec<mpsc::Receiver<Result<Vec<u8>>>> = (0..AT_ONCE)
            .map(|first| {
                let (send, fetched) = mpsc::sync_channel(1);
                let stopped = &stopped;
                scope.spawn(move || {
                    for (_, part) in parts.iter().skip(first).step_by(AT_ONCE) {
                        let part = patiently(http, &part.url, stopped);
                        let failed = part.is_err();
                        if send.send(part).is_err() || failed {
                            break;
                        }
                    }
                });
                fetched
            })
            .collect();
        let mut threads_in_turn = threads.iter().cycle();
        let result = parts.iter().try_for_each(|part| {
            let fetched = threads_in_turn.next().and_then(|thread| thread.recv().ok());
            take(part, fetched.unwrap_or(Err(Error::Stopped))?)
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
    fs::create_dir_all(folder)?;
    let name = file_name(name);
    let mut number = 1;
    let to = loop {
        let to = folder.join(match number {
            1 => format!("{name}.{ending}"),
            _ => format!("{name} ({number}).{ending}"),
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

    /// What is fetched of 12 parts, and how it ends.
    fn fetched(failing: &[(&'static str, u16)], stop: bool) -> (Vec<String>, Result<()>) {
        let server = a_server(failing);
        let part = |number: usize| Part {
            start: 0.,
            seconds: 1.,
            url: format!("{server}/{number}"),
        };
        let parts: Vec<(Of, Part)> = (0..12).map(|number| (Of::Sound, part(number))).collect();
        let mut taken = Vec::new();
        let take = |_: &(Of, Part), bytes: Vec<u8>| {
            taken.push(String::from_utf8(bytes).unwrap());
            Ok(())
        };
        let result = fetch(&Http::default(), &parts, &AtomicBool::new(stop), take);
        (taken, result)
    }

    #[test]
    fn parts_come_in_order_whatever_fails_on_the_way() {
        let numbers =
            |count: usize| -> Vec<String> { (0..count).map(|it| format!("/{it}")).collect() };
        assert_eq!(fetched(&[("/3", 503)], false), (numbers(12), Ok(())));
        // An address that doesn't work anymore isn't asked again.
        let ended = Err(Error::Status(403));
        assert_eq!(fetched(&[("/7", 403)], false), (numbers(7), ended));
        assert_eq!(fetched(&[], true), (numbers(0), Err(Error::Stopped)));
    }

    #[test]
    #[ignore = "asks YouTube"]
    fn youtube_still_answers_what_is_saved_this_way() {
        let youtube = YouTube::new(Http::default(), "US");
        // Or the video in $SAVE, which is then left in the folder there to look at
        let (id, folder, _gone) = match std::env::var("SAVE") {
            Ok(save) => {
                let (id, folder) = save.split_once(',').unwrap();
                (id.to_owned(), PathBuf::from(folder), None)
            }
            Err(_) => {
                let folder = Folder::new("saved");
                ("jNQXAC9IVRw".to_owned(), folder.0.clone(), Some(folder))
            }
        };
        fs::create_dir_all(&folder).unwrap();
        let stream = youtube.stream(&id).unwrap();
        for (saving, ending) in [(Saving::Sound, "m4a"), (Saving::Video, "mp4")] {
            let path = folder.join(format!("{id}.{ending}"));
            let start = std::time::Instant::now();
            let last = std::cell::Cell::new(0.);
            let progress = |now: f32| {
                assert!(now > last.get());
                last.set(now);
            };
            let stop = AtomicBool::new(false);
            youtube
                .save(&stream, saving, &path, &stop, &progress)
                .unwrap();
            assert!((last.get() - 1.).abs() < 0.001);
            let size = fs::metadata(&path).unwrap().len();
            println!("{ending}: {size} bytes in {:?}", start.elapsed());
            let length = read_tags(&path).unwrap().seconds.unwrap();
            assert!(length.abs_diff(stream.seconds.unwrap()) <= 1);
        }
    }
}
