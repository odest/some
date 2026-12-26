//! What the user keeps: likes, videos for later, playlists of their own, and the albums and the
//! playlists they saved.

use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    thread,
};

use gpui_kit::SharedString;
use some_core::{
    Subscription,
    library::{self, Item, List, OwnPlaylist, Uuid},
    music::Collection,
    youtube,
};

use crate::{
    app::{Kept, Page, SomeApp},
    language::texts,
    media::{Items, Media, Own},
    views::{Listing, Order, Sort},
};

const SONG_SORTS: &[Sort] = &[Sort::Added, Sort::Title, Sort::Artist, Sort::Length];
const VIDEO_SORTS: &[Sort] = &[Sort::Added, Sort::Title, Sort::Channel, Sort::Length];
const LIKED_SONGS_LIST: Listing = Listing::new("liked-songs", SONG_SORTS);
const LIKED_VIDEOS_LIST: Listing = Listing::new("liked-videos", VIDEO_SORTS);
const WATCH_LATER_LIST: Listing = Listing::new("watch-later", VIDEO_SORTS);
/// A playlist starts with what was added to it first.
const PLAYLIST_SONGS_LIST: Listing = Listing {
    order: Order::by(Sort::Added).turned(),
    ..Listing::new("playlist-songs", SONG_SORTS)
};
const PLAYLIST_VIDEOS_LIST: Listing = Listing {
    order: Order::by(Sort::Added).turned(),
    ..Listing::new("playlist-videos", VIDEO_SORTS)
};
/// The songs of an album, an artist, or a folder on the computer.
const GROUP_SONGS_LIST: Listing = Listing {
    order: Order::by(Sort::Title),
    ..Listing::new("device-group-songs", SONG_SORTS)
};

/// How the songs or the videos of `kept` are put in order.
pub fn listing(kept: Kept) -> &'static Listing {
    match kept {
        Kept::LikedSongs => &LIKED_SONGS_LIST,
        Kept::LikedVideos => &LIKED_VIDEOS_LIST,
        Kept::WatchLater => &WATCH_LATER_LIST,
        Kept::Songs(_) => &PLAYLIST_SONGS_LIST,
        Kept::Videos(_) => &PLAYLIST_VIDEOS_LIST,
        Kept::Album(_) | Kept::Artist(_) | Kept::Folder(_) => &GROUP_SONGS_LIST,
    }
}

/// How many songs a playlist's cover shows, once it has that many.
const MOSAIC: usize = 4;

/// Everything in it is in the order it was added in. It is drawn from as it was when a frame
/// started, so a copy is cheap.
#[derive(Clone, Default, PartialEq)]
pub struct Library {
    liked_songs: Items,
    liked_videos: Items,
    later: Items,
    saved_music: Items,
    saved_videos: Items,
    /// The user's own playlists, of songs and of videos.
    songs: Vec<Playlist>,
    videos: Vec<Playlist>,
}

#[derive(Clone, PartialEq)]
pub struct Playlist {
    id: Uuid,
    name: SharedString,
    items: Items,
}

/// All of the library, read at once.
pub struct Everything {
    lists: Lists,
    pub subscriptions: Vec<Subscription>,
    pub positions: HashMap<String, f64>,
    /// How many times something had been written by then
    writes: u64,
}

impl Everything {
    /// What there is to show, once nothing else of this is needed.
    pub fn library(self) -> Library {
        Library::of(self.lists)
    }
}

type Job = Box<dyn FnOnce(&library::Library) + Send>;

/// The library on the disk. It is written on another thread, in the order things change in.
#[derive(Clone)]
pub struct Keeper {
    pub library: library::Library,
    jobs: Sender<Job>,
    /// How many times something was written
    writes: Arc<AtomicU64>,
}

