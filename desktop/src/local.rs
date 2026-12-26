//! The music and the videos on this computer.

use std::{
    collections::HashMap,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    os::windows::fs::MetadataExt,
    panic,
    path::{Path, PathBuf},
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use gpui_kit::{prelude::*, *};
use serde::{Deserialize, Serialize};
use some_core::{
    File, Store, Tags,
    music::{Link, Song},
    read_tags,
    youtube::Video,
};

use crate::{
    app::{Kept, Page, SomeApp, Tab},
    feeds::away,
    language::texts,
    media::{Items, Media, Own},
    shell::{self, Shell},
};

/// What the files said is kept as this, so that they are only read again once they change.
const READ: &str = "device";
/// How a picture on this computer starts, where others have the address they are at.
pub const PICTURE: &str = "file:";

const SONGS: [&str; 18] = [
    "aac", "aif", "aiff", "ape", "flac", "m4a", "mka", "mp3", "mpc", "oga", "ogg", "opus", "spx",
    "wav", "wma", "wv", "m4b", "ac3",
];
const VIDEOS: [&str; 16] = [
    "3gp", "avi", "flv", "m2ts", "m4v", "mkv", "mov", "mp4", "mpeg", "mpg", "mts", "ogv", "ts",
    "vob", "webm", "wmv",
];
const PICTURES: [&str; 4] = ["jpeg", "jpg", "png", "webp"];
/// What the cover of an album is called beside its songs.
const COVERS: [&str; 4] = ["cover", "folder", "front", "albumart"];

/// How many files are read at the same time.
const READERS: usize = 4;
/// How long after it was looked for them there are no other files, as far as the app cares.
const FRESH: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Form {
    Song,
    Video,
    Picture,
}

/// What the file at `path` has, by its ending.
pub fn form(path: &Path) -> Option<Form> {
    let ending = path.extension()?.to_str()?.to_ascii_lowercase();
    let is = |list: &[&str]| list.contains(&ending.as_str());
    if is(&SONGS) {
        Some(Form::Song)
    } else if is(&VIDEOS) {
        Some(Form::Video)
    } else {
        is(&PICTURES).then_some(Form::Picture)
    }
}

/// A file that was come across.
struct Seen {
    path: PathBuf,
    form: Form,
    size: u64,
    /// Both in seconds since 1970
    changed: i64,
    added: i64,
    /// Whether it has to be fetched to be read, as with what is only in OneDrive
    away: bool,
    /// The cover beside it
    cover: Option<PathBuf>,
}

/// What a file said when it was read.
#[derive(Clone, Serialize, Deserialize)]
struct Read {
    size: u64,
    changed: i64,
    /// `None` if it isn't what its ending says
    tags: Option<Tags>,
}

/// A song with what tells its album apart from others of the same name.
#[derive(Clone, PartialEq, Debug)]
struct Track {
    song: Song,
    album: Option<u64>,
}

/// Everything that was found, what came first at the start.
#[derive(Default, PartialEq)]
pub struct Found {
    songs: Vec<Track>,
    videos: Vec<Video>,
}

#[cfg(any(test, feature = "capture"))]
impl Found {
    /// These `songs` and `videos`, whose albums are told apart by their names.
    pub fn of(songs: &[Media], videos: &[Media]) -> Self {
        let track = |song: &Song| Track {
            song: song.clone(),
            album: song.album.as_ref().map(key),
        };
        Self {
            songs: songs.iter().filter_map(Media::song).map(track).collect(),
            videos: videos.iter().filter_map(Media::video).cloned().collect(),
        }
    }
}

fn since_1970(time: std::io::Result<SystemTime>) -> i64 {
    let time = time
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok());
    time.map_or(0, |time| time.as_secs() as i64)
}

