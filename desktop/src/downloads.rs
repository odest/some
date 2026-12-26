//! Songs and videos that are saved to the computer, several of them at once.

use std::{
    collections::HashMap,
    fs,
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
    time::Duration,
};

use async_channel::{Receiver, Sender};
use gpui_kit::*;
use some_core::{
    Error, Saving, Tags,
    music::{Song, names},
    place, write_tags,
    youtube::Stream,
};

use crate::{
    app::{Dialog, SomeApp},
    feeds::away,
    language::texts,
    media::{Items, Media},
    pictures::largest,
    settings::QUALITIES,
    source::{Services, Source},
};

/// How many are saved at the same time. The others wait.
const AT_ONCE: usize = 3;
/// The seconds to wait before asking again what something is, or where its stream is
const WAITS: [u64; 2] = [2, 5];

/// What waits to be saved or is being saved, with how far it has come. Something is saved as the
/// same thing only once at a time.
#[derive(Clone, Default)]
pub struct Running(HashMap<(String, Saving), Download>);

#[derive(Clone)]
struct Download {
    /// From 0 to 1
    progress: f32,
    stop: Arc<AtomicBool>,
}

impl Running {
    /// How far `media` has come, as whatever it is saved.
    pub fn progress(&self, media: &Media) -> Option<f32> {
        if self.0.is_empty() {
            return None;
        }
        let one = |saving| Some(self.0.get(&(media.id().to_owned(), saving))?.progress);
        one(Saving::Sound).or_else(|| one(Saving::Video))
    }

    /// Whether every one of `items` is being saved so.
    pub fn holds(&self, items: &[Media], saving: Saving) -> bool {
        let holds = |media: &Media| self.0.contains_key(&(media.id().to_owned(), saving));
        !items.is_empty() && items.iter().all(holds)
    }
}

pub struct Downloads {
    pub running: Rc<Running>,
    /// Holds something for each one that has its turn
    turns: (Sender<()>, Receiver<()>),
}

impl Default for Downloads {
    fn default() -> Self {
        Self {
            running: Rc::default(),
            turns: async_channel::bounded(AT_ONCE),
        }
    }
}

/// The turn of a download, for the next one to have once it is dropped.
struct Turn(Receiver<()>);

impl Turn {
    async fn wait((sender, receiver): (Sender<()>, Receiver<()>)) -> Self {
        _ = sender.send(()).await;
        Self(receiver)
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        _ = self.0.try_recv();
    }
}

/// Videos whose quality is asked for before they are saved.
pub struct Asking {
    pub items: Items,
    /// What can be picked, the best first, or `None` until YouTube has said it
    pub choices: Option<Vec<Choice>>,
    /// The place of the picked one
    pub picked: usize,
    /// Set once nobody waits for the answer anymore
    stop: Arc<AtomicBool>,
}

impl Drop for Asking {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// A quality a video can be saved in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub lines: u32,
    /// Such as "1080p60"
    pub name: String,
    /// How many bytes the file will have, if that is known
    pub size: Option<u64>,
}

impl Choice {
    /// Those `stream` can be saved in.
    fn of(stream: &Stream) -> Vec<Self> {
        let tracks = &stream.tracks;
        let choices = tracks.to_save.iter().map(|quality| Self {
            lines: quality.lines(),
            name: quality.name(),
            size: tracks.size(quality),
        });
        choices.collect()
    }

    /// Those for several videos, each of which is saved in the best it has up to there.
    fn for_all() -> Vec<Self> {
        let choice = |lines: u32| Self {
            lines,
            name: format!("{lines}p"),
            size: None,
        };
        QUALITIES.map(choice).into()
    }
}

/// What is asked for.
#[derive(Clone)]
enum Wanted {
    Song(Song),
    /// The sound of a video, which is looked up as a song
    SoundOf(String),
    Video(String),
    /// The video of a song, which not every one has
    VideoOf(String),
}

