//! What the user keeps: likes, videos for later, playlists of their own, and the albums and the
//! playlists they saved.

use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

use gpui_kit::SharedString;
use serde::{Deserialize, Serialize};
use some_core::{
    Store,
    music::Collection,
    youtube::{self, Video},
};

use crate::{
    app::{Kept, Page, SomeApp},
    language::texts,
    media::{Items, Media, Own},
    views::{Listing, Order, Sort},
};

/// What each list is kept as.
const LIKED_SONGS: &str = "liked-songs";
const LIKED_VIDEOS: &str = "liked-videos";
const WATCH_LATER: &str = "watch-later";
const SAVED_MUSIC: &str = "saved-music";
const SAVED_VIDEOS: &str = "saved-videos";
const MUSIC_PLAYLISTS: &str = "music-playlists";
const VIDEO_PLAYLISTS: &str = "video-playlists";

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
#[derive(Clone, Default)]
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

#[derive(Clone)]
pub struct Playlist {
    id: u64,
    name: SharedString,
    items: Items,
}

/// A playlist as it is written.
#[derive(Serialize, Deserialize)]
struct Written<T> {
    id: u64,
    name: String,
    items: Vec<T>,
}

/// The songs, the videos, or whatever `pick` takes from `items`, to be written.
fn picked<T>(items: &[Media], pick: fn(&Media) -> Option<&T>) -> Vec<&T> {
    items.iter().filter_map(pick).collect()
}

fn read<T: for<'de> Deserialize<'de>>(store: &Store, name: &str, media: fn(T) -> Media) -> Items {
    let list: Vec<T> = store.read(name);
    Items::new(list.into_iter().map(media).collect())
}

fn read_playlists<T: for<'de> Deserialize<'de>>(
    store: &Store,
    name: &str,
    media: fn(T) -> Media,
) -> Vec<Playlist> {
    let lists: Vec<Written<T>> = store.read(name);
    let list = |list: Written<T>| Playlist {
        id: list.id,
        name: list.name.into(),
        items: Items::new(list.items.into_iter().map(media).collect()),
    };
    lists.into_iter().map(list).collect()
}

