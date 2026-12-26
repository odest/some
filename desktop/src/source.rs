//! Where what the app shows comes from.

use std::{
    fs::File,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError, atomic::AtomicBool},
    thread,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use some_core::{
    Error, Http, Page, Result, Saving, Store,
    hls::Subtitles,
    library::Library,
    music::{self, ArtistPage, Collection, Mood, Music, Song, Watch},
    nearby::{Kind, Me, Nearby},
    recognition::{Listening, Recognized, Shazam},
    releases::{self, Release},
    sponsorblock::{Skip, SponsorBlock},
    sync::DeviceSync,
    youtube::{self, ChannelPage, Details, Newest, Playlist, Search, Stream, Tab, YouTube},
};

use crate::{
    language,
    library::Keeper,
    media::{Items, Media},
    microphone, shell, system, updates, words,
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

impl Query {
    /// What the log calls it, which doesn't say what the user searched for.
    pub fn name(&self) -> String {
        match self {
            Self::Videos(..) | Self::Music(..) | Self::AllMusic(_) => "a search".into(),
            Self::Songs(list) => format!("the songs of {}", list.id),
            _ => format!("{self:?}"),
        }
    }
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

    /// The start of a list as it was last time, if that is kept, and whether it is too old to be all
    /// there is to show.
    fn kept(&self, query: &Query) -> Option<(Part, bool)>;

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

    /// The song in what is being heard, if it is known, as [`Shazam::recognize`] finds it.
    fn recognize(&self, listening: &Listening) -> Result<Option<Recognized>>;

    /// The file at `url`.
    fn file(&self, url: &str) -> Result<Vec<u8>>;

    /// What the channel `id` uploaded last.
    fn newest(&self, id: &str) -> Result<Newest>;

    /// The address of the picture of the channel `id`, if it has one.
    fn picture(&self, id: &str) -> Result<Option<String>>;

    /// The newest version of the app, if this one is older.
    fn update(&self) -> Result<Option<Release>>;
}

/// What the app works with outside itself.
#[derive(Clone)]
pub struct Services {
    pub source: Arc<dyn Source>,
    pub store: Store,
    pub library: Keeper,
    /// What can be asked for again, and is only kept to have it sooner
    pub cache: Store,
    /// Whether anything is really played, rather than only shown
    pub plays: bool,
    /// Says where on this computer the user has music and videos, if it is looked for them
    pub folders: Option<fn() -> Vec<PathBuf>>,
    /// Says where songs and videos are saved to, if they are really saved
    pub saved: Option<fn(Saving) -> Option<PathBuf>>,
    /// This computer among the devices nearby, if it can be
    pub nearby: Option<Arc<Nearby>>,
    /// Keeps the library the same on the user's other devices, if this one can be among them
    pub sync: Option<Arc<DeviceSync>>,
    /// Lets something hear the room until it has heard enough
    pub microphone: fn(&Listening) -> std::result::Result<(), microphone::Failure>,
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
        let me = Me {
            name: system::computer_name(),
            model: "Windows".into(),
            kind: Kind::Computer,
        };
        // The other folder follows the user to other computers, which would all be the same device.
        let nearby = dirs::data_local_dir().map(|folder| Nearby::new(folder.join("Some"), me));
        let nearby = nearby.and_then(|nearby| {
            let failed = |error: &_| log::error!("no devices nearby: {error}");
            nearby.inspect_err(failed).ok()
        });
        let library = dirs::data_dir().map_or_else(Library::passing, |folder| {
            Library::open(&folder.join("Some").join("library.db"))
        });
        let nearby = nearby.map(Arc::new);
        let sync = nearby.clone();
        let sync = sync.map(|nearby| DeviceSync::new(library.clone(), nearby));
        Self {
            nearby,
            sync: sync.map(Arc::new),
            ..Self::keeping(store(dirs::data_dir()), store(dirs::cache_dir()), library)
        }
    }

    /// YouTube itself, and what is kept in `store`, `cache`, and `library`.
    pub fn keeping(store: Store, cache: Store, library: Library) -> Self {
        Self {
            library: Keeper::new(library),
            source: Arc::new(Online::new(cache.clone())),
            store,
            cache,
            plays: true,
            folders: Some(shell::media_folders),
            saved: Some(shell::save_folder),
            nearby: None,
            sync: None,
            microphone: microphone::record,
        }
    }
}