/// The songs and the videos in `folder` and the folders in it.
fn walk(folder: PathBuf) -> Vec<Seen> {
    // From Windows' headers.
    const HIDDEN: u32 = 0x2;
    const SYSTEM: u32 = 0x4;
    const OFFLINE: u32 = 0x1000;
    const RECALL_ON_DATA_ACCESS: u32 = 0x40_0000;
    let mut seen = Vec::new();
    let mut folders = vec![folder];
    while let Some(folder) = folders.pop() {
        let entries = match fs::read_dir(&folder) {
            Ok(entries) => entries,
            Err(error) => {
                log::warn!("couldn't look through a folder: {error}");
                continue;
            }
        };
        let first = seen.len();
        let mut cover = None;
        for entry in entries.flatten() {
            let Ok(about) = entry.metadata() else {
                continue;
            };
            let attributes = about.file_attributes();
            let is_hidden = attributes & (HIDDEN | SYSTEM) != 0
                || entry.file_name().to_string_lossy().starts_with('.');
            // A link can lead back to where it is.
            if is_hidden || about.is_symlink() {
                continue;
            }
            let path = entry.path();
            if about.is_dir() {
                folders.push(path);
                continue;
            }
            let Some(form) = form(&path).filter(|_| path.to_str().is_some()) else {
                continue;
            };
            let away = attributes & (OFFLINE | RECALL_ON_DATA_ACCESS) != 0;
            if form == Form::Picture {
                let name = path.file_stem().unwrap_or_default();
                let name = name.to_string_lossy().to_lowercase();
                if !away && COVERS.contains(&name.as_str()) {
                    cover = Some(path);
                }
                continue;
            }
            seen.push(Seen {
                path,
                form,
                size: about.len(),
                changed: since_1970(about.modified()),
                added: since_1970(about.created()),
                away,
                cover: None,
            });
        }
        for file in &mut seen[first..] {
            file.cover.clone_from(&cover);
        }
    }
    seen
}

/// Whether the file at `path` is a transport stream. TypeScript has the same ending.
fn is_stream(path: &Path) -> bool {
    /// How long a packet is, which starts with this byte. On discs four others come before it.
    const PACKET: usize = 188;
    const START: u8 = 0x47;
    let mut bytes = [0; 2 * (PACKET + 4)];
    let read = fs::File::open(path).and_then(|mut file| {
        use std::io::Read as _;
        file.read_exact(&mut bytes)
    });
    let starts =
        |first: usize, packet: usize| bytes[first] == START && bytes[first + packet] == START;
    read.is_ok() && (starts(0, PACKET) || starts(4, PACKET + 4))
}

/// What `file` says, or `None` if it isn't what its ending says.
fn read(file: &Seen) -> Option<Tags> {
    let path = &file.path;
    let ending = path.extension().unwrap_or_default().to_ascii_lowercase();
    if ending.to_str().is_some_and(|ending| ending.ends_with("ts")) && !is_stream(path) {
        return None;
    }
    let by_windows = || {
        shell::read_tags(path)
            .inspect_err(|error| log::info!("a file says nothing about itself: {error}"))
            .unwrap_or_default()
    };
    if file.form == Form::Video {
        return Some(by_windows());
    }
    Some(read_tags(path).unwrap_or_else(|_| Tags {
        cover: shell::thumbnail(path, 96).is_ok(),
        ..by_windows()
    }))
}

/// What the `files` say, or `None` for those that aren't what their ending says.
fn read_all(files: &[&Seen]) -> Vec<Option<Tags>> {
    let next = AtomicUsize::new(0);
    let answers = Mutex::new(vec![None; files.len()]);
    let work = || {
        let _shell = Shell::enter();
        while let Some((index, file)) = {
            let index = next.fetch_add(1, Ordering::Relaxed);
            files.get(index).map(|file| (index, file))
        } {
            // One that is broken in a way nobody thought of doesn't hide the others.
            let tags = panic::catch_unwind(|| read(file)).unwrap_or_else(|_| Some(Tags::default()));
            answers.lock().unwrap_or_else(PoisonError::into_inner)[index] = tags;
        }
    };
    thread::scope(|scope| {
        for _ in 0..READERS.min(files.len()) {
            scope.spawn(work);
        }
    });
    answers.into_inner().unwrap_or_else(PoisonError::into_inner)
}

/// Tells one of these from others.
fn key(of: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    of.hash(&mut hasher);
    hasher.finish()
}