impl Wanted {
    /// `media` saved as `saving`, or `None` if it can't be.
    fn of(media: &Media, saving: Saving) -> Option<Self> {
        if !can_be_saved(media) {
            return None;
        }
        Some(match (media, saving) {
            (Media::Song(song), Saving::Sound) => Self::Song(song.clone()),
            (Media::Song(song), Saving::Video) => Self::VideoOf(song.id.clone()),
            (Media::Video(video), Saving::Sound) => Self::SoundOf(video.id.clone()),
            (Media::Video(video), Saving::Video) => Self::Video(video.id.clone()),
            _ => return None,
        })
    }

    fn saving(&self) -> Saving {
        match self {
            Self::Song(_) | Self::SoundOf(_) => Saving::Sound,
            Self::Video(_) | Self::VideoOf(_) => Saving::Video,
        }
    }
}

/// Whether `media` is a song or a video that isn't on this computer yet, and has an end.
pub fn can_be_saved(media: &Media) -> bool {
    match media {
        Media::Song(song) => song.file.is_none(),
        Media::Video(video) => video.file.is_none() && !video.live,
        _ => false,
    }
}

/// Why something wasn't saved.
#[derive(Debug, PartialEq, Eq)]
enum Failure {
    Live,
    NoSong,
    NoVideo,
    Stopped,
    Other(String),
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        match error {
            Error::Stopped => Self::Stopped,
            error => Self::Other(error.to_string()),
        }
    }
}

/// Where files are put together before they are moved to where the user finds them.
pub fn folder_of_parts() -> PathBuf {
    let folder = dirs::cache_dir().filter(|_| !cfg!(test));
    let folder = folder.unwrap_or_else(std::env::temp_dir);
    folder.join("Some").join("parts")
}

/// Deletes what was being saved when the app was closed.
pub fn clear_parts() {
    clear(&folder_of_parts(), Duration::from_secs(60));
}

/// Deletes the files in `folder` that nobody has written to for some time, `rested`. The app may be
/// open a second time, and saving something.
fn clear(folder: &Path, rested: Duration) {
    let Ok(files) = fs::read_dir(folder) else {
        return;
    };
    for file in files.flatten() {
        let written = file.metadata().and_then(|file| file.modified());
        let is_old = written.is_ok_and(|at| at.elapsed().is_ok_and(|since| since >= rested));
        // Only one that nobody has open can be opened for oneself.
        let mut alone = fs::OpenOptions::new();
        if is_old && alone.write(true).share_mode(0).open(file.path()).is_ok() {
            _ = fs::remove_file(file.path());
        }
    }
}

/// A file that is put together, and deleted unless it is moved away.
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct PartFile(PathBuf);

impl PartFile {
    pub fn new() -> std::io::Result<Self> {
        let folder = folder_of_parts();
        fs::create_dir_all(&folder)?;
        Ok(Self(folder.join(Self::name())))
    }

    /// One whose name ends in `ending`, for what goes by that.
    pub fn ending_in(ending: &str) -> std::io::Result<Self> {
        let mut file = Self::new()?;
        file.0.set_extension(ending);
        Ok(file)
    }

    /// One for a file that will be in `folder`. It is on the same drive, if it can be, so that even
    /// a large one is moved there in no time.
    pub fn bound_for(folder: &Path) -> std::io::Result<Self> {
        let drive = |path: &Path| path.components().next().map(|it| it.as_os_str().to_owned());
        if drive(folder) != drive(&folder_of_parts()) {
            let part = folder.join(format!("{}.part", Self::name()));
            if fs::File::create_new(&part).is_ok() {
                return Ok(Self(part));
            }
        }
        Self::new()
    }

    fn name() -> String {
        static NUMBER: AtomicU64 = AtomicU64::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        format!("{}-{number}", std::process::id())
    }
}