/// The home page of YouTube Music as it was last time.
#[derive(Default, Serialize, Deserialize)]
struct KeptHome {
    /// When it was asked for, in seconds
    at: i64,
    /// The language its titles are in
    language: String,
    home: music::Home,
}

const MUSIC_HOME: &str = "music-home";
/// How long the home page of YouTube Music isn't asked for again, in seconds. It changes through the
/// day.
const HOME_LASTS: i64 = 60 * 60;

impl KeptHome {
    /// Whether it is from less than an hour before `now`.
    fn is_fresh(&self, now: i64) -> bool {
        (0..HOME_LASTS).contains(&(now - self.at))
    }
}

/// How long the channels' feeds aren't asked for after YouTube refused one. It goes on refusing, which
/// takes longer than what stands in for them.
const FEEDS_REST: Duration = Duration::from_secs(15 * 60);

/// Whether YouTube gives out the feeds of its channels. It refuses nearly all of them to who asks for
/// hundreds, as someone with that many subscriptions does.
#[derive(Default)]
struct Feeds {
    refused: Mutex<Option<Instant>>,
}

impl Feeds {
    /// What a channel uploaded last from its `feed`, or else from the `list` of its uploads.
    fn newest(
        &self,
        feed: impl FnOnce() -> Result<Newest>,
        list: impl FnOnce() -> Result<Newest>,
    ) -> Result<Newest> {
        let refused = || self.refused.lock().unwrap_or_else(PoisonError::into_inner);
        let rests = refused().is_some_and(|at| at.elapsed() < FEEDS_REST);
        if !rests {
            match feed() {
                // It has none of a channel that is gone, but at times of others neither.
                Err(Error::Status(status)) => {
                    if status != 404 {
                        *refused() = Some(Instant::now());
                    }
                }
                answer => return answer,
            }
        }
        list()
    }
}

/// YouTube and YouTube Music.
struct Online {
    youtube: YouTube,
    music: Music,
    sponsorblock: SponsorBlock,
    shazam: Shazam,
    http: Http,
    cache: Store,
    feeds: Feeds,
}

