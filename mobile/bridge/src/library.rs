use some_core::library::{self, List, OwnPlaylist, Uuid};
use some_core::{File, music, youtube};

use crate::music::{Collection, Song};
use crate::youtube::{Playlist, Subscription, Video};

/// What the user keeps. See `some_core::library`. Not called `Library`, which JNA has already.
#[derive(uniffi::Object)]
pub struct UserLibrary(pub(crate) library::Library);

/// Which list something is in.
#[derive(uniffi::Enum)]
pub enum KeptList {
    LikedSongs,
    LikedVideos,
    WatchLater,
    SavedMusic,
    SavedVideos,
    Subscriptions,
    /// What is in the user's own playlist with this ID, a UUID
    Playlist {
        id: String,
    },
}

/// A song in a list.
#[derive(uniffi::Record)]
pub struct KeptSong {
    /// The ID of one on this phone is its address.
    pub song: Song,
    pub on_phone: bool,
}

/// A video in a list.
#[derive(uniffi::Record)]
pub struct KeptClip {
    /// The ID of one on this phone is its address.
    pub video: Video,
    pub on_phone: bool,
}

/// A playlist of the user's own. What is in it is in [`KeptList::Playlist`].
#[derive(uniffi::Record)]
pub struct NamedPlaylist {
    /// A UUID
    pub id: String,
    pub name: String,
}

fn uuid(id: &str) -> Uuid {
    Uuid::parse_str(id).unwrap_or_default()
}

impl From<KeptList> for List {
    fn from(list: KeptList) -> Self {
        match list {
            KeptList::LikedSongs => Self::LikedSongs,
            KeptList::LikedVideos => Self::LikedVideos,
            KeptList::WatchLater => Self::WatchLater,
            KeptList::SavedMusic => Self::SavedMusic,
            KeptList::SavedVideos => Self::SavedVideos,
            KeptList::Subscriptions => Self::Subscriptions,
            KeptList::Playlist { id } => Self::Playlist(uuid(&id)),
        }
    }
}

/// Marks what is on this phone, where the address says all there is to know.
fn file(on_phone: bool, address: &str) -> Option<File> {
    on_phone.then(|| File {
        path: address.into(),
        size: 0,
        added: 0,
    })
}

impl From<music::Song> for KeptSong {
    fn from(song: music::Song) -> Self {
        Self {
            on_phone: song.file.is_some(),
            song: song.into(),
        }
    }
}

impl From<KeptSong> for music::Song {
    fn from(KeptSong { song, on_phone }: KeptSong) -> Self {
        Self {
            file: file(on_phone, &song.id),
            id: song.id,
            title: song.title,
            artists: song.artists.into_iter().map(Into::into).collect(),
            album: song.album,
            cover: song.cover,
            seconds: count(song.seconds),
        }
    }
}

impl From<youtube::Video> for KeptClip {
    fn from(video: youtube::Video) -> Self {
        Self {
            on_phone: video.file.is_some(),
            video: video.into(),
        }
    }
}

impl From<KeptClip> for youtube::Video {
    fn from(KeptClip { video, on_phone }: KeptClip) -> Self {
        Self {
            file: file(on_phone, &video.id),
            id: video.id,
            title: video.title,
            channel: video.channel,
            channel_id: video.channel_id,
            avatar: video.avatar,
            thumbnail: video.thumbnail,
            live: video.live,
            seconds: count(video.seconds),
            views: count(video.views),
            published: video.published,
            remark: None,
        }
    }
}