impl Keeper {
    pub fn new(library: library::Library) -> Self {
        let (jobs, queue) = channel::<Job>();
        thread::spawn({
            let library = library.clone();
            move || queue.into_iter().for_each(|job| job(&library))
        });
        Self {
            library,
            jobs,
            writes: Arc::default(),
        }
    }

    /// Has `job` done once those before it are.
    pub fn write(&self, job: impl FnOnce(&library::Library) + Send + 'static) {
        self.writes.fetch_add(1, Ordering::Relaxed);
        _ = self.jobs.send(Box::new(job));
    }

    /// Reads all of it once everything so far is written.
    pub fn read(&self) -> Receiver<Everything> {
        let (done, reading) = channel();
        let writes = self.writes.load(Ordering::Relaxed);
        let job = move |library: &library::Library| {
            _ = done.send(Everything {
                lists: Lists::new(library),
                subscriptions: library.items(List::Subscriptions),
                positions: positions(library),
                writes,
            });
        };
        _ = self.jobs.send(Box::new(job));
        reading
    }

    /// Whether nothing was written since `everything` was asked for.
    pub fn is_latest(&self, everything: &Everything) -> bool {
        everything.writes == self.writes.load(Ordering::Relaxed)
    }

    /// Puts `items` in `list`, or takes them out of it.
    fn keep(&self, list: List, items: &[Media], keep: bool) {
        if keep {
            let items = items.to_vec();
            self.write(move |library| put(library, list, &items));
        } else {
            let ids = ids(items);
            self.write(move |library| library.take(&[list], &ids));
        }
    }

    /// Waits until everything is written, before the app closes.
    pub fn flush(&self) {
        let (done, written) = channel();
        self.write(move |_| _ = done.send(()));
        _ = written.recv();
    }
}

/// Where videos were left, in seconds, by what [`crate::film`] knows them by.
pub fn positions(library: &library::Library) -> HashMap<String, f64> {
    let left = library.all_left().into_iter();
    left.map(|left| (left.key, left.seconds)).collect()
}

/// What [`Library`] is made of, as it is read on another thread.
struct Lists {
    liked_songs: Vec<Media>,
    liked_videos: Vec<Media>,
    later: Vec<Media>,
    saved_music: Vec<Media>,
    saved_videos: Vec<Media>,
    songs: Vec<(OwnPlaylist, Vec<Media>)>,
    videos: Vec<(OwnPlaylist, Vec<Media>)>,
}

impl Lists {
    fn new(library: &library::Library) -> Self {
        Self {
            liked_songs: read(library, List::LikedSongs, Media::Song),
            liked_videos: read(library, List::LikedVideos, Media::Video),
            later: read(library, List::WatchLater, Media::Video),
            saved_music: read(library, List::SavedMusic, Media::Music),
            saved_videos: read(library, List::SavedVideos, Media::Videos),
            songs: read_playlists(library, false, Media::Song),
            videos: read_playlists(library, true, Media::Video),
        }
    }
}

fn read<T: Item>(library: &library::Library, list: List, media: fn(T) -> Media) -> Vec<Media> {
    library.items(list).into_iter().map(media).collect()
}

fn read_playlists<T: Item>(
    library: &library::Library,
    videos: bool,
    media: fn(T) -> Media,
) -> Vec<(OwnPlaylist, Vec<Media>)> {
    let lists: Vec<OwnPlaylist> = library.items(List::playlists(videos));
    let list = |list: OwnPlaylist| {
        let items = read(library, List::Playlist(list.id), media);
        (list, items)
    };
    lists.into_iter().map(list).collect()
}

/// Puts `items` in `list`. All of them are of the kind that goes there.
fn put(library: &library::Library, list: List, items: &[Media]) {
    fn picked<T: Clone>(items: &[Media], pick: fn(&Media) -> Option<&T>) -> Vec<T> {
        items.iter().filter_map(pick).cloned().collect()
    }
    match items.first() {
        Some(Media::Song(_)) => library.put(list, &picked(items, Media::song)),
        Some(Media::Video(_)) => library.put(list, &picked(items, Media::video)),
        Some(Media::Music(_)) => library.put(list, &picked(items, collection)),
        Some(Media::Videos(_)) => library.put(list, &picked(items, playlist)),
        _ => {}
    }
}

