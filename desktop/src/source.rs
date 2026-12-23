//! Where what the app shows comes from.

use std::{
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
    thread,
};

use some_core::{
    Http, Page, Result, Saving, Store,
    hls::Subtitles,
    music::{self, ArtistPage, Collection, Mood, Music, Song, Watch},
    sponsorblock::{Skip, SponsorBlock},
    youtube::{self, ChannelPage, Details, Newest, Playlist, Search, Stream, Tab, YouTube},
};

use crate::{
    language,
    media::{Items, Media},
    shell, system, words,
};

/// What a list asks for.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Query {
    /// What YouTube finds for these words
    Videos(String, Search),
    /// What YouTube Music finds for these words, of one kind
    Music(String, music::Search),
    /// What it finds of every kind: the best match, and a shelf of each kind
    AllMusic(String),
    /// The songs of an album or a playlist
    Songs(Collection),
    /// The home page of YouTube Music with what is new, or what is there for a mood
    MusicHome(Option<String>),
    /// The artist with this ID
    Artist(String),
    /// The channel with this ID, and one of its lists or the first one it has
    Channel(String, Option<Tab>),
    /// The videos of the playlist with this ID
    Playlist(String),
    /// What is live now
    Live,
}

/// Part of a list, and what to ask for the next part with.
#[derive(Default)]
pub struct Part {
    /// What the list is of, which comes with its start
    pub about: Option<About>,
    pub items: Vec<Media>,
    /// The rest of a page that isn't one list
    pub shelves: Vec<Shelf<Vec<Media>>>,
    pub next: Option<String>,
}

/// What a page says beside its list.
pub enum About {
    /// Its list is taken out
    Channel(ChannelPage),
    /// The top songs are the list, and the shelves are taken out too
    Artist(ArtistPage),
    /// What the home page of YouTube Music can be narrowed to
    Moods(Vec<Mood>),
    Playlist(Playlist),
}

impl About {
    /// Adds to `item` of the list what is true of all of them, so that it isn't said there.
    pub fn complete(&self, item: &mut Media) {
        let Self::Channel(ChannelPage { channel, .. }) = self else {
            return;
        };
        let (name, id, avatar) = match item {
            Media::Video(video) => (&mut video.channel, &mut video.channel_id, &mut video.avatar),
            Media::Videos(list) => (&mut list.channel, &mut list.channel_id, &mut list.avatar),
            _ => return,
        };
        if name.is_none() {
            *name = Some(channel.name.clone());
            *id = Some(channel.id.clone());
        }
        if avatar.is_none() && id.as_ref() == Some(&channel.id) {
            avatar.clone_from(&channel.avatar);
        }
    }
}

/// Items under a title.
#[derive(Clone)]
pub struct Shelf<I = Items> {
    pub title: String,
    pub items: I,
}

impl Part {
    fn about(self, about: About) -> Self {
        Self {
            about: Some(about),
            ..self
        }
    }
}

/// Answers what the app asks for. The calls block until the answer is there.
pub trait Source: Send + Sync {
    /// The start of a list, or what follows `after` in it.
    fn part(&self, query: &Query, after: Option<&str>) -> Result<Part>;

    /// What others search for that starts with `words`.
    fn suggestions(&self, words: &str) -> Result<Vec<String>>;

    /// The video `id`, ready to play.
    fn stream(&self, id: &str) -> Result<Stream>;

    /// What is around the video `id`.
    fn details(&self, id: &str) -> Result<Details>;

    /// The text of `subtitles`, as WebVTT.
    fn subtitles(&self, subtitles: &Subtitles) -> Result<String>;

    /// The parts to skip in the video `id`.
    fn skips(&self, id: &str) -> Result<Vec<Skip>>;

    /// The start of what YouTube Music plays for `watch`, or what follows `after` in it.
    fn queue(&self, watch: &Watch, after: Option<&str>) -> Result<Page<Song>>;

    /// The song or the music video `id`, as a song.
    fn song(&self, id: &str) -> Result<Song>;

    /// The ID of the video of the song `id`, if it has one.
    fn video_of(&self, id: &str) -> Result<Option<String>>;

    /// Saves `stream` at `path`, as [`YouTube::save`] does.
    fn save(
        &self,
        stream: &Stream,
        saving: Saving,
        path: &Path,
        stop: &AtomicBool,
        progress: &dyn Fn(f32),
    ) -> Result<()>;

    /// The file at `url`.
    fn file(&self, url: &str) -> Result<Vec<u8>>;