/// Everything in `folders`, of which `cache` keeps what the files say.
fn look(folders: Vec<PathBuf>, cache: &Store) -> Found {
    let start = Instant::now();
    let mut known: HashMap<String, Read> = cache.read(READ);
    let count = known.len();
    let mut files: Vec<Seen> = folders.into_iter().flat_map(walk).collect();
    files.sort_by(|one, other| (one.added, &one.path).cmp(&(other.added, &other.path)));

    let name = |file: &Seen| file.path.to_string_lossy().into_owned();
    let mut read: HashMap<String, Read> = HashMap::new();
    let mut new = Vec::new();
    for file in &files {
        let same = |read: &Read| (read.size, read.changed) == (file.size, file.changed);
        match known.remove_entry(&name(file)) {
            Some((name, old)) if same(&old) => _ = read.insert(name, old),
            _ if file.away => {}
            _ => new.push(file),
        }
    }
    let changed = !new.is_empty() || read.len() != count;
    for (file, tags) in new.iter().zip(read_all(&new)) {
        let (size, changed) = (file.size, file.changed);
        read.insert(
            name(file),
            Read {
                size,
                changed,
                tags,
            },
        );
    }
    if changed {
        cache.write(READ, &read);
    }

    let mut found = Found::default();
    for file in &files {
        let tags = match read.get(&name(file)) {
            Some(read) => read.tags.clone(),
            None => Some(Tags::default()),
        };
        match tags {
            Some(tags) if file.form == Form::Video => found.videos.push(video(file, &tags)),
            Some(tags) => found.songs.push(track(file, tags)),
            None => {}
        }
    }
    log::info!(
        "{} songs and {} videos are on this computer, which took {:?} to find",
        found.songs.len(),
        found.videos.len(),
        start.elapsed()
    );
    found
}

fn file_name(path: &Path) -> String {
    let name = path.file_stem().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

/// Where the picture in or of the file at `path` is, as others have an address.
pub fn picture(path: &Path) -> String {
    format!("{PICTURE}{}", path.display())
}

/// The song or the video in the file at `path`, as the library has it, or `None` if it is neither.
pub fn read_one(path: &Path) -> Option<Media> {
    let about = path.metadata().ok()?;
    let seen = Seen {
        path: path.to_owned(),
        form: form(path).filter(|form| *form != Form::Picture)?,
        size: about.len(),
        changed: since_1970(about.modified()),
        added: since_1970(about.created()),
        away: false,
        cover: None,
    };
    let tags = read_all(&[&seen]).pop()??;
    Some(match seen.form {
        Form::Video => Media::Video(video(&seen, &tags)),
        _ => Media::Song(track(&seen, tags).song),
    })
}

fn file(seen: &Seen) -> Option<File> {
    Some(File {
        path: seen.path.clone(),
        size: seen.size,
        added: seen.added,
    })
}

fn video(seen: &Seen, tags: &Tags) -> Video {
    Video {
        id: seen.path.to_string_lossy().into_owned(),
        title: file_name(&seen.path),
        thumbnail: Some(picture(&seen.path)),
        seconds: tags.seconds,
        file: file(seen),
        ..Video::default()
    }
}

fn track(seen: &Seen, tags: Tags) -> Track {
    let cover = if tags.cover {
        Some(&seen.path)
    } else {
        seen.cover.as_ref()
    };
    // Two albums of the same name are by someone else, or at least in another folder.
    let album = tags.album.as_ref().map(|album| match &tags.album_artist {
        Some(artist) => key((album.to_lowercase(), artist.to_lowercase())),
        None => key((album.to_lowercase(), seen.path.parent())),
    });
    let artist = tags.artist.map(|name| Link { id: None, name });
    Track {
        song: Song {
            id: seen.path.to_string_lossy().into_owned(),
            title: tags.title.unwrap_or_else(|| file_name(&seen.path)),
            artists: artist.into_iter().collect(),
            album: tags.album,
            cover: cover.map(|path| picture(path)),
            seconds: tags.seconds,
            file: file(seen),
        },
        album,
    }
}

/// The songs of an album, an artist, or a folder, what was added first at the start.
struct Group {
    kept: Kept,
    /// What it is called, unless its songs don't say
    name: Option<String>,
    /// Whose album it is
    artist: Option<String>,
    songs: Items,
}

/// What is on this computer, as far as it was looked for.
#[derive(Default)]
pub struct Device {
    found: Found,
    /// What was added first is at the start.
    pub songs: Items,
    pub videos: Items,
    /// The albums, the artists, and the folders, those with the latest song at the end
    groups: [Vec<Group>; 3],
    /// The same as the lists of them show them
    shown: [Items; 3],
    /// When it was looked through last
    looked: Option<Instant>,
    looking: Option<Task<()>>,
    /// Whether it was open in the last frame
    open: bool,
}

/// What most of the `songs` have of `value`, and of that what is there first.
fn most_common(songs: &[&Track], value: impl Fn(&Track) -> Option<String>) -> Option<String> {
    let mut counts: Vec<(String, usize)> = Vec::new();
    for value in songs.iter().filter_map(|track| value(track)) {
        match counts.iter_mut().find(|(known, _)| *known == value) {
            Some((_, count)) => *count += 1,
            None => counts.push((value, 1)),
        }
    }
    // The last of the greatest is found first from the end.
    counts
        .into_iter()
        .rev()
        .max_by_key(|(_, count)| *count)
        .map(|(value, _)| value)
}

fn artist(track: &Track) -> Option<String> {
    Some(track.song.artists.first()?.name.clone())
}

fn folder(track: &Track) -> Option<&Path> {
    track.song.file.as_ref()?.path.parent()
}

/// The `tracks` that are the same in `by`, as lists called `name`.
fn grouped(
    tracks: &[Track],
    kept: fn(u64) -> Kept,
    by: impl Fn(&Track) -> u64,
    name: impl Fn(&[&Track]) -> Option<String>,
) -> Vec<Group> {
    let mut places: HashMap<u64, usize> = HashMap::new();
    let mut groups: Vec<(u64, usize, Vec<&Track>)> = Vec::new();
    for (index, track) in tracks.iter().enumerate() {
        let key = by(track);
        let place = *places.entry(key).or_insert_with(|| {
            groups.push((key, index, Vec::new()));
            groups.len() - 1
        });
        groups[place].1 = index;
        groups[place].2.push(track);
    }
    groups.sort_by_key(|(_, latest, _)| *latest);
    let group = |(key, _, tracks): (u64, usize, Vec<&Track>)| Group {
        kept: kept(key),
        name: name(&tracks),
        artist: most_common(&tracks, artist),
        songs: items(tracks),
    };
    groups.into_iter().map(group).collect()
}

fn items<'a>(tracks: impl IntoIterator<Item = &'a Track>) -> Items {
    let songs = tracks
        .into_iter()
        .map(|track| Media::Song(track.song.clone()));
    Items::new(songs.collect())
}