fn write_playlists<T: Serialize>(
    store: &Store,
    name: &str,
    lists: &[Playlist],
    pick: fn(&Media) -> Option<&T>,
) {
    let lists = lists.iter().map(|list| Written {
        id: list.id,
        name: list.name.to_string(),
        items: picked(&list.items, pick),
    });
    store.write(name, &lists.collect::<Vec<_>>());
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
        Media::Video(video) => Media::Video(Video {
            avatar: None,
            views: None,
            published: None,
            remark: None,
            ..video.clone()
        }),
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
    pub fn new(store: &Store) -> Self {
        Self {
            liked_songs: read(store, LIKED_SONGS, Media::Song),
            liked_videos: read(store, LIKED_VIDEOS, Media::Video),
            later: read(store, WATCH_LATER, Media::Video),
            saved_music: read(store, SAVED_MUSIC, Media::Music),
            saved_videos: read(store, SAVED_VIDEOS, Media::Videos),
            songs: read_playlists(store, MUSIC_PLAYLISTS, Media::Song),
            videos: read_playlists(store, VIDEO_PLAYLISTS, Media::Video),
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
        let (lists, kept): (_, fn(u64) -> Kept) = if videos {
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

    /// Writes the list `kept` is, or is one of.
    fn write(&self, kept: Kept, store: &Store) {
        match kept {
            Kept::LikedSongs => store.write(LIKED_SONGS, &picked(&self.liked_songs, Media::song)),
            Kept::LikedVideos => {
                store.write(LIKED_VIDEOS, &picked(&self.liked_videos, Media::video))
            }
            Kept::WatchLater => store.write(WATCH_LATER, &picked(&self.later, Media::video)),
            Kept::Songs(_) => write_playlists(store, MUSIC_PLAYLISTS, &self.songs, Media::song),
            Kept::Videos(_) => write_playlists(store, VIDEO_PLAYLISTS, &self.videos, Media::video),
            Kept::Album(_) | Kept::Artist(_) | Kept::Folder(_) => {}
        }
    }

    fn write_saved(&self, videos: bool, store: &Store) {
        if videos {
            store.write(SAVED_VIDEOS, &picked(&self.saved_videos, playlist));
        } else {
            store.write(SAVED_MUSIC, &picked(&self.saved_music, collection));
        }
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

    fn change_library(&mut self, change: impl FnOnce(&mut Library, &Store)) {
        // What was selected may be at another place, or gone.
        self.selection = None;
        change(Rc::make_mut(&mut self.library), &self.services.store);
    }

    /// Puts `items` in `kept`, or takes them out of it.
    pub fn keep(&mut self, kept: Kept, items: &[Media], keep: bool) {
        self.change_library(|library, store| {
            if let Some(list) = library.items_mut(kept) {
                *list = changed(list, items, keep);
                library.write(kept, store);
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
        self.change_library(|library, store| {
            let videos = matches!(lists.first(), Some(Media::Videos(_)));
            let saved = if videos {
                &mut library.saved_videos
            } else {
                &mut library.saved_music
            };
            *saved = changed(saved, lists, save);
            library.write_saved(videos, store);
        });
    }

    /// Takes `items`, which don't exist any more, out of every list.
    pub fn forget_everywhere(&mut self, items: &[Media]) {
        self.change_library(|library, store| {
            let playlists = library.songs.iter().map(|list| Kept::Songs(list.id));
            let playlists =
                playlists.chain(library.videos.iter().map(|list| Kept::Videos(list.id)));
            let own = [Kept::LikedSongs, Kept::LikedVideos, Kept::WatchLater];
            for kept in playlists.chain(own).collect::<Vec<_>>() {
                let Some(list) = library.items_mut(kept) else {
                    continue;
                };
                let rest = changed(list, items, false);
                if rest.len() < list.len() {
                    *list = rest;
                    library.write(kept, store);
                }
            }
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
        self.change_library(|library, store| {
            for kept in lists {
                if let Some(songs) = library.items_mut(kept) {
                    let song = |song: &Media| newer(song).unwrap_or_else(|| song.clone());
                    *songs = Items::new(songs.iter().map(song).collect());
                    library.write(kept, store);
                }
            }
        });
    }

    /// Makes a playlist of videos or of songs called `name` with `items` in it.
    pub fn make_playlist(&mut self, videos: bool, name: SharedString, items: &[Media]) {
        self.change_library(|library, store| {
            let ids = library
                .songs
                .iter()
                .chain(&library.videos)
                .map(|list| list.id);
            let id = ids.max().unwrap_or(0) + 1;
            let list = Playlist {
                id,
                name,
                items: changed(&[], items, true),
            };
            if videos {
                library.videos.push(list);
                library.write(Kept::Videos(id), store);
            } else {
                library.songs.push(list);
                library.write(Kept::Songs(id), store);
            }
        });
    }

    pub fn rename_playlist(&mut self, kept: Kept, name: SharedString) {
        self.change_library(|library, store| {
            if let Some(list) = library.playlist_mut(kept) {
                list.name = name;
                library.write(kept, store);
            }
        });
    }

    /// Deletes the playlist `kept`, and leaves its page.
    pub fn delete_playlist(&mut self, kept: Kept) {
        self.change_library(|library, store| {
            match kept {
                Kept::Songs(id) => library.songs.retain(|list| list.id != id),
                Kept::Videos(id) => library.videos.retain(|list| list.id != id),
                _ => {}
            }
            library.write(kept, store);
        });
        self.retain_pages(|_, page| *page != Page::Kept(kept));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample;
    use core::prelude::v1::test;

    fn ids(list: &[Media]) -> Vec<&str> {
        list.iter().map(Media::id).collect()
    }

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

    #[test]
    fn a_library_is_the_same_the_next_time() {
        let folder = std::env::temp_dir().join(format!("some-library-{}", std::process::id()));
        let store = Store::new(folder.clone());
        let mut library = Library {
            liked_songs: sample::songs(2),
            later: changed(&[], &sample::videos(2), true),
            saved_music: sample::collections(0, 2),
            saved_videos: sample::playlists(0, 2),
            ..Library::default()
        };
        for (id, count) in [(3, 5), (7, 0)] {
            library.songs.push(Playlist {
                id,
                name: format!("List {id}").into(),
                items: sample::songs(count),
            });
        }
        for kept in [Kept::LikedSongs, Kept::WatchLater, Kept::Songs(3)] {
            library.write(kept, &store);
        }
        library.write_saved(false, &store);
        library.write_saved(true, &store);
        store.flush();

        let read = Library::new(&store);
        for videos in [false, true] {
            assert_eq!(read.saved(videos), library.saved(videos));
            assert_eq!(read.playlists(videos), library.playlists(videos));
        }
        assert_eq!(read.items(Kept::LikedSongs), Some(&library.liked_songs));
        assert_eq!(read.items(Kept::WatchLater), Some(&library.later));
        assert_eq!(read.title(Kept::Songs(7)), "List 7");
        assert_eq!(read.items(Kept::Songs(4)), None);
        // What a video had when it was kept says nothing about it later.
        let video = read.later[0].video().unwrap();
        assert_eq!((video.views, video.published), (None, None));
        assert_eq!(video.title, sample::video(0));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_cover_is_made_of_four_songs_or_one() {
        let list = |items| Library {
            songs: vec![Playlist {
                id: 1,
                name: "List".into(),
                items,
            }],
            ..Library::default()
        };
        let covers = |count| {
            list(sample::songs(count))
                .shown(Kept::Songs(1))
                .covers
                .len()
        };
        assert_eq!([0, 1, 3, 4, 9].map(covers), [0, 1, 1, 4, 4]);
    }
}
