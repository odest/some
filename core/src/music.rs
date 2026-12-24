//! YouTube Music, as it answers anyone who isn't signed in.

mod artist;
mod home;
mod queue;
mod rows;
mod search;

use serde::{Deserialize, Serialize};

use crate::innertube::InnerTube;
use crate::youtube::{Playlist, Video};
use crate::{File, Http};

pub use artist::{ArtistPage, Biography, TopSongs};
pub use home::{Home, Mood, Shelf};
pub use queue::Watch;
pub use search::{Found, Match, Search, by_kind};

/// An artist or an album by its name, with the page it leads to if it has one.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Link {
    pub id: Option<String>,
    pub name: String,
}

/// A song on YouTube Music or on this computer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Song {
    /// The ID of its video, or what tells a file apart.
    pub id: String,
    pub title: String,
    pub artists: Vec<Link>,
    /// The name of its album, where YouTube Music says it.
    pub album: Option<String>,
    pub cover: Option<String>,
    pub seconds: Option<u64>,
    /// Where it is, for one on this computer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<File>,
}

/// An album or a playlist of songs.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Collection {
    /// The ID of the playlist its songs are in, which an album has too.
    pub id: String,
    pub title: String,
    /// What YouTube Music says about it, such as "Album • Daft Punk"
    pub details: Option<String>,
    pub cover: Option<String>,
    pub artists: Vec<Link>,
}

impl Collection {
    /// Whether it is an album, a single, or an EP rather than a playlist.
    pub fn is_album(&self) -> bool {
        self.id.starts_with("OLAK5uy_")
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Artist {
    pub id: String,
    pub name: String,
    /// Such as "2.4M monthly audience"
    pub details: Option<String>,
    pub picture: Option<String>,
}

/// A music video or an episode of a podcast.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub video: Video,
    /// What YouTube Music says about it, such as "Daft Punk • 1.2M views • 3:45"
    pub details: Option<String>,
    /// Those of its artists that have a page
    pub artists: Vec<Link>,
}

/// Something YouTube Music lists.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Item {
    Song(Song),
    Video(Clip),
    /// An album or a playlist of songs
    Collection(Collection),
    Artist(Artist),
    /// A podcast, which is a playlist of its episodes on YouTube
    Podcast(Playlist),
}

impl Item {
    /// Tells items of a kind apart, since pages can overlap.
    pub fn id(&self) -> &str {
        match self {
            Self::Song(song) => &song.id,
            Self::Video(clip) => &clip.video.id,
            Self::Collection(collection) => &collection.id,
            Self::Artist(artist) => &artist.id,
            Self::Podcast(podcast) => &podcast.id,
        }
    }
}

/// Gets songs, albums, and artists from YouTube Music. Copies share their connections.
#[derive(Clone)]
pub struct Music {
    tube: InnerTube,
    /// What it names its shelves and counts in, such as "tr"
    language: String,
}

impl Music {
    /// `region` is two letters, such as "TR": what is popular and what may be played differ by it.
    pub fn new(http: Http, region: &str) -> Self {
        Self {
            tube: InnerTube::new(http, region),
            language: "en".to_owned(),
        }
    }

    /// The same in `language`, such as "tr".
    pub fn speaking(&self, language: &str) -> Self {
        Self {
            tube: self.tube.clone(),
            language: language.to_owned(),
        }
    }
}

/// The names of `links`, as one line.
pub fn names(links: &[Link]) -> String {
    let names: Vec<&str> = links.iter().map(|link| link.name.as_str()).collect();
    names.join(", ")
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    /// A recorded answer, cut down to what the tests read.
    pub(super) fn read(name: &str) -> Value {
        let path = format!("{}/tests/data/{name}.json", env!("CARGO_MANIFEST_DIR"));
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }
}