impl Online {
    fn new(cache: Store) -> Self {
        let http = Http::default();
        let region = system::region();
        Self {
            youtube: YouTube::new(http.clone(), &region),
            music: Music::new(http.clone(), &region),
            sponsorblock: SponsorBlock::new(http.clone()),
            shazam: Shazam::new(http.clone()),
            http,
            cache,
            feeds: Feeds::default(),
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
        let (music, language) = (self.music(), language::code().to_owned());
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
        let at = words::now();
        let kept = KeptHome { at, language, home };
        if !kept.home.shelves.is_empty() {
            self.cache.write(MUSIC_HOME, &kept);
        }
        Ok(kept.home.into())
    }
}

impl Source for Online {
    fn kept(&self, query: &Query) -> Option<(Part, bool)> {
        if *query != Query::MusicHome(None) {
            return None;
        }
        let kept: KeptHome = self.cache.read(MUSIC_HOME);
        let is_old = !kept.is_fresh(words::now());
        let fits = !kept.home.shelves.is_empty() && kept.language == language::code();
        fits.then(|| (kept.home.into(), is_old))
    }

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
                let best = found.best.into_iter().map(|best| best.item);
                let brought = found.brought.into_iter().map(|brought| brought.item);
                let groups = music::by_kind(brought.chain(found.rest));
                let shelf = |(kind, items): (_, Vec<music::Item>)| Shelf {
                    title: words::kind(kind).to_owned(),
                    items: items.into_iter().map(Media::from).collect(),
                };
                Ok(Part {
                    items: best.map(Media::from).collect(),
                    shelves: groups.into_iter().map(shelf).collect(),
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

    fn recognize(&self, listening: &Listening) -> Result<Option<Recognized>> {
        self.shazam.recognize(listening)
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
        let file = File::create(path)?;
        self.youtube
            .save(stream, saving, file, None, stop, progress)
    }

    fn file(&self, url: &str) -> Result<Vec<u8>> {
        self.http.bytes(url, &[])
    }

    fn newest(&self, id: &str) -> Result<Newest> {
        self.feeds
            .newest(|| self.youtube.newest(id), || self.youtube.uploads(id))
    }

    fn picture(&self, id: &str) -> Result<Option<String>> {
        Ok(self.youtube.channel(id, None)?.channel.avatar)
    }

    fn update(&self) -> Result<Option<Release>> {
        releases::newer(&self.http, releases::App::Desktop, updates::VERSION)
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

impl From<music::Home> for Part {
    fn from(home: music::Home) -> Self {
        Self::from(home.shelves).about(About::Moods(home.moods))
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
            music::Item::Video(clip) => Self::Video(clip.video),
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

    #[test]
    fn refused_feeds_rest_while_the_lists_stand_in() {
        let (asked, feeds) = (std::cell::Cell::new(0), Feeds::default());
        let newest = |answer: Result<Newest>| {
            let feed = || {
                asked.update(|count| count + 1);
                answer
            };
            let video = sample::a_video(1);
            let list = || {
                Ok(Newest {
                    videos: vec![video],
                    ..Newest::default()
                })
            };
            Some(feeds.newest(feed, list).ok()?.videos.len())
        };
        assert_eq!(newest(Ok(Newest::default())), Some(0), "the feed is enough");
        let offline = Error::Network("no connection".into());
        assert_eq!(newest(Err(offline)), None, "the list wouldn't come either");
        assert_eq!(newest(Err(Error::Status(404))), Some(1));
        assert_eq!(newest(Err(Error::Status(503))), Some(1));
        assert_eq!(asked.get(), 4);
        assert_eq!(newest(Ok(Newest::default())), Some(1));
        assert_eq!(asked.get(), 4, "no feed is asked for anymore");
    }

    #[test]
    fn the_home_page_of_music_is_there_from_last_time() {
        let folder = std::env::temp_dir().join(format!("some-home-{}", std::process::id()));
        let cache = Store::new(folder.clone());
        let online = Online::new(cache.clone());
        let home = Query::MusicHome(None);
        assert!(online.kept(&home).is_none());
        let keep = |ago: i64, language: &str| {
            let shelf = music::Shelf {
                title: "Example".into(),
                items: vec![music::Item::Song(sample::a_song(1))],
            };
            let kept = KeptHome {
                at: words::now() - ago,
                language: language.into(),
                home: music::Home {
                    moods: Vec::new(),
                    shelves: vec![shelf],
                },
            };
            cache.write(MUSIC_HOME, &kept);
            cache.flush();
            let (part, is_old) = online.kept(&home)?;
            assert_eq!(part.shelves[0].items, [Media::Song(sample::a_song(1))]);
            Some(is_old)
        };
        assert_eq!(keep(60, "en"), Some(false));
        assert_eq!(keep(2 * HOME_LASTS, "en"), Some(true));
        // The clock was put back since then.
        assert_eq!(keep(-60, "en"), Some(true));
        assert_eq!(keep(60, "tr"), None);
        assert!(
            online
                .kept(&Query::MusicHome(Some("a mood".into())))
                .is_none()
        );
        _ = std::fs::remove_dir_all(folder);
    }
}
