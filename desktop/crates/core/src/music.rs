//! YouTube Music, as it answers anyone who isn't signed in.

use serde::{Deserialize, Serialize};

use crate::File;

/// An artist or an album by its name, with the page it leads to if it has one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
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
    pub album: Option<Link>,
    pub cover: Option<String>,
    pub seconds: Option<u64>,
    /// Where it is, for one on this computer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<File>,
}

/// An album, a playlist of songs, or a podcast.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Collection {
    pub id: String,
    pub title: String,
    /// What YouTube Music says about it, such as "Album • Daft Punk"
    pub details: Option<String>,
    pub cover: Option<String>,
    pub artists: Vec<Link>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Artist {
    pub id: String,
    pub name: String,
    /// Such as "2.4M monthly audience"
    pub details: Option<String>,
    pub picture: Option<String>,
}

/// The names of `links`, as one line.
pub fn names(links: &[Link]) -> String {
    let names: Vec<&str> = links.iter().map(|link| link.name.as_str()).collect();
    names.join(", ")
}