    /// What the channel `id` uploaded last.
    fn newest(&self, id: &str) -> Result<Newest>;

    /// The address of the picture of the channel `id`, if it has one.
    fn picture(&self, id: &str) -> Result<Option<String>>;
}

/// What the app works with outside itself.
#[derive(Clone)]
pub struct Services {
    pub source: Arc<dyn Source>,
    pub store: Store,
    /// What can be asked for again, and is only kept to have it sooner
    pub cache: Store,
    /// Whether anything is really played, rather than only shown
    pub plays: bool,
    /// Says where on this computer the user has music and videos, if it is looked for them
    pub folders: Option<fn() -> Vec<PathBuf>>,
    /// Says where songs and videos are saved to, if they are really saved
    pub saved: Option<fn(Saving) -> Option<PathBuf>>,
}

impl Services {
    /// YouTube itself, and what the user keeps on this computer.
    pub fn new() -> Self {
        let store = |folder: Option<PathBuf>| {
            if folder.is_none() {
                log::error!("there is no folder to keep things in");
            }
            folder.map_or_else(Store::default, |folder| Store::new(folder.join("Some")))
        };
        Self {
            source: Arc::new(Online::new()),
            store: store(dirs::data_dir()),
            cache: store(dirs::cache_dir()),
            plays: true,
            folders: Some(shell::media_folders),
            saved: Some(shell::save_folder),
        }
    }
}

/// YouTube and YouTube Music.
struct Online {
    youtube: YouTube,
    music: Music,
    sponsorblock: SponsorBlock,
    http: Http,
}

impl Online {
    fn new() -> Self {
        let http = Http::default();
        let region = system::region();
        Self {
            youtube: YouTube::new(http.clone(), &region),
            music: Music::new(http.clone(), &region),
            sponsorblock: SponsorBlock::new(http.clone()),
            http,
        }
    }
}

impl Online {
    /// YouTube Music in the language of the app.
    fn music(&self) -> Music {
        self.music.speaking(language::code())
    }

    /// The home page of YouTube Music and the shelves of its page of what is new.
    fn music_home(&self) -> Result<Part> {
        let music = self.music();
        let (home, new) = thread::scope(|scope| {
            let new = scope.spawn(|| music.explore());
            (music.home(None), new.join())
        });
        let mut home = home?;
        match new {
            Ok(Ok(new)) => home.shelves.extend(new),
            Ok(Err(error)) => log::warn!("couldn't get what is new: {error}"),
            Err(_) => log::warn!("couldn't read what is new"),
        }
        Ok(Part::from(home.shelves).about(About::Moods(home.moods)))
    }
}

impl Source for Online {
    fn part(&self, query: &Query, after: Option<&str>) -> Result<Part> {
        match (query, after) {
            (Query::Videos(_, kind), Some(next)) => {
                Ok(self.youtube.search_after(next, *kind)?.into())
            }
            (Query::Videos(words, kind), None) => Ok(self.youtube.search(words, *kind)?.into()),
            (Query::Music(_, kind), Some(next)) => {
                Ok(self.music().search_after(next, *kind)?.into())
            }
            (Query::Music(words, kind), None) => Ok(self.music().search_for(words, *kind)?.into()),
            (Query::Songs(list), after) => Ok(self.music().songs(list, after)?.into()),
            (Query::MusicHome(None), _) => self.music_home(),
            (Query::MusicHome(mood), _) => Ok(self.music().home(mood.as_deref())?.shelves.into()),
            (Query::Artist(id), _) => {
                let mut page = self.music().artist(id)?;
                let shelves = std::mem::take(&mut page.shelves);
                let songs = page
                    .songs
                    .as_mut()
                    .map(|top| std::mem::take(&mut top.songs));
                Ok(Part {
                    items: songs.into_iter().flatten().map(Media::Song).collect(),
                    ..Part::from(shelves).about(About::Artist(page))
                })
            }
            (Query::Channel(..) | Query::Playlist(_), Some(next)) => {
                Ok(self.youtube.after(next)?.into())
            }
            (Query::Channel(id, tab), None) => {
                let mut page = self.youtube.channel(id, *tab)?;
                let list = std::mem::take(&mut page.list);
                Ok(Part::from(list).about(About::Channel(page)))
            }
            (Query::Playlist(id), None) => {
                let page = self.youtube.playlist(id)?;
                Ok(Part::from(page.list).about(About::Playlist(page.playlist)))
            }
            (Query::Live, Some(next)) => Ok(self.youtube.live_after(next)?.into()),
            (Query::Live, None) => Ok(self.youtube.live()?.into()),
            (Query::AllMusic(words), _) => {
                let found = self.music().search(words)?;
                let shelf = |(kind, items): (_, Vec<music::Item>)| Shelf {
                    title: words::kind(kind).to_owned(),
                    items: items.into_iter().map(Media::from).collect(),
                };
                Ok(Part {
                    items: found.best.into_iter().map(Media::from).collect(),
                    shelves: found.groups.into_iter().map(shelf).collect(),
                    ..Part::default()
                })
            }
        }
    }