fn ids(items: &[Media]) -> Vec<String> {
    items.iter().map(|item| item.id().to_owned()).collect()
}

fn collection(media: &Media) -> Option<&Collection> {
    match media {
        Media::Music(list) => Some(list),
        _ => None,
    }
}

fn playlist(media: &Media) -> Option<&youtube::Playlist> {
    match media {
        Media::Videos(list) => Some(list),
        _ => None,
    }
}

/// Whether all of `items` are in `list`.
fn holds_all(list: &[Media], items: &[Media]) -> bool {
    if let [item] = items {
        return list.iter().any(|kept| kept.id() == item.id());
    }
    let known: HashSet<&str> = list.iter().map(Media::id).collect();
    !items.is_empty() && items.iter().all(|item| known.contains(item.id()))
}

/// `item` as it is kept: without what changes by the day.
fn lasting(item: &Media) -> Media {
    match item {
        Media::Video(video) => Media::Video(video.lasting()),
        item => item.clone(),
    }
}

/// `list` with those of `items` that aren't in it, or without any of them.
fn changed(list: &[Media], items: &[Media], keep: bool) -> Items {
    if !keep {
        let gone: HashSet<&str> = items.iter().map(Media::id).collect();
        let rest = list.iter().filter(|item| !gone.contains(item.id()));
        return Items::new(rest.cloned().collect());
    }
    let mut known: HashSet<&str> = list.iter().map(Media::id).collect();
    let new = items.iter().filter(|item| known.insert(item.id()));
    Items::new(list.iter().cloned().chain(new.map(lasting)).collect())
}

impl Library {
    pub fn new(library: &library::Library) -> Self {
        Self::of(Lists::new(library))
    }

    fn of(lists: Lists) -> Self {
        let playlist = |(list, items): (OwnPlaylist, _)| Playlist {
            id: list.id,
            name: list.name.into(),
            items: Items::new(items),
        };
        Self {
            liked_songs: Items::new(lists.liked_songs),
            liked_videos: Items::new(lists.liked_videos),
            later: Items::new(lists.later),
            saved_music: Items::new(lists.saved_music),
            saved_videos: Items::new(lists.saved_videos),
            songs: lists.songs.into_iter().map(playlist).collect(),
            videos: lists.videos.into_iter().map(playlist).collect(),
        }
    }

    fn playlist(&self, kept: Kept) -> Option<&Playlist> {
        let (lists, id) = match kept {
            Kept::Songs(id) => (&self.songs, id),
            Kept::Videos(id) => (&self.videos, id),
            _ => return None,
        };
        lists.iter().find(|list| list.id == id)
    }

    /// What is in `kept`, unless it is gone or isn't the user's own.
    pub fn items(&self, kept: Kept) -> Option<&Items> {
        match kept {
            Kept::LikedSongs => Some(&self.liked_songs),
            Kept::LikedVideos => Some(&self.liked_videos),
            Kept::WatchLater => Some(&self.later),
            _ => Some(&self.playlist(kept)?.items),
        }
    }

    pub fn title(&self, kept: Kept) -> SharedString {
        match kept {
            Kept::LikedSongs => texts::library_liked_songs().into(),
            Kept::LikedVideos => texts::library_liked_videos().into(),
            Kept::WatchLater => texts::library_watch_later().into(),
            _ => self
                .playlist(kept)
                .map(|list| list.name.clone())
                .unwrap_or_default(),
        }
    }

    /// Whether all of `items` are in `kept`.
    pub fn holds(&self, kept: Kept, items: &[Media]) -> bool {
        self.items(kept).is_some_and(|list| holds_all(list, items))
    }

