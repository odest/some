use some_core::{Page, music};

use crate::youtube::{Playlist, Video};
use crate::{Core, Result};

/// An artist by their name, with the page it leads to if they have one.
#[derive(uniffi::Record)]
pub struct Link {
    pub id: Option<String>,
    pub name: String,
}

impl From<music::Link> for Link {
    fn from(link: music::Link) -> Self {
        Self {
            id: link.id,
            name: link.name,
        }
    }
}

impl From<Link> for music::Link {
    fn from(link: Link) -> Self {
        Self {
            id: link.id,
            name: link.name,
        }
    }
}

fn links(links: Vec<music::Link>) -> Vec<Link> {
    links.into_iter().map(Link::from).collect()
}

#[derive(uniffi::Record)]
pub struct Song {
    pub id: String,
    pub title: String,
    pub artists: Vec<Link>,
    pub album: Option<String>,
    pub cover: Option<String>,
    pub seconds: Option<i64>,
}

impl From<music::Song> for Song {
    fn from(song: music::Song) -> Self {
        Self {
            id: song.id,
            title: song.title,
            artists: links(song.artists),
            album: song.album,
            cover: song.cover,
            seconds: song.seconds.map(|seconds| seconds as i64),
        }
    }
}

/// A music video or an episode of a podcast.
#[derive(uniffi::Record)]
pub struct Clip {
    pub video: Video,
    /// What YouTube Music says about it, such as "Daft Punk • 1.2M views • 3:45"
    pub details: Option<String>,
    /// Those of its artists that have a page
    pub artists: Vec<Link>,
}

/// An album or a playlist of songs.
#[derive(uniffi::Record)]
pub struct Collection {
    pub id: String,
    pub title: String,
    /// What YouTube Music says about it, such as "Album • Daft Punk"
    pub details: Option<String>,
    pub cover: Option<String>,
    pub artists: Vec<Link>,
    /// Whether it is an album, a single, or an EP rather than a playlist
    pub album: bool,
}

impl From<music::Collection> for Collection {
    fn from(collection: music::Collection) -> Self {
        Self {
            album: collection.is_album(),
            id: collection.id,
            title: collection.title,
            details: collection.details,
            cover: collection.cover,
            artists: links(collection.artists),
        }
    }
}

#[derive(uniffi::Record)]
pub struct Artist {
    pub id: String,
    pub name: String,
    /// Such as "2.4M monthly audience"
    pub details: Option<String>,
    pub picture: Option<String>,
}

impl From<music::Artist> for Artist {
    fn from(artist: music::Artist) -> Self {
        Self {
            id: artist.id,
            name: artist.name,
            details: artist.details,
            picture: artist.picture,
        }
    }
}

/// Something YouTube Music lists.
#[derive(uniffi::Enum)]
pub enum MusicItem {
    Song { song: Song },
    Video { clip: Clip },
    Collection { collection: Collection },
    Artist { artist: Artist },
    Podcast { podcast: Playlist },
}

impl From<music::Item> for MusicItem {
    fn from(item: music::Item) -> Self {
        match item {
            music::Item::Song(song) => Self::Song { song: song.into() },
            music::Item::Video(clip) => Self::Video {
                clip: Clip {
                    video: clip.video.into(),
                    details: clip.details,
                    artists: links(clip.artists),
                },
            },
            music::Item::Collection(collection) => Self::Collection {
                collection: collection.into(),
            },
            music::Item::Artist(artist) => Self::Artist {
                artist: artist.into(),
            },
            music::Item::Podcast(podcast) => Self::Podcast {
                podcast: podcast.into(),
            },
        }
    }
}

fn items(items: Vec<music::Item>) -> Vec<MusicItem> {
    items.into_iter().map(MusicItem::from).collect()
}

/// Part of the results of one kind, and what to ask for the next part with.
#[derive(uniffi::Record)]
pub struct MusicItems {
    pub items: Vec<MusicItem>,
    pub next: Option<String>,
}

impl From<Page<music::Item>> for MusicItems {
    fn from(page: Page<music::Item>) -> Self {
        Self {
            items: items(page.items),
            next: page.next,
        }
    }
}