impl PartFile {
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for PartFile {
    fn drop(&mut self) {
        _ = fs::remove_file(&self.0);
    }
}

/// What `ask` answers, asked again if the connection or the server fails.
fn patiently<T>(stop: &AtomicBool, ask: impl Fn() -> some_core::Result<T>) -> some_core::Result<T> {
    for wait in WAITS {
        match ask() {
            Err(Error::Network(_) | Error::Status(429 | 500..)) => {}
            answer => return answer,
        }
        for _ in 0..wait * 10 {
            if stop.load(Ordering::Relaxed) {
                return Err(Error::Stopped);
            }
            thread::sleep(Duration::from_millis(100));
        }
    }
    ask()
}

/// The song `wanted` with its album, and that album's cover, which not every list names.
fn whole(source: &dyn Source, wanted: &Song, stop: &AtomicBool) -> Song {
    if wanted.album.is_some() {
        return wanted.clone();
    }
    match patiently(stop, || source.song(&wanted.id)) {
        Ok(found) if found.album.is_some() => Song {
            album: found.album,
            cover: found.cover.or(wanted.cover.clone()),
            ..wanted.clone()
        },
        Ok(_) => wanted.clone(),
        Err(error) => {
            log::warn!("couldn't find the album of {}: {error}", wanted.id);
            wanted.clone()
        }
    }
}

/// What the file of `song` says, and its cover if there is one.
fn about(source: &dyn Source, song: &Song) -> (Tags, Option<Vec<u8>>) {
    // The ones an M4A file can have
    let is_picture =
        |bytes: &Vec<u8>| bytes.starts_with(b"\xff\xd8") || bytes.starts_with(b"\x89PNG");
    let cover = song.cover.as_deref().and_then(|cover| {
        let picture = source.file(&largest(cover));
        let picture = picture.inspect_err(|error| log::warn!("no cover for {}: {error}", song.id));
        picture.ok().filter(is_picture)
    });
    let tags = Tags {
        title: Some(song.title.clone()),
        artist: Some(names(&song.artists)).filter(|artists| !artists.is_empty()),
        // One without an album is a single of its own, so that its cover stays its own.
        album: song.album.clone().or(Some(song.title.clone())),
        ..Tags::default()
    };
    (tags, cover)
}

/// The stream `wanted` is saved from.
fn stream(source: &dyn Source, wanted: &Wanted, stop: &AtomicBool) -> Result<Stream, Failure> {
    let id = match wanted {
        Wanted::Song(Song { id, .. }) | Wanted::SoundOf(id) | Wanted::Video(id) => id.clone(),
        Wanted::VideoOf(song) => {
            patiently(stop, || source.video_of(song))?.ok_or(Failure::NoVideo)?
        }
    };
    let stream = patiently(stop, || source.stream(&id))?;
    if stream.live {
        return Err(Failure::Live);
    }
    Ok(stream)
}

/// Saves `wanted` in `folder`, a video with at most `lines`, and says what it is called there.
fn save(
    source: &dyn Source,
    wanted: &Wanted,
    lines: u32,
    folder: &Path,
    stop: &AtomicBool,
    progress: &dyn Fn(f32),
) -> Result<String, Failure> {
    let song = match wanted {
        Wanted::Song(song) => Some(whole(source, song, stop)),
        Wanted::SoundOf(id) => Some(patiently(stop, || source.song(id)).map_err(|error| {
            log::warn!("no song {id}: {error}");
            match error {
                Error::Stopped => Failure::Stopped,
                _ => Failure::NoSong,
            }
        })?),
        _ => None,
    };
    let mut stream = stream(source, wanted, stop)?;
    stream.tracks.save_at_most(lines);
    let failed = |error: std::io::Error| Failure::Other(error.to_string());
    let file = PartFile::new().map_err(failed)?;
    source.save(&stream, wanted.saving(), &file.0, stop, progress)?;
    let (name, ending) = match &song {
        Some(song) => {
            let (tags, cover) = about(source, song);
            write_tags(&file.0, &tags, cover.as_deref())?;
            let by = tags.artist.map(|artist| format!("{artist} - "));
            (by.unwrap_or_default() + &song.title, "m4a")
        }
        None => (stream.title, "mp4"),
    };
    if stop.load(Ordering::Relaxed) {
        return Err(Failure::Stopped);
    }
    place(&file.0, folder, &name, ending).map_err(failed)?;
    Ok(name)
}

impl SomeApp {
    /// Saves those of `items` that can be saved to the computer.
    pub fn download(&mut self, items: &Items, saving: Saving, cx: &mut Context<Self>) {
        let wanted: Vec<_> = items
            .iter()
            .filter_map(|media| Some((media, Wanted::of(media, saving)?)))
            .collect();
        if wanted.is_empty() {
            return self.say(texts::download_live_unsupported(), cx);
        }
        if saving == Saving::Video && self.settings.asks_quality {
            return self.ask_quality(wanted, cx);
        }
        let lines = self.settings.download_quality;
        self.start_downloads(wanted, lines, cx);
    }