    /// Whether all of `items` are liked.
    pub fn likes(&self, items: &[Media]) -> bool {
        items
            .first()
            .and_then(Kept::likes)
            .is_some_and(|kept| self.holds(kept, items))
    }

    /// The albums and the playlists of songs that were saved, or the playlists of videos.
    pub fn saved(&self, videos: bool) -> &Items {
        if videos {
            &self.saved_videos
        } else {
            &self.saved_music
        }
    }

    /// Whether all of `items` are saved.
    pub fn has_saved(&self, items: &[Media]) -> bool {
        let videos = matches!(items.first(), Some(Media::Videos(_)));
        holds_all(self.saved(videos), items)
    }

    /// The list `kept`, as the lists of them show it.
    pub fn shown(&self, kept: Kept) -> Own {
        let items = self.items(kept).cloned().unwrap_or_default();
        let covers = if kept.holds_videos() || items.len() < MOSAIC {
            1
        } else {
            MOSAIC
        };
        let covers = items.iter().take(covers);
        Own {
            kept,
            title: self.title(kept),
            named: true,
            details: texts::song_count(items.len() as u64).into(),
            count: items.len(),
            covers: covers
                .map(|item| item.picture().map(str::to_owned))
                .collect(),
        }
    }

    /// The app's own lists of videos or of songs, which are always there.
    pub fn pinned(&self, videos: bool) -> Vec<Media> {
        let lists: &[Kept] = if videos {
            &[Kept::LikedVideos, Kept::WatchLater]
        } else {
            &[Kept::LikedSongs]
        };
        let lists = lists.iter().map(|kept| self.shown(*kept));
        lists.map(Media::Own).collect()
    }

    /// The user's own playlists of videos or of songs.
    pub fn playlists(&self, videos: bool) -> Items {
        let (lists, kept): (_, fn(Uuid) -> Kept) = if videos {
            (&self.videos, Kept::Videos)
        } else {
            (&self.songs, Kept::Songs)
        };
        let lists = lists.iter().map(|list| self.shown(kept(list.id)));
        Items::new(lists.map(Media::Own).collect())
    }

    fn items_mut(&mut self, kept: Kept) -> Option<&mut Items> {
        match kept {
            Kept::LikedSongs => Some(&mut self.liked_songs),
            Kept::LikedVideos => Some(&mut self.liked_videos),
            Kept::WatchLater => Some(&mut self.later),
            _ => Some(&mut self.playlist_mut(kept)?.items),
        }
    }

    fn playlist_mut(&mut self, kept: Kept) -> Option<&mut Playlist> {
        let (lists, id) = match kept {
            Kept::Songs(id) => (&mut self.songs, id),
            Kept::Videos(id) => (&mut self.videos, id),
            _ => return None,
        };
        lists.iter_mut().find(|list| list.id == id)
    }
}

/// What `kept` is on the disk, unless it is made of the files on this computer.
fn place(kept: Kept) -> Option<List> {
    match kept {
        Kept::LikedSongs => Some(List::LikedSongs),
        Kept::LikedVideos => Some(List::LikedVideos),
        Kept::WatchLater => Some(List::WatchLater),
        Kept::Songs(id) | Kept::Videos(id) => Some(List::Playlist(id)),
        Kept::Album(_) | Kept::Artist(_) | Kept::Folder(_) => None,
    }
}

impl SomeApp {
    /// What is in `kept`, in the order it is shown and played in.
    pub fn kept_items(&self, kept: Kept) -> Items {
        let items = match kept {
            Kept::Album(_) | Kept::Artist(_) | Kept::Folder(_) => self.device.items(kept),
            _ => self.library.items(kept),
        };
        let items = items.cloned().unwrap_or_default();
        self.views.sorted(listing(kept), &items)
    }