/// Part of what plays, and what to ask for the next part with.
#[derive(uniffi::Record)]
pub struct Songs {
    pub songs: Vec<Song>,
    pub next: Option<String>,
}

impl From<Page<music::Song>> for Songs {
    fn from(page: Page<music::Song>) -> Self {
        Self {
            songs: page.items.into_iter().map(Song::from).collect(),
            next: page.next,
        }
    }
}

/// What the home page can be narrowed to, such as "Focus" or "Party".
#[derive(uniffi::Record)]
pub struct Mood {
    pub title: String,
    /// What asks for it
    pub key: String,
}

/// Things under a title that belong together. All are of one kind.
#[derive(uniffi::Record)]
pub struct Shelf {
    pub title: String,
    pub items: Vec<MusicItem>,
}

fn shelves(shelves: Vec<music::Shelf>) -> Vec<Shelf> {
    let shelf = |shelf: music::Shelf| Shelf {
        title: shelf.title,
        items: items(shelf.items),
    };
    shelves.into_iter().map(shelf).collect()
}

#[derive(uniffi::Record)]
pub struct Home {
    pub moods: Vec<Mood>,
    pub shelves: Vec<Shelf>,
}

/// Where a button on YouTube Music starts playing.
#[derive(uniffi::Record)]
pub struct Watch {
    /// The song to start with
    pub song: Option<String>,
    /// The playlist whose songs play
    pub playlist: Option<String>,
    /// Anything else YouTube Music wants told, such as that it is a radio
    pub params: Option<String>,
}

impl From<Watch> for music::Watch {
    fn from(watch: Watch) -> Self {
        Self {
            song: watch.song,
            playlist: watch.playlist,
            params: watch.params,
        }
    }
}

impl From<music::Watch> for Watch {
    fn from(watch: music::Watch) -> Self {
        Self {
            song: watch.song,
            playlist: watch.playlist,
            params: watch.params,
        }
    }
}

/// The page of an artist. What it has none of is left out.
#[derive(uniffi::Record)]
pub struct ArtistPage {
    pub artist: Artist,
    /// What plays the artist's songs in any order
    pub shuffle: Option<Watch>,
    /// What plays songs like the artist's
    pub mix: Option<Watch>,
    pub songs: Option<TopSongs>,
    /// Albums, music videos, and other artists
    pub shelves: Vec<Shelf>,
    pub about: Option<Biography>,
}

/// An artist's most played songs.
#[derive(uniffi::Record)]
pub struct TopSongs {
    pub title: String,
    pub songs: Vec<Song>,
    /// The playlist with the rest of them
    pub list: Option<String>,
}

#[derive(uniffi::Record)]
pub struct Biography {
    pub title: String,
    pub text: String,
    /// Such as "6,128,496,727 views"
    pub views: Option<String>,
}

impl From<music::ArtistPage> for ArtistPage {
    fn from(page: music::ArtistPage) -> Self {
        Self {
            artist: page.artist.into(),
            shuffle: page.shuffle.map(Watch::from),
            mix: page.mix.map(Watch::from),
            songs: page.songs.map(|top| TopSongs {
                title: top.title,
                songs: top.songs.into_iter().map(Song::from).collect(),
                list: top.list,
            }),
            shelves: shelves(page.shelves),
            about: page.about.map(|about| Biography {
                title: about.title,
                text: about.text,
                views: about.views,
            }),
        }
    }
}

/// The kinds of things a search of YouTube Music can be narrowed to.
#[derive(Clone, Copy, uniffi::Enum)]
pub enum MusicSearch {
    Songs,
    Videos,
    Albums,
    Playlists,
    Artists,
    Podcasts,
}

impl From<MusicSearch> for music::Search {
    fn from(kind: MusicSearch) -> Self {
        match kind {
            MusicSearch::Songs => Self::Songs,
            MusicSearch::Videos => Self::Videos,
            MusicSearch::Albums => Self::Albums,
            MusicSearch::Playlists => Self::Playlists,
            MusicSearch::Artists => Self::Artists,
            MusicSearch::Podcasts => Self::Podcasts,
        }
    }
}