    fn suggestions(&self, words: &str) -> Result<Vec<String>> {
        self.youtube.suggestions(words, language::code())
    }

    fn stream(&self, id: &str) -> Result<Stream> {
        self.youtube.stream(id)
    }

    fn details(&self, id: &str) -> Result<Details> {
        self.youtube.details(id)
    }

    fn subtitles(&self, subtitles: &Subtitles) -> Result<String> {
        self.youtube.subtitles(subtitles)
    }

    fn skips(&self, id: &str) -> Result<Vec<Skip>> {
        self.sponsorblock.skips(id)
    }

    fn queue(&self, watch: &Watch, after: Option<&str>) -> Result<Page<Song>> {
        self.music().queue(watch, after)
    }

    fn song(&self, id: &str) -> Result<Song> {
        self.music().song(id)
    }

    fn video_of(&self, id: &str) -> Result<Option<String>> {
        self.music().video_of(id)
    }

    fn save(
        &self,
        stream: &Stream,
        saving: Saving,
        path: &Path,
        stop: &AtomicBool,
        progress: &dyn Fn(f32),
    ) -> Result<()> {
        self.youtube.save(stream, saving, path, stop, progress)
    }

    fn file(&self, url: &str) -> Result<Vec<u8>> {
        self.http.bytes(url, &[])
    }

    fn newest(&self, id: &str) -> Result<Newest> {
        self.youtube.newest(id)
    }

    fn picture(&self, id: &str) -> Result<Option<String>> {
        Ok(self.youtube.channel(id, None)?.channel.avatar)
    }
}

impl<T: Into<Media>> From<Page<T>> for Part {
    fn from(page: Page<T>) -> Self {
        Self {
            items: page.items.into_iter().map(T::into).collect(),
            next: page.next,
            ..Self::default()
        }
    }
}

impl From<Vec<music::Shelf>> for Part {
    fn from(shelves: Vec<music::Shelf>) -> Self {
        let shelf = |shelf: music::Shelf| Shelf {
            title: shelf.title,
            items: shelf.items.into_iter().map(Media::from).collect(),
        };
        Self {
            shelves: shelves.into_iter().map(shelf).collect(),
            ..Self::default()
        }
    }
}

impl From<Song> for Media {
    fn from(song: Song) -> Self {
        Self::Song(song)
    }
}

impl From<music::Item> for Media {
    fn from(item: music::Item) -> Self {
        match item {
            music::Item::Song(song) => Self::Song(song),
            music::Item::Video(video) => Self::Video(video),
            music::Item::Collection(collection) => Self::Music(collection),
            music::Item::Artist(artist) => Self::Artist(artist),
            music::Item::Podcast(podcast) => Self::Videos(podcast),
        }
    }
}

impl From<youtube::Item> for Media {
    fn from(item: youtube::Item) -> Self {
        match item {
            youtube::Item::Video(video) => Self::Video(video),
            youtube::Item::Channel(channel) => Self::Channel(channel),
            youtube::Item::Playlist(playlist) => Self::Videos(playlist),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample;
    use core::prelude::v1::test;

    #[test]
    fn a_channels_videos_are_by_it() {
        let channel = sample::a_channel(1);
        let about = About::Channel(ChannelPage {
            channel: channel.clone(),
            handle: None,
            banner: None,
            tabs: Vec::new(),
            open: None,
            list: Page::default(),
        });
        let mut short = Media::Video(some_core::youtube::Video::default());
        about.complete(&mut short);
        let by = short.channel().unwrap();
        assert_eq!((by.id, by.picture), (Some(channel.id), channel.avatar));

        // A playlist on its page can be another channel's.
        let mut other = Media::Videos(sample::a_playlist(2));
        about.complete(&mut other);
        assert_eq!(other, Media::Videos(sample::a_playlist(2)));
    }
}