    fn change_library(&mut self, change: impl FnOnce(&mut Library, &Keeper)) {
        // What was selected may be at another place, or gone.
        self.selection = None;
        change(Rc::make_mut(&mut self.library), &self.services.library);
    }

    /// Puts `items` in `kept`, or takes them out of it.
    pub fn keep(&mut self, kept: Kept, items: &[Media], keep: bool) {
        self.change_library(|library, keeper| {
            if let (Some(shown), Some(list)) = (library.items_mut(kept), place(kept)) {
                *shown = changed(shown, items, keep);
                keeper.keep(list, items, keep);
            }
        });
    }

    pub fn like(&mut self, items: &[Media], like: bool) {
        if let Some(kept) = items.first().and_then(Kept::likes) {
            self.keep(kept, items, like);
        }
    }

    /// Saves albums or playlists, or forgets them.
    pub fn save(&mut self, lists: &[Media], save: bool) {
        self.change_library(|library, keeper| {
            let (saved, list) = if matches!(lists.first(), Some(Media::Videos(_))) {
                (&mut library.saved_videos, List::SavedVideos)
            } else {
                (&mut library.saved_music, List::SavedMusic)
            };
            *saved = changed(saved, lists, save);
            keeper.keep(list, lists, save);
        });
    }

    /// Takes `items`, which don't exist any more, out of every list.
    pub fn forget_everywhere(&mut self, items: &[Media]) {
        self.change_library(|library, keeper| {
            let playlists = library.songs.iter().map(|list| Kept::Songs(list.id));
            let playlists =
                playlists.chain(library.videos.iter().map(|list| Kept::Videos(list.id)));
            let own = [Kept::LikedSongs, Kept::LikedVideos, Kept::WatchLater];
            let all: Vec<Kept> = playlists.chain(own).collect();
            for kept in &all {
                if let Some(list) = library.items_mut(*kept) {
                    *list = changed(list, items, false);
                }
            }
            let (lists, ids) = (all.into_iter().filter_map(place), ids(items));
            let lists: Vec<List> = lists.collect();
            keeper.write(move |library| library.take(&lists, &ids));
        });
    }

    /// Has every list, and the queue, say of the songs in `files` what these do: they were just read,
    /// and a list remembers a song as it was when it was put there.
    pub fn follow_files(&mut self, files: &[Media]) {
        let files: HashMap<&str, &Media> = files.iter().map(|file| (file.id(), file)).collect();
        let newer = |song: &Media| {
            let file = files.get(song.id()).copied()?;
            (file != song).then(|| file.clone())
        };
        self.deck.queue.correct(newer);
        let playlists = self.library.songs.iter().map(|list| Kept::Songs(list.id));
        let lists = playlists.chain([Kept::LikedSongs]).filter(|kept| {
            let songs = self.library.items(*kept);
            songs.is_some_and(|songs| songs.iter().any(|song| newer(song).is_some()))
        });
        let lists: Vec<Kept> = lists.collect();
        if lists.is_empty() {
            return;
        }
        self.change_library(|library, keeper| {
            for kept in &lists {
                if let Some(songs) = library.items_mut(*kept) {
                    let song = |song: &Media| newer(song).unwrap_or_else(|| song.clone());
                    *songs = Items::new(songs.iter().map(song).collect());
                }
            }
            let lists: Vec<List> = lists.into_iter().filter_map(place).collect();
            let songs = files.values().filter_map(|file| file.song()).cloned();
            let songs: Vec<_> = songs.collect();
            keeper.write(move |library| library.update(&lists, &songs));
        });
    }

    /// Makes a playlist of videos or of songs called `name` with `items` in it.
    pub fn make_playlist(&mut self, videos: bool, name: SharedString, items: &[Media]) {
        self.change_library(|library, keeper| {
            let list = OwnPlaylist {
                id: Uuid::new_v4(),
                name: name.to_string(),
            };
            let lists = if videos {
                &mut library.videos
            } else {
                &mut library.songs
            };
            lists.push(Playlist {
                id: list.id,
                name,
                items: changed(&[], items, true),
            });
            let items = items.to_vec();
            keeper.write(move |library| {
                library.make_playlist(videos, &list);
                put(library, List::Playlist(list.id), &items);
            });
        });
    }