    fn start_downloads(
        &mut self,
        wanted: Vec<(&Media, Wanted)>,
        lines: u32,
        cx: &mut Context<Self>,
    ) {
        for (media, wanted) in wanted {
            self.start_download(media, wanted, lines, cx);
        }
        self.say(texts::download_notification_progress(), cx);
    }

    /// Asks in which quality the videos `wanted` are to be saved. What a single one has is looked up
    /// first.
    fn ask_quality(&mut self, wanted: Vec<(&Media, Wanted)>, cx: &mut Context<Self>) {
        let items = wanted.iter().map(|(media, _)| (*media).clone()).collect();
        let stop = Arc::new(AtomicBool::new(false));
        self.asking = Some(Asking {
            items: Items::new(items),
            choices: None,
            picked: 0,
            stop: stop.clone(),
        });
        self.ask(Dialog::Quality);
        let [(media, wanted)] = &wanted[..] else {
            return self.offer(Choice::for_all());
        };
        let (title, wanted) = (media.title(), wanted.clone());
        let source = self.services.source.clone();
        cx.spawn(async move |app, cx| {
            let found = away(cx, {
                let stop = stop.clone();
                move || Ok(Choice::of(&stream(source.as_ref(), &wanted, &stop)?))
            });
            let found = found.await.and_then(|choices| match choices[..] {
                [] => Err(Failure::Other("nothing that can be saved".into())),
                _ => Ok(choices),
            });
            let _ = app.update(cx, |app, cx| {
                // Another one may be asked about by now, or none.
                if app.dialog != Some(Dialog::Quality) || stop.load(Ordering::Relaxed) {
                    return;
                }
                match found {
                    Ok(choices) => app.offer(choices),
                    Err(failure) => {
                        (app.dialog, app.asking) = (None, None);
                        app.finish_download(&title, Err(failure), cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Lets the user pick one of `choices`, at first the one that would be saved without asking.
    fn offer(&mut self, choices: Vec<Choice>) {
        let most = self.settings.download_quality;
        if let Some(asking) = &mut self.asking {
            let fits = choices.iter().position(|choice| choice.lines <= most);
            asking.picked = fits.unwrap_or(choices.len() - 1);
            asking.choices = Some(choices);
        }
    }

    /// Saves what was asked about in the quality that is picked.
    pub fn download_asked(&mut self, cx: &mut Context<Self>) {
        self.dialog = None;
        let Some(asking) = self.asking.take() else {
            return;
        };
        let choice = asking.choices.as_ref().and_then(|it| it.get(asking.picked));
        let Some(lines) = choice.map(|choice| choice.lines) else {
            return;
        };
        let wanted = asking.items.iter();
        let wanted = wanted.filter_map(|media| Some((media, Wanted::of(media, Saving::Video)?)));
        self.start_downloads(wanted.collect(), lines, cx);
    }

    /// Ends the downloads of `items`, which leaves nothing of them behind.
    pub fn stop_downloads(&mut self, items: &Items, saving: Saving) {
        let running = Rc::make_mut(&mut self.downloads.running);
        for media in items.iter() {
            if let Some(download) = running.0.remove(&(media.id().to_owned(), saving)) {
                download.stop.store(true, Ordering::Relaxed);
            }
        }
    }

    fn start_download(
        &mut self,
        media: &Media,
        wanted: Wanted,
        lines: u32,
        cx: &mut Context<Self>,
    ) {
        let Some(folder) = self.services.saved else {
            return;
        };
        let saving = wanted.saving();
        let key = (media.id().to_owned(), saving);
        let running = Rc::make_mut(&mut self.downloads.running);
        if running.0.contains_key(&key) {
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        let download = Download {
            progress: 0.,
            stop: stop.clone(),
        };
        running.0.insert(key.clone(), download);

        let (title, turns) = (media.title(), self.downloads.turns.clone());
        let Services { source, .. } = self.services.clone();
        let (sender, steps) = async_channel::unbounded();
        cx.spawn({
            let (key, stop) = (key.clone(), stop.clone());
            async move |app, cx| {
                while let Ok(progress) = steps.recv().await {
                    let _ = app.update(cx, |app, cx| {
                        if let Some(download) = app.running_download(&key, &stop) {
                            download.progress = progress;
                            cx.notify();
                        }
                    });
                }
            }
        })
        .detach();
        cx.spawn(async move |app, cx| {
            let turn = Turn::wait(turns).await;
            let result = away(cx, {
                let stop = stop.clone();
                move || {
                    if stop.load(Ordering::Relaxed) {
                        return Err(Failure::Stopped);
                    }
                    let folder = folder(saving);
                    let folder = folder.ok_or_else(|| Failure::Other("no folder for it".into()))?;
                    let shown = std::cell::Cell::new(0);
                    let progress = |progress: f32| {
                        // Drawing every hundredth is enough.
                        let percent = (progress * 100.) as u32;
                        if shown.replace(percent) != percent {
                            _ = sender.try_send(progress);
                        }
                    };
                    save(source.as_ref(), &wanted, lines, &folder, &stop, &progress)
                }
            })
            .await;
            drop(turn);
            let _ = app.update(cx, |app, cx| {
                if app.running_download(&key, &stop).is_some() {
                    Rc::make_mut(&mut app.downloads.running).0.remove(&key);
                }
                app.finish_download(&title, result, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// The download as `key` that `stop` ends. After that there can be another one.
    fn running_download(
        &mut self,
        key: &(String, Saving),
        stop: &Arc<AtomicBool>,
    ) -> Option<&mut Download> {
        let running = Rc::make_mut(&mut self.downloads.running);
        let download = running.0.get_mut(key)?;
        Arc::ptr_eq(&download.stop, stop).then_some(download)
    }

    fn finish_download(
        &mut self,
        title: &str,
        result: Result<String, Failure>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(name) => {
                self.say(texts::download_done(name), cx);
                if self.device.is_known() {
                    self.look_through_device(cx);
                }
            }
            Err(Failure::Stopped) => {}
            Err(Failure::Live) => self.say(texts::download_live_unsupported(), cx),
            Err(Failure::NoSong) => self.say(texts::download_not_found(), cx),
            Err(Failure::NoVideo) => self.say(texts::download_no_video(), cx),
            Err(Failure::Other(reason)) => {
                log::error!("couldn't download {title}: {reason}");
                self.say(texts::download_failed(title), cx);
            }
        }
    }

    /// Shows `items` as if they were being saved.
    #[cfg(feature = "capture")]
    pub fn show_downloads(&mut self, items: &[Media]) {
        let running = Rc::make_mut(&mut self.downloads.running);
        for (index, media) in items.iter().enumerate() {
            let download = Download {
                progress: 0.07 + 0.31 * index as f32,
                stop: Arc::default(),
            };
            running
                .0
                .insert((media.id().to_owned(), Saving::Sound), download);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{actions::Action, sample};
    use core::prelude::v1::test;
    use some_core::read_tags;
    use std::sync::LazyLock;

    /// A folder of its own, which is gone with it.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let name = format!("some-{name}-{}", std::process::id());
            Self(std::env::temp_dir().join(name))
        }

        fn files(&self) -> Vec<String> {
            let files = fs::read_dir(&self.0).into_iter().flatten().flatten();
            let mut names: Vec<String> = files
                .map(|file| file.file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            _ = fs::remove_dir_all(&self.0);
        }
    }

    fn save_in(folder: &Folder, wanted: &Wanted) -> Result<String, Failure> {
        let source = sample::services().source;
        save(
            source.as_ref(),
            wanted,
            1080,
            &folder.0,
            &AtomicBool::new(false),
            &|_| {},
        )
    }

    #[test]
    fn a_song_is_saved_under_its_artist_and_in_its_album() {
        let folder = Folder::new("song");
        let song = sample::a_song(1);
        let name = format!("{} - {}", names(&song.artists), song.title);
        assert_eq!(
            save_in(&folder, &Wanted::Song(song.clone())),
            Ok(name.clone())
        );
        assert_eq!(folder.files(), [format!("{name}.m4a")]);
        let tags = read_tags(&folder.0.join(&folder.files()[0])).unwrap();
        assert_eq!(tags.title, Some(song.title.clone()));
        assert_eq!(tags.artist, Some(names(&song.artists)));
        assert_eq!(tags.album.as_deref(), Some("Example album"));

        // Nobody knows its album.
        let gone = Song {
            id: "gone-1".into(),
            title: "A single".into(),
            ..song
        };
        save_in(&folder, &Wanted::Song(gone)).unwrap();
        let file = format!("{} - A single.m4a", tags.artist.unwrap());
        let tags = read_tags(&folder.0.join(file)).unwrap();
        assert_eq!(tags.album.as_deref(), Some("A single"));
    }

    #[test]
    fn a_video_is_saved_under_its_title() {
        let folder = Folder::new("video");
        let saved = save_in(&folder, &Wanted::Video("video-1".into()));
        assert_eq!(saved.as_deref(), Ok("Example video title"));
        let saved = save_in(&folder, &Wanted::VideoOf("song-2".into()));
        assert!(saved.is_ok());
        let files = ["Example video title (2).mp4", "Example video title.mp4"];
        assert_eq!(folder.files(), files);
    }

    #[test]
    fn what_cant_be_saved_leaves_nothing() {
        let folder = Folder::new("nothing");
        let fails = |wanted| save_in(&folder, &wanted).unwrap_err();
        assert_eq!(fails(Wanted::SoundOf("gone-1".into())), Failure::NoSong);
        assert_eq!(fails(Wanted::VideoOf("song-1".into())), Failure::NoVideo);
        assert_eq!(fails(Wanted::Video("stream-1".into())), Failure::Live);
        assert!(folder.files().is_empty());

        let part = PartFile::new().unwrap();
        fs::write(&part.0, "half of it").unwrap();
        let path = part.0.clone();
        drop(part);
        assert!(!path.exists());
    }

    #[test]
    fn what_was_left_behind_is_deleted() {
        let folder = Folder::new("left");
        fs::create_dir_all(&folder.0).unwrap();
        let file = |name: &str| fs::File::create(folder.0.join(name)).unwrap();
        drop(file("left"));
        let being_written = file("open");
        clear(&folder.0, Duration::from_secs(60));
        assert_eq!(folder.files(), ["left", "open"]);
        clear(&folder.0, Duration::ZERO);
        assert_eq!(folder.files(), ["open"]);
        drop(being_written);
    }

    #[gpui_kit::test]
    fn a_video_is_saved_in_the_quality_that_is_picked(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit_material::init(cx);
        });
        let (app, cx) =
            cx.add_window_view(|window, cx| SomeApp::new(sample::services(), window, cx));
        let videos = sample::videos(3);
        let one = Items::new(vec![videos[0].clone()]);
        let picked = |app: &SomeApp| {
            let asking = app.asking.as_ref().unwrap();
            asking.choices.as_ref().unwrap()[asking.picked].lines
        };
        app.update(cx, |app, cx| {
            app.act(Action::AsVideo, one.clone(), cx);
            assert_eq!(app.dialog, None);
            app.set(|settings| (settings.asks_quality, settings.download_quality) = (true, 1440));
            // Only videos have a quality to pick.
            app.act(Action::AsMusic, one.clone(), cx);
            assert_eq!(app.dialog, None);
            app.act(Action::AsVideo, one.clone(), cx);
            assert_eq!(app.dialog, Some(Dialog::Quality));
            assert!(app.asking.as_ref().unwrap().choices.is_none());
        });
        cx.run_until_parked();
        app.update(cx, |app, cx| {
            // The video has no 1440p.
            assert_eq!(picked(app), 1080);
            assert_eq!(
                app.asking.as_ref().unwrap().choices.as_ref().unwrap().len(),
                5
            );
            app.download_asked(cx);
            assert!(app.dialog.is_none() && app.asking.is_none());

            // What several have isn't looked up.
            app.act(Action::AsVideo, videos.clone(), cx);
            assert_eq!(picked(app), 1440);
            assert_eq!(app.asking.as_ref().unwrap().items.len(), 3);

            let gone = Media::Song(Song {
                id: "song-1".into(),
                ..sample::a_song(1)
            });
            app.act(Action::AsVideo, Items::new(vec![gone]), cx);
        });
        cx.run_until_parked();
        app.update(cx, |app, _| {
            assert!(app.dialog.is_none() && app.asking.is_none());
            assert_eq!(app.message.as_deref(), Some("This song has no video."));
        });
    }

    static SAVED: LazyLock<Folder> = LazyLock::new(|| Folder::new("saved"));

    #[gpui_kit::test]
    fn some_are_saved_at_once_and_the_others_wait(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit_material::init(cx);
        });
        let services = Services {
            saved: Some(|_| Some(SAVED.0.clone())),
            ..sample::services()
        };
        let (app, cx) = cx.add_window_view(|window, cx| SomeApp::new(services, window, cx));
        let songs = sample::songs(6);
        let fitting = |app: &SomeApp, items: &[Media]| {
            Action::AsMusic.fitting(items, &app.library, &app.downloads.running)
        };
        app.update(cx, |app, cx| {
            app.act(Action::AsMusic, songs.clone(), cx);
            // Once is enough.
            app.act(Action::AsMusic, songs.clone(), cx);
            assert_eq!(app.downloads.running.progress(&songs[0]), Some(0.));
            assert_eq!(fitting(app, &songs), Some(Action::NotMusic));
            let last = Items::new(vec![songs[5].clone()]);
            app.act(Action::NotMusic, last.clone(), cx);
            assert_eq!(app.downloads.running.progress(&songs[5]), None);
            assert_eq!(fitting(app, &last), Some(Action::AsMusic));
        });
        cx.run_until_parked();
        app.update(cx, |app, _| {
            assert!(app.downloads.running.0.is_empty());
            let message = app.message.clone().unwrap();
            assert!(message.starts_with("Downloaded "), "{message}");
            assert!(app.downloads.turns.1.is_empty());
        });
        assert_eq!(SAVED.files().len(), 5);
        _ = fs::remove_dir_all(&SAVED.0);

        let stream = sample::streams(1);
        let local = sample::device_songs(1);
        app.update(cx, |app, cx| {
            assert_eq!(fitting(app, &stream), None);
            assert_eq!(fitting(app, &local), None);
            app.act(Action::AsMusic, stream, cx);
            let message = app.message.clone().unwrap();
            assert_eq!(message, "Live streams can't be downloaded.");
        });
    }
}