impl Group {
    /// As the lists of them show it.
    fn shown(&self) -> Own {
        let unknown = match self.kept {
            Kept::Artist(_) => texts::unknown_artist(),
            Kept::Folder(_) => texts::unknown_folder(),
            _ => texts::unknown_album(),
        };
        let details = match self.kept {
            Kept::Album(_) => match &self.artist {
                Some(artist) => artist.clone(),
                None => texts::unknown_artist().into(),
            },
            _ => texts::song_count(self.songs.len() as u64),
        };
        let cover = self.songs.last().and_then(Media::picture);
        Own {
            kept: self.kept,
            title: self.name.clone().unwrap_or_else(|| unknown.into()).into(),
            named: self.name.is_some(),
            details: details.into(),
            count: self.songs.len(),
            covers: vec![cover.map(str::to_owned)],
        }
    }
}

impl Device {
    pub fn new(found: Found) -> Self {
        let tracks = &found.songs;
        let folder_name = |tracks: &[&Track]| {
            let name = folder(tracks[0])?.file_name()?;
            Some(name.to_string_lossy().into_owned())
        };
        // The same artist is written in small and capital letters.
        let artist_key = |track: &Track| key(artist(track).map(|name| name.to_lowercase()));
        let mut device = Self {
            songs: items(tracks),
            videos: Items::new(found.videos.iter().cloned().map(Media::Video).collect()),
            groups: [
                grouped(
                    tracks,
                    Kept::Album,
                    |track| track.album.unwrap_or_default(),
                    |tracks| most_common(tracks, |track| track.song.album.clone()),
                ),
                grouped(tracks, Kept::Artist, artist_key, |tracks| {
                    most_common(tracks, artist)
                }),
                grouped(
                    tracks,
                    Kept::Folder,
                    |track| key(folder(track)),
                    folder_name,
                ),
            ],
            looked: Some(Instant::now()),
            found,
            ..Self::default()
        };
        device.name_groups();
        device
    }

    /// Words what the lists of albums, artists, and folders say, in the language that is spoken.
    pub fn name_groups(&mut self) {
        for (shown, groups) in self.shown.iter_mut().zip(&self.groups) {
            let groups = groups.iter().map(|group| Media::Own(group.shown()));
            *shown = Items::new(groups.collect());
        }
    }

