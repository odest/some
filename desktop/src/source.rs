//! Where what the app shows comes from.

use std::sync::Arc;

use some_core::{
    Http, Page, Result, Store,
    hls::Subtitles,
    music::{self, Collection, Music, Song, Watch},
    youtube::{self, Details, Search, Stream, YouTube},
};

use crate::{
    media::{Items, Media},
    system, words,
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
}

/// Part of a list, and what to ask for the next part with.
#[derive(Default)]
pub struct Part {
    pub items: Vec<Media>,
    /// The rest of a page that isn't one list
    pub shelves: Vec<Shelf<Vec<Media>>>,
    pub next: Option<String>,
}

/// Items under a title.
#[derive(Clone)]
pub struct Shelf<I = Items> {
    pub title: String,
    pub items: I,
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

    /// The start of the songs in `list`, or what follows `after` in it.
    fn songs(&self, list: &Collection, after: Option<&str>) -> Result<Page<Song>>;

    /// The start of what YouTube Music plays for `watch`, or what follows `after` in it.
    fn queue(&self, watch: &Watch, after: Option<&str>) -> Result<Page<Song>>;
}

/// What the app works with outside itself.
#[derive(Clone)]
pub struct Services {
    pub source: Arc<dyn Source>,
    pub store: Store,
    /// Whether anything is really played, rather than only shown
    pub plays: bool,
}

impl Services {
    /// YouTube itself, and what the user keeps on this computer.
    pub fn new() -> Self {
        let store = dirs::data_dir().map(|folder| Store::new(folder.join("Some")));
        if store.is_none() {
            log::error!("there is no folder to keep anything in");
        }
        Self {
            source: Arc::new(Online::new()),
            store: store.unwrap_or_default(),
            plays: true,
        }
    }
}

/// YouTube and YouTube Music.
struct Online {
    youtube: YouTube,
    music: Music,
    language: String,
}

impl Online {
    fn new() -> Self {
        let http = Http::default();
        let (region, language) = (system::region(), system::language());
        Self {
            youtube: YouTube::new(http.clone(), &region),
            music: Music::new(http, &region, &language),
            language,
        }
    }
}

impl Source for Online {
    fn part(&self, query: &Query, after: Option<&str>) -> Result<Part> {
        match (query, after) {
            (Query::Videos(_, kind), Some(next)) => {
                Ok(self.youtube.search_after(next, *kind)?.into())
            }
            (Query::Videos(words, kind), None) => Ok(self.youtube.search(words, *kind)?.into()),
            (Query::Music(_, kind), Some(next)) => Ok(self.music.search_after(next, *kind)?.into()),
            (Query::Music(words, kind), None) => Ok(self.music.search_for(words, *kind)?.into()),
            (Query::AllMusic(words), _) => {
                let found = self.music.search(words)?;
                let shelf = |(kind, items): (_, Vec<music::Item>)| Shelf {
                    title: words::kind(kind).to_owned(),
                    items: items.into_iter().map(Media::from).collect(),
                };
                Ok(Part {
                    items: found.best.into_iter().map(Media::from).collect(),
                    shelves: found.groups.into_iter().map(shelf).collect(),
                    next: None,
                })
            }
        }
    }

    fn suggestions(&self, words: &str) -> Result<Vec<String>> {
        self.youtube.suggestions(words, &self.language)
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

    fn songs(&self, list: &Collection, after: Option<&str>) -> Result<Page<Song>> {
        self.music.songs(list, after)
    }

    fn queue(&self, watch: &Watch, after: Option<&str>) -> Result<Page<Song>> {
        self.music.queue(watch, after)
    }
}

impl<T: Into<Media>> From<Page<T>> for Part {
    fn from(page: Page<T>) -> Self {
        Self {
            items: page.items.into_iter().map(T::into).collect(),
            shelves: Vec::new(),
            next: page.next,
        }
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
