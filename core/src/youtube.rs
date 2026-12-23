//! YouTube, as it answers anyone who isn't signed in.

mod channel;
mod feed;
mod items;
mod live;
mod mix;
mod playlist;
mod search;
mod storyboard;
mod subtitles;
mod suggest;
mod watch;

use serde::{Deserialize, Serialize};

use crate::innertube::InnerTube;
use crate::{File, Http};

pub use channel::{ChannelPage, Tab};
pub use feed::Newest;
pub use playlist::PlaylistPage;
pub use search::Search;
pub use storyboard::{Frame, Storyboard};
pub use watch::{Chapter, Details, Stream};

/// A video or live stream, as lists show it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Video {
    /// Its ID, as in its address.
    pub id: String,
    pub title: String,
    /// Who uploaded it, or `None` if YouTube doesn't say.
    pub channel: Option<String>,
    pub channel_id: Option<String>,
    /// The channel's picture.
    pub avatar: Option<String>,
    pub thumbnail: Option<String>,
    pub live: bool,
    /// Its length, or `None` for live streams and when YouTube doesn't say.
    pub seconds: Option<u64>,
    /// Views, or for live streams the number of people watching.
    pub views: Option<u64>,
    /// When it was uploaded, in seconds since 1970, as near as YouTube's "2 days ago" tells.
    pub published: Option<i64>,
    /// What YouTube Music says of it in place of the two, such as "1.2M views", in its language.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remark: Option<String>,
    /// Where it is, for one on this computer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<File>,
}

/// A channel, as search lists it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Channel {
    pub id: String,
    pub name: String,
    pub avatar: Option<String>,
    pub subscribers: Option<u64>,
    /// Its description, of which search only has the start.
    pub about: Option<String>,
    /// Whether YouTube marks it as verified.
    pub verified: bool,
}

/// A playlist, which may be a podcast, or a mix YouTube puts together from a video.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Playlist {
    pub id: String,
    pub title: String,
    pub thumbnail: Option<String>,
    /// Whether the picture is a square cover, such as a podcast's, rather than a video's frame.
    pub square: bool,
    /// Who made it, or `None` if YouTube names no one, as for mixes.
    pub channel: Option<String>,
    pub channel_id: Option<String>,
    /// The channel's picture, which only the playlist's own page has.
    pub avatar: Option<String>,
    /// `None` if YouTube doesn't say, as for mixes, which have no end.
    pub videos: Option<u64>,
    /// Whether YouTube made it from a video, rather than someone putting it together.
    pub mix: bool,
}

/// Something YouTube lists among search results or on a channel.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Video(Video),
    Channel(Channel),
    Playlist(Playlist),
}

impl Item {
    /// Tells items apart, since pages can overlap.
    pub fn id(&self) -> &str {
        match self {
            Self::Video(video) => &video.id,
            Self::Channel(channel) => &channel.id,
            Self::Playlist(playlist) => &playlist.id,
        }
    }
}

/// Gets videos, channels, and playlists from YouTube. Copies share their connections.
#[derive(Clone)]
pub struct YouTube(InnerTube);

impl YouTube {
    /// `region` is two letters, such as "TR": what is popular and what may be played differ by it.
    pub fn new(http: Http, region: &str) -> Self {
        Self(InnerTube::new(http, region))
    }

    pub(crate) fn http(&self) -> &Http {
        &self.0.http
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    /// The recorded answer `name`.
    pub fn read(name: &str) -> Value {
        let path = format!("{}/tests/data/{name}.json", env!("CARGO_MANIFEST_DIR"));
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }
}