impl From<Collection> for music::Collection {
    fn from(collection: Collection) -> Self {
        Self {
            id: collection.id,
            title: collection.title,
            details: collection.details,
            cover: collection.cover,
            artists: collection.artists.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<Playlist> for youtube::Playlist {
    fn from(playlist: Playlist) -> Self {
        Self {
            id: playlist.id,
            title: playlist.title,
            thumbnail: playlist.thumbnail,
            square: playlist.square,
            channel: playlist.channel,
            channel_id: playlist.channel_id,
            avatar: playlist.avatar,
            videos: count(playlist.videos),
            mix: playlist.mix,
        }
    }
}

fn count(number: Option<i64>) -> Option<u64> {
    number.and_then(|number| number.try_into().ok())
}

fn all<T, U: From<T>>(items: Vec<T>) -> Vec<U> {
    items.into_iter().map(U::from).collect()
}

/// How often the lists were changed. Where videos were left is only read when one is opened.
fn changes(library: &library::Library) -> (library::Changes, i64) {
    let changes = library.changes();
    (changes, (changes.here + changes.there) as i64)
}

#[uniffi::export]
impl UserLibrary {
    /// The library in `file`, or an empty one that is gone with the app if that can't be used.
    #[uniffi::constructor]
    pub fn new(file: &str) -> Self {
        Self(library::Library::open(file.as_ref()))
    }

    /// Waits until the lists were changed other than `seen` times, and says how often. That starts
    /// from 0 with every start of the app.
    pub fn changed_after(&self, seen: i64) -> Option<i64> {
        loop {
            let (changes, count) = changes(&self.0);
            if count != seen {
                return Some(count);
            }
            self.0.changed_after(changes)?;
        }
    }

    /// Ends the waiting of [`Self::changed_after`]. Not called `close`, which Kotlin's side has.
    pub fn finish(&self) {
        self.0.close();
    }

    /// The songs in `list`, in the order they were added, as everything else here.
    pub fn songs(&self, list: KeptList) -> Vec<KeptSong> {
        all(self.0.items::<music::Song>(list.into()))
    }

    pub fn videos(&self, list: KeptList) -> Vec<KeptClip> {
        all(self.0.items::<youtube::Video>(list.into()))
    }

    pub fn saved_music(&self) -> Vec<Collection> {
        all(self.0.items::<music::Collection>(List::SavedMusic))
    }

    pub fn saved_videos(&self) -> Vec<Playlist> {
        all(self.0.items::<youtube::Playlist>(List::SavedVideos))
    }

    pub fn subscriptions(&self) -> Vec<Subscription> {
        let channels = self.0.items(List::Subscriptions).into_iter();
        let channel = |some_core::Subscription { id, name }| Subscription { id, name };
        channels.map(channel).collect()
    }

    /// The user's own playlists of `videos` or of songs.
    pub fn playlists(&self, videos: bool) -> Vec<NamedPlaylist> {
        let lists = self.0.items(List::playlists(videos)).into_iter();
        let list = |OwnPlaylist { id, name }| NamedPlaylist {
            id: id.to_string(),
            name,
        };
        lists.map(list).collect()
    }

    /// Puts `songs` in `list` after the others. One that is there already keeps its place, as with
    /// everything else here.
    pub fn keep_songs(&self, list: KeptList, songs: Vec<KeptSong>) {
        self.0.put::<music::Song>(list.into(), &all(songs));
    }

    pub fn keep_videos(&self, list: KeptList, videos: Vec<KeptClip>) {
        self.0.put::<youtube::Video>(list.into(), &all(videos));
    }

    pub fn save_music(&self, collections: Vec<Collection>) {
        let collections: Vec<music::Collection> = all(collections);
        self.0.put(List::SavedMusic, &collections);
    }

    pub fn save_videos(&self, playlists: Vec<Playlist>) {
        let playlists: Vec<youtube::Playlist> = all(playlists);
        self.0.put(List::SavedVideos, &playlists);
    }

    pub fn subscribe(&self, channels: Vec<Subscription>) {
        let channel = |Subscription { id, name }| some_core::Subscription { id, name };
        let channels: Vec<_> = channels.into_iter().map(channel).collect();
        self.0.put(List::Subscriptions, &channels);
    }

    /// Takes what has one of `ids` out of `lists`.
    pub fn take(&self, lists: Vec<KeptList>, ids: Vec<String>) {
        self.0.take(&all::<_, List>(lists), &ids);
    }

    pub fn clear(&self, list: KeptList) {
        self.0.clear(list.into());
    }

    /// Has `lists` say of `songs`, as far as they are there, what these do.
    pub fn update_songs(&self, lists: Vec<KeptList>, songs: Vec<KeptSong>) {
        self.0
            .update::<music::Song>(&all::<_, List>(lists), &all(songs));
    }

    pub fn make_playlist(&self, videos: bool, playlist: NamedPlaylist) {
        self.0.make_playlist(videos, &playlist.into());
    }

    pub fn rename_playlist(&self, videos: bool, playlist: NamedPlaylist) {
        self.0.rename_playlist(videos, &playlist.into());
    }

    pub fn delete_playlist(&self, videos: bool, id: &str) {
        self.0.delete_playlist(videos, uuid(id));
    }

    /// Where the video `key` was left, in seconds, unless it is to start over.
    pub fn left(&self, key: &str) -> Option<f64> {
        self.0.left(key)
    }

    /// Keeps where the video `key` was left, or forgets it, for it to start over.
    pub fn leave(&self, key: &str, seconds: Option<f64>) {
        self.0.leave(key, seconds);
    }
}

impl From<NamedPlaylist> for OwnPlaylist {
    fn from(playlist: NamedPlaylist) -> Self {
        Self {
            id: uuid(&playlist.id),
            name: playlist.name,
        }
    }
}