    /// The albums (0), the artists (1), or the folders (2) of the songs.
    pub fn groups(&self, kind: usize) -> &Items {
        &self.shown[kind]
    }

    fn group(&self, kept: Kept) -> Option<&Group> {
        self.groups
            .iter()
            .flatten()
            .find(|group| group.kept == kept)
    }

    /// The songs of an album, an artist, or a folder, as long as it has one.
    pub fn items(&self, kept: Kept) -> Option<&Items> {
        Some(&self.group(kept)?.songs)
    }

    /// The same as the lists of them show it.
    pub fn shown(&self, kept: Kept) -> Option<Own> {
        Some(self.group(kept)?.shown())
    }

    /// Whether it was looked through yet.
    pub fn is_known(&self) -> bool {
        self.looked.is_some()
    }

    pub fn is_looking(&self) -> bool {
        self.looking.is_some()
    }
}

impl SomeApp {
    /// Whether the page shows what is on this computer.
    pub fn shows_device(&self) -> bool {
        let page = match self.pages.last() {
            None => self.tab == Tab::Library,
            Some(Page::Kept(kept)) => kept.is_on_device(),
            Some(Page::Bench(_)) => self.chooses_media(),
            Some(_) => false,
        };
        page && !self.player_open
    }

    /// Looks through the computer when what is on it is opened, or the window is come back to with
    /// it. Called in every frame.
    pub fn follow_device(&mut self, window: &Window, cx: &mut Context<Self>) {
        let shows = self.shows_device();
        let open = shows && window.is_window_active();
        let opened = open && !std::mem::replace(&mut self.device.open, open);
        let is_old = self
            .device
            .looked
            .is_none_or(|looked| looked.elapsed() > FRESH);
        let is_first = !self.device.is_known() && !self.device.is_looking();
        if shows && is_old && (opened || is_first) {
            self.look_through_device(cx);
        }
    }

    pub fn look_through_device(&mut self, cx: &mut Context<Self>) {
        let Some(folders) = self.services.folders else {
            return;
        };
        let cache = self.services.cache.clone();
        // One that runs already may have been past what changed.
        self.device.looking = Some(cx.spawn(async move |app, cx| {
            let found = away(cx, move || look(folders(), &cache)).await;
            let _ = app.update(cx, |app, cx| {
                app.device.looking = None;
                app.device.looked = Some(Instant::now());
                if app.device.found != found {
                    app.take_found(found);
                }
                cx.notify();
            });
        }));
    }

    fn take_found(&mut self, found: Found) {
        let open = self.device.open;
        self.device = Device {
            open,
            ..Device::new(found)
        };
        // What was selected of it may be at another place, or gone.
        self.selection.take_if(|selection| selection.is_on_device());
        self.retain_pages(|app, page| match page {
            Page::Kept(kept) => !kept.is_on_device() || app.device.group(*kept).is_some(),
            _ => true,
        });
        self.follow_files(&self.device.songs.clone());
    }