    pub fn rename_playlist(&mut self, kept: Kept, name: SharedString) {
        self.change_library(|library, keeper| {
            if let Some(list) = library.playlist_mut(kept) {
                let renamed = OwnPlaylist {
                    id: list.id,
                    name: name.to_string(),
                };
                list.name = name;
                keeper.write(move |library| library.rename_playlist(kept.holds_videos(), &renamed));
            }
        });
    }

    /// Deletes the playlist `kept`, and leaves its page.
    pub fn delete_playlist(&mut self, kept: Kept) {
        self.change_library(|library, keeper| {
            let (lists, id) = match kept {
                Kept::Songs(id) => (&mut library.songs, id),
                Kept::Videos(id) => (&mut library.videos, id),
                _ => return,
            };
            lists.retain(|list| list.id != id);
            keeper.write(move |library| library.delete_playlist(kept.holds_videos(), id));
        });
        self.retain_pages(|_, page| *page != Page::Kept(kept));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample;
    use core::prelude::v1::test;
    use gpui_kit::TestAppContext;

    #[test]
    fn nothing_is_in_a_list_twice() {
        let songs = sample::songs(4);
        let list = changed(&songs[..2], &[&songs[1..], &songs[3..]].concat(), true);
        assert_eq!(ids(&list), ["song-0", "song-1", "song-2", "song-3"]);
        let list = changed(&list, &songs[1..3], false);
        assert_eq!(ids(&list), ["song-0", "song-3"]);
        assert!(holds_all(&list, &songs[..1]) && !holds_all(&list, &songs[..2]));
        assert!(!holds_all(&list, &[]));
    }

    #[gpui_kit::test]
    fn a_library_is_the_same_the_next_time(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit_material::init(cx);
        });
        let (app, cx) =
            cx.add_window_view(|window, cx| SomeApp::new(sample::services(), window, cx));
        app.update(cx, |app, _| {
            sample::keep(app);
            app.keep(Kept::LikedSongs, &sample::songs(3), false);
            app.save(&sample::collections(1, 2), false);
            let list = |index| sample::playlist(app, false, index);
            let (first, second, last) = (list(0), list(1), list(15));
            app.rename_playlist(first, "Other".into());
            app.delete_playlist(second);
            app.keep(last, &sample::songs(1), false);
            app.forget_everywhere(&sample::videos(2));

            app.services.library.flush();
            let read = Library::new(&app.services.library.library);
            for videos in [false, true] {
                assert_eq!(read.saved(videos), app.library.saved(videos));
                assert_eq!(read.playlists(videos), app.library.playlists(videos));
            }
            for kept in [Kept::LikedSongs, Kept::LikedVideos, Kept::WatchLater, last] {
                assert!(!read.items(kept).unwrap().is_empty());
                assert_eq!(read.items(kept), app.library.items(kept));
            }
            assert_eq!(read.title(first), "Other");
            assert_eq!(read.items(second), None);
            // What a video had when it was kept says nothing about it later.
            let video = read.later[0].video().unwrap();
            assert_eq!((video.views, video.published), (None, None));
        });
    }

    #[test]
    fn a_cover_is_made_of_four_songs_or_one() {
        let list = |items| Library {
            songs: vec![Playlist {
                id: Uuid::nil(),
                name: "List".into(),
                items,
            }],
            ..Library::default()
        };
        let covers = |count| {
            list(sample::songs(count))
                .shown(Kept::Songs(Uuid::nil()))
                .covers
                .len()
        };
        assert_eq!([0, 1, 3, 4, 9].map(covers), [0, 1, 1, 4, 4]);
    }
}
