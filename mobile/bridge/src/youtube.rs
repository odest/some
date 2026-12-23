use some_core::Page;
use some_core::youtube;

use crate::{Core, Result};

/// A video or live stream, as lists show it.
#[derive(uniffi::Record)]
pub struct Video {
    pub id: String,
    pub title: String,
    pub channel: Option<String>,
    pub channel_id: Option<String>,
    pub avatar: Option<String>,
    pub thumbnail: Option<String>,
    pub live: bool,
    pub seconds: Option<i64>,
    /// Views, or for live streams the number of people watching.
    pub views: Option<i64>,
    /// When it was uploaded, in seconds since 1970.
    pub published: Option<i64>,
}

impl From<youtube::Video> for Video {
    fn from(video: youtube::Video) -> Self {
        Self {
            id: video.id,
            title: video.title,
            channel: video.channel,
            channel_id: video.channel_id,
            avatar: video.avatar,
            thumbnail: video.thumbnail,
            live: video.live,
            seconds: video.seconds.map(|seconds| seconds as i64),
            views: video.views.map(|views| views as i64),
            published: video.published,
        }
    }
}

#[derive(uniffi::Record)]
pub struct Channel {
    pub id: String,
    pub name: String,
    pub avatar: Option<String>,
    pub subscribers: Option<i64>,
    pub about: Option<String>,
    pub verified: bool,
}

impl From<youtube::Channel> for Channel {
    fn from(channel: youtube::Channel) -> Self {
        Self {
            id: channel.id,
            name: channel.name,
            avatar: channel.avatar,
            subscribers: channel.subscribers.map(|count| count as i64),
            about: channel.about,
            verified: channel.verified,
        }
    }
}

/// A playlist, which may be a podcast, or a mix YouTube puts together from a video.
#[derive(uniffi::Record)]
pub struct Playlist {
    pub id: String,
    pub title: String,
    pub thumbnail: Option<String>,
    /// Whether the picture is a square cover rather than a video's frame.
    pub square: bool,
    pub channel: Option<String>,
    pub channel_id: Option<String>,
    pub avatar: Option<String>,
    pub videos: Option<i64>,
    pub mix: bool,
}

impl From<youtube::Playlist> for Playlist {
    fn from(playlist: youtube::Playlist) -> Self {
        Self {
            id: playlist.id,
            title: playlist.title,
            thumbnail: playlist.thumbnail,
            square: playlist.square,
            channel: playlist.channel,
            channel_id: playlist.channel_id,
            avatar: playlist.avatar,
            videos: playlist.videos.map(|count| count as i64),
            mix: playlist.mix,
        }
    }
}

#[derive(uniffi::Enum)]
pub enum Item {
    Video { video: Video },
    Channel { channel: Channel },
    Playlist { playlist: Playlist },
}

impl From<youtube::Item> for Item {
    fn from(item: youtube::Item) -> Self {
        match item {
            youtube::Item::Video(video) => Self::Video {
                video: video.into(),
            },
            youtube::Item::Channel(channel) => Self::Channel {
                channel: channel.into(),
            },
            youtube::Item::Playlist(playlist) => Self::Playlist {
                playlist: playlist.into(),
            },
        }
    }
}

/// Part of a list, and what to ask for the next part with.
#[derive(uniffi::Record)]
pub struct Items {
    pub items: Vec<Item>,
    pub next: Option<String>,
}

impl<T> From<Page<T>> for Items
where
    Item: From<T>,
{
    fn from(page: Page<T>) -> Self {
        Self {
            items: page.items.into_iter().map(Item::from).collect(),
            next: page.next,
        }
    }
}

/// What a search is narrowed to.
#[derive(Clone, Copy, uniffi::Enum)]
pub enum Search {
    All,
    Videos,
    Channels,
    Playlists,
}

impl From<Search> for youtube::Search {
    fn from(kind: Search) -> Self {
        match kind {
            Search::All => Self::All,
            Search::Videos => Self::Videos,
            Search::Channels => Self::Channels,
            Search::Playlists => Self::Playlists,
        }
    }
}

/// A video or live stream, ready to play.
#[derive(uniffi::Record)]
pub struct Stream {
    pub id: String,
    pub title: String,
    pub channel: Option<String>,
    pub live: bool,
    pub storyboard: Option<Storyboard>,
    /// The address of its HLS list, which is fetched as [`stream_agent`]
    pub list: String,
}

/// Small frames of a video, in a grid on a few pictures.
#[derive(uniffi::Record)]
pub struct Storyboard {
    pub pages: Vec<String>,
    pub width: i32,
    pub height: i32,
    /// How many frames there are on all pages
    pub count: i32,
    /// How much of the video each frame stands for, in milliseconds
    pub interval: i32,
    pub columns: i32,
    pub rows: i32,
}

impl From<youtube::Stream> for Stream {
    fn from(stream: youtube::Stream) -> Self {
        let storyboard = stream.storyboard.map(|board| Storyboard {
            pages: board.pages,
            width: board.width as i32,
            height: board.height as i32,
            count: board.count as i32,
            interval: board.interval as i32,
            columns: board.columns as i32,
            rows: board.rows as i32,
        });
        Self {
            id: stream.id,
            title: stream.title,
            channel: stream.channel,
            live: stream.live,
            storyboard,
            list: stream.list,
        }
    }
}

/// A part of a video its uploader named.
#[derive(uniffi::Record)]
pub struct Chapter {
    pub title: String,
    /// Where it starts, in seconds
    pub start: i64,
    pub thumbnail: Option<String>,
}

/// What to send as `User-Agent` when fetching anything a stream's list names.
#[uniffi::export]
pub fn stream_agent() -> String {
    youtube::YouTube::STREAM_AGENT.to_owned()
}

#[uniffi::export]
impl Core {
    /// The video or live stream `id`.
    pub fn stream(&self, id: &str) -> Result<Stream> {
        Ok(self.youtube.stream_without_tracks(id)?.into())
    }

    /// The address of the HLS list of the sound of the song or video `id`.
    pub fn sound(&self, id: &str) -> Result<String> {
        let stream = self.youtube.stream(id)?;
        // What has no sound of its own has it in its picture.
        Ok(stream
            .tracks
            .sound_url(None)
            .unwrap_or(&stream.list)
            .to_owned())
    }

    /// The chapters of the video `id`, in order.
    pub fn chapters(&self, id: &str) -> Result<Vec<Chapter>> {
        let chapters = self.youtube.details(id)?.chapters.into_iter();
        let chapter = |chapter: youtube::Chapter| Chapter {
            title: chapter.title,
            start: chapter.start as i64,
            thumbnail: chapter.thumbnail,
        };
        Ok(chapters.map(chapter).collect())
    }

    /// What YouTube finds for `words`, or what follows `after` among it.
    pub fn search(&self, words: &str, kind: Search, after: Option<String>) -> Result<Items> {
        let page = match after {
            Some(after) => self.youtube.search_after(&after, kind.into())?,
            None => self.youtube.search(words, kind.into())?,
        };
        Ok(page.into())
    }
}