    /// Deletes the files of `items`, and forgets them everywhere.
    pub fn delete_files(&mut self, items: Items, cx: &mut Context<Self>) {
        self.selection = None;
        let paths: Vec<PathBuf> = items
            .iter()
            .filter_map(|item| Some(item.file()?.path.clone()))
            .collect();
        cx.spawn(async move |app, cx| {
            let gone = away(cx, move || {
                let is_gone = |path: &PathBuf| match fs::remove_file(path) {
                    Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                        log::warn!("couldn't delete a file: {error}");
                        false
                    }
                    _ => true,
                };
                paths.iter().map(is_gone).collect::<Vec<_>>()
            })
            .await;
            let _ = app.update(cx, |app, cx| {
                let (gone, left): (Vec<_>, Vec<_>) =
                    items.iter().cloned().zip(gone).partition(|(_, gone)| *gone);
                let gone: Vec<Media> = gone.into_iter().map(|(item, _)| item).collect();
                app.forget_everywhere(&gone);
                match left.as_slice() {
                    [] => {}
                    [(one, _)] => app.say(texts::delete_failed(one.title()), cx),
                    many => {
                        let count = many.len() as u64;
                        app.say(texts::delete_files_failed(count), cx);
                    }
                }
                app.look_through_device(cx);
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample;
    use core::prelude::v1::test;

    /// A folder of its own, which is gone with it.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let name = format!("some-{name}-{}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }

        fn write(&self, path: &str, bytes: &[u8]) {
            let path = self.0.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// `seconds` of silence.
    fn wav(seconds: u32) -> Vec<u8> {
        const RATE: u32 = 8000;
        let length = seconds * RATE;
        let mut bytes = b"RIFF".to_vec();
        bytes.extend((36 + length).to_le_bytes());
        bytes.extend(b"WAVEfmt ");
        bytes.extend(16u32.to_le_bytes());
        // One channel of samples of one byte, not compressed.
        for value in [1u16, 1] {
            bytes.extend(value.to_le_bytes());
        }
        for value in [RATE, RATE] {
            bytes.extend(value.to_le_bytes());
        }
        for value in [1u16, 8] {
            bytes.extend(value.to_le_bytes());
        }
        bytes.extend(b"data");
        bytes.extend(length.to_le_bytes());
        bytes.resize(bytes.len() + length as usize, 128);
        bytes
    }

    fn titles(songs: &[Track]) -> Vec<(&str, Option<u64>)> {
        let mut titles: Vec<_> = songs
            .iter()
            .map(|track| (track.song.title.as_str(), track.song.seconds))
            .collect();
        titles.sort();
        titles
    }

    #[test]
    fn songs_are_found_in_folders_and_read_once() {
        let folder = Folder::new("music");
        let kept = Folder::new("read");
        folder.write("one.wav", &wav(3));
        folder.write("Album/two.WAV", &wav(1));
        folder.write("Album/Cover.jpg", b"a picture");
        folder.write("Album/broken.mp3", b"not one");
        folder.write("notes.txt", b"no song");
        folder.write(".hidden/three.wav", &wav(1));
        // TypeScript, and a packet of a stream with the start of the next.
        folder.write("code.ts", &[b'a'; 400]);
        let mut stream = vec![0; 400];
        stream[0] = 0x47;
        stream[188] = 0x47;
        folder.write("film.ts", &stream);

        let store = Store::new(kept.0.clone());
        let found = look(vec![folder.0.clone()], &store);
        assert_eq!(
            titles(&found.songs),
            [("broken", None), ("one", Some(3)), ("two", Some(1))]
        );
        let videos: Vec<&str> = found
            .videos
            .iter()
            .map(|video| video.title.as_str())
            .collect();
        assert_eq!(videos, ["film"]);
        let cover = |title: &str| {
            let track = found.songs.iter().find(|track| track.song.title == title);
            track.unwrap().song.cover.clone()
        };
        let beside = picture(&folder.0.join("Album").join("Cover.jpg"));
        assert_eq!((cover("one"), cover("two")), (None, Some(beside)));

        // What is kept is taken as it is, until the file changes.
        store.flush();
        let mut known: HashMap<String, Read> = store.read(READ);
        for read in known.values_mut() {
            if let Some(tags) = &mut read.tags {
                tags.title = Some("known".into());
            }
        }
        store.write(READ, &known);
        store.flush();
        folder.write("one.wav", &wav(4));
        fs::remove_file(folder.0.join("Album/broken.mp3")).unwrap();
        let found = look(vec![folder.0.clone()], &store);
        assert_eq!(titles(&found.songs), [("known", Some(1)), ("one", Some(4))]);
        store.flush();
        assert_eq!(store.read::<HashMap<String, Read>>(READ).len(), 4);
    }

    fn a_track(path: &str, tags: [&str; 4]) -> Track {
        let [title, artist, album, album_artist] =
            tags.map(|text| (!text.is_empty()).then(|| text.to_owned()));
        let seen = Seen {
            path: path.into(),
            form: Form::Song,
            size: 1,
            changed: 0,
            added: 0,
            away: false,
            cover: None,
        };
        let tags = Tags {
            title,
            artist,
            album,
            album_artist,
            ..Tags::default()
        };
        track(&seen, tags)
    }

    #[test]
    fn songs_are_grouped_by_what_they_say() {
        let device = Device::new(Found {
            songs: vec![
                a_track(r"C:\Music\Best\1.mp3", ["One", "ABC", "Best of", ""]),
                a_track(r"C:\Music\Other\1.mp3", ["Two", "Another", "Best of", ""]),
                a_track(r"C:\Music\Best\2.mp3", ["Three", "Abc", "best of", ""]),
                a_track(r"C:\Music\3.mp3", ["", "", "", ""]),
                a_track(r"C:\Music\Best\4.mp3", ["Four", "Abc", "", ""]),
                a_track(r"C:\Music\CD 1\1.mp3", ["Five", "Abc", "Two discs", "Abc"]),
                a_track(r"C:\Music\CD 2\1.mp3", ["Six", "Guest", "Two discs", "Abc"]),
            ],
            videos: Vec::new(),
        });
        let groups = |kind: usize| {
            let own = device.groups(kind).iter().map(|group| match group {
                Media::Own(own) => format!("{} · {}", own.title, own.details),
                _ => String::new(),
            });
            own.collect::<Vec<_>>()
        };
        // What got a song last is at the end.
        assert_eq!(
            groups(0),
            [
                "Best of · Another",
                "Best of · ABC",
                "Unknown album · Abc",
                "Two discs · Abc"
            ]
        );
        assert_eq!(
            groups(1),
            [
                "Another · 1 song",
                "Unknown artist · 1 song",
                "Abc · 4 songs",
                "Guest · 1 song"
            ]
        );
        assert_eq!(
            groups(2),
            [
                "Other · 1 song",
                "Music · 1 song",
                "Best · 3 songs",
                "CD 1 · 1 song",
                "CD 2 · 1 song"
            ]
        );
        assert_eq!(device.songs[3].title(), "3");
        let Media::Own(best) = &device.groups(0)[1] else {
            panic!("it is a list");
        };
        assert_eq!(device.items(best.kept).unwrap().len(), 2);
        assert_eq!(device.items(Kept::Album(1)), None);
    }

    #[gpui_kit::test]
    fn a_deleted_file_is_in_no_list(cx: &mut TestAppContext) {
        let folder = Folder::new("deleted");
        folder.write("one.wav", &wav(1));
        let song = |name: &str| {
            let path = folder.0.join(name);
            let track = a_track(path.to_str().unwrap(), ["", "", "", ""]);
            Media::Song(track.song)
        };
        // The second is gone already, which is as good.
        let songs = Items::new(vec![song("one.wav"), song("two.wav")]);
        cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit_material::init(cx);
        });
        let (app, cx) =
            cx.add_window_view(|window, cx| SomeApp::new(sample::services(), window, cx));
        app.update(cx, |app, cx| {
            app.like(&songs, true);
            app.make_playlist(
                false,
                "Mine".into(),
                &[songs[1].clone(), sample::songs(1)[0].clone()],
            );
            app.delete_files(songs.clone(), cx);
        });
        cx.run_until_parked();
        assert!(!folder.0.join("one.wav").exists());
        app.read_with(cx, |app, _| {
            assert!(app.library.items(Kept::LikedSongs).unwrap().is_empty());
            let list = sample::playlist(app, false, 0);
            assert_eq!(app.library.items(list).unwrap().len(), 1);
            assert_eq!(app.message, None);
        });
    }

    #[gpui_kit::test]
    fn lists_say_what_the_files_do(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit_material::init(cx);
        });
        let song = |title: &str| {
            let track = a_track("one.mp3", ["", "", "", ""]);
            let title = title.to_owned();
            Media::Song(Song {
                title,
                ..track.song
            })
        };
        let (app, cx) =
            cx.add_window_view(|window, cx| SomeApp::new(sample::services(), window, cx));
        app.update(cx, |app, cx| {
            let other = sample::songs(1)[0].clone();
            app.like(&[song("Old name"), other.clone()], true);
            app.make_playlist(false, "Mine".into(), &[song("Old name")]);
            app.play_songs(&[song("Old name"), other.clone()], 0, None, cx);
            app.take_found(Found::of(&[song("New name")], &[]));
            let titles = |kept| {
                let songs = app.library.items(kept).unwrap().iter();
                songs
                    .map(|song| song.title().to_string())
                    .collect::<Vec<_>>()
            };
            assert_eq!(
                titles(Kept::LikedSongs),
                ["New name".into(), other.title().to_string()]
            );
            assert_eq!(titles(sample::playlist(app, false, 0)), ["New name"]);
            assert_eq!(app.deck.queue.song().unwrap().title, "New name");
        });
    }
}