impl From<music::Search> for MusicSearch {
    fn from(kind: music::Search) -> Self {
        match kind {
            music::Search::Songs => Self::Songs,
            music::Search::Videos => Self::Videos,
            music::Search::Albums => Self::Albums,
            music::Search::Playlists => Self::Playlists,
            music::Search::Artists => Self::Artists,
            music::Search::Podcasts => Self::Podcasts,
        }
    }
}

/// What a search for every kind finds. Nothing is in it twice.
#[derive(uniffi::Record)]
pub struct Found {
    /// What is most likely meant
    pub best: Option<Match>,
    /// What comes with it, such as an artist's songs
    pub brought: Vec<Match>,
    /// The rest by kind, in the order the first of each came
    pub groups: Vec<Group>,
}

/// The best match of a search or what comes with it, which are of any kind.
#[derive(uniffi::Record)]
pub struct Match {
    pub item: MusicItem,
    /// What it is, as YouTube Music says it, such as "Artist" or "Episode"
    pub kind: Option<String>,
}

impl From<music::Match> for Match {
    fn from(found: music::Match) -> Self {
        Self {
            item: found.item.into(),
            kind: found.kind,
        }
    }
}

/// The results of one kind.
#[derive(uniffi::Record)]
pub struct Group {
    pub kind: MusicSearch,
    pub items: Vec<MusicItem>,
}

#[uniffi::export]
impl Core {
    /// YouTube Music's home page, or what it has for the mood with the key `mood`.
    pub fn home(&self, mood: Option<String>) -> Result<Home> {
        let home = self.music.home(mood.as_deref())?;
        let mood = |mood: music::Mood| Mood {
            title: mood.title,
            key: mood.key,
        };
        Ok(Home {
            moods: home.moods.into_iter().map(mood).collect(),
            shelves: shelves(home.shelves),
        })
    }

    /// The songs, albums, and playlists that are new and popular.
    pub fn explore(&self) -> Result<Vec<Shelf>> {
        Ok(shelves(self.music.explore()?))
    }

    /// The page of the artist `id`.
    pub fn artist(&self, id: &str) -> Result<ArtistPage> {
        Ok(self.music.artist(id)?.into())
    }

    /// What YouTube Music finds for `words`, of every kind.
    pub fn search_music(&self, words: &str) -> Result<Found> {
        let found = self.music.search(words)?;
        let group = |(kind, found): (music::Search, _)| Group {
            kind: kind.into(),
            items: items(found),
        };
        Ok(Found {
            best: found.best.map(Match::from),
            brought: found.brought.into_iter().map(Match::from).collect(),
            groups: music::by_kind(found.rest).into_iter().map(group).collect(),
        })
    }

    /// The start of what YouTube Music finds for `words` of one kind.
    pub fn search_music_for(&self, words: &str, kind: MusicSearch) -> Result<MusicItems> {
        Ok(self.music.search_for(words, kind.into())?.into())
    }

    /// The results of `kind` that `next` leads to.
    pub fn search_music_after(&self, next: &str, kind: MusicSearch) -> Result<MusicItems> {
        Ok(self.music.search_after(next, kind.into())?.into())
    }

    /// What plays when `watch` is started, or what follows `after` in it.
    pub fn queue(&self, watch: Watch, after: Option<String>) -> Result<Songs> {
        Ok(self.music.queue(&watch.into(), after.as_deref())?.into())
    }

    /// The songs of the album or playlist `id`, or what follows `after` among them. An album's are
    /// given its `title` and its `cover` where they don't name it.
    pub fn songs(
        &self,
        id: String,
        title: String,
        cover: Option<String>,
        after: Option<String>,
    ) -> Result<Songs> {
        let collection = music::Collection {
            id,
            title,
            details: None,
            cover,
            artists: Vec::new(),
        };
        Ok(self.music.songs(&collection, after.as_deref())?.into())
    }

    /// The song or the music video `id`, as a song.
    pub fn song(&self, id: &str) -> Result<Song> {
        Ok(self.music.song(id)?.into())
    }

    /// The ID of the video of the song `id`: the song itself if it is a video, or its music video,
    /// which not every song has.
    pub fn video_of(&self, id: &str) -> Result<Option<String>> {
        Ok(self.music.video_of(id)?)
    }
}
