use std::collections::HashSet;

use serde_json::{Value, json};

use super::home::{page, shelf};
use super::{Artist, Item, Link, Music, Shelf, Song, Watch, rows};
use crate::json::Json;
use crate::{Error, Result};

/// The page of an artist. What it has none of is left out.
#[derive(Clone, Debug, PartialEq)]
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
#[derive(Clone, Debug, PartialEq)]
pub struct TopSongs {
    pub title: String,
    pub songs: Vec<Song>,
    /// The playlist with the rest of them
    pub list: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Biography {
    pub title: String,
    pub text: String,
    /// Such as "6,128,496,727 views"
    pub views: Option<String>,
}

impl Music {
    /// The page of the artist `id`.
    pub fn artist(&self, id: &str) -> Result<ArtistPage> {
        artist(&self.ask("browse", json!({"browseId": id}))?, id)
    }
}

fn artist(answer: &Value, id: &str) -> Result<ArtistPage> {
    // The second belongs to those who aren't known as artists, and to some who are.
    let header = ["musicImmersiveHeaderRenderer", "musicVisualHeaderRenderer"]
        .map(|header| answer.at("header").at(header))
        .into_iter()
        .find(|header| !header.is_null())
        .ok_or_else(|| Error::unreadable("no artist"))?;
    let name = header.words("title");
    let name = name.ok_or_else(|| Error::unreadable("an artist without a name"))?;
    let picture = ["thumbnail", "foregroundThumbnail"]
        .iter()
        .find_map(|picture| rows::picture(header.at(picture)));
    let sections = page(answer)?.list("contents");
    let by = Link {
        id: Some(id.to_owned()),
        name: name.clone(),
    };
    Ok(ArtistPage {
        artist: Artist {
            id: id.to_owned(),
            name,
            details: header.words("monthlyListenerCount"),
            picture,
        },
        shuffle: watch(header.at("playButton.buttonRenderer")),
        mix: watch(header.at("startRadioButton.buttonRenderer")),
        songs: sections
            .iter()
            .find_map(|section| top_songs(section.at("musicShelfRenderer"))),
        shelves: sections
            .iter()
            .filter_map(|section| Some(by_artist(shelf(section)?, &by)))
            .collect(),
        about: sections
            .iter()
            .find_map(|section| biography(section.at("musicDescriptionShelfRenderer"))),
    })
}

/// What a button starts, unless it is turned off.
fn watch(button: &Value) -> Option<Watch> {
    if button.at("isDisabled").as_bool() == Some(true) {
        return None;
    }
    let endpoint = ["watchEndpoint", "watchPlaylistEndpoint"]
        .map(|endpoint| button.at("navigationEndpoint").at(endpoint))
        .into_iter()
        .find(|endpoint| !endpoint.is_null())?;
    Some(Watch {
        song: endpoint.string("videoId"),
        playlist: Some(endpoint.string("playlistId")?),
        // Written as in an address, where the only thing to escape in it is its padding.
        params: endpoint
            .string("params")
            .map(|params| params.replace("%3D", "=")),
    })
}

/// Albums on the page of `artist` don't name whose they are.
fn by_artist(mut shelf: Shelf, artist: &Link) -> Shelf {
    for item in &mut shelf.items {
        if let Item::Collection(album) = item
            && album.is_album()
            && album.artists.is_empty()
        {
            album.artists.push(artist.clone());
        }
    }
    shelf
}

fn top_songs(shelf: &Value) -> Option<TopSongs> {
    let mut known = HashSet::new();
    let songs: Vec<Song> = shelf
        .list("contents")
        .iter()
        .filter_map(|entry| rows::song(entry.at("musicResponsiveListItemRenderer"), false))
        .filter(|song| known.insert(song.id.clone()))
        .collect();
    let list = shelf
        .string("bottomEndpoint.browseEndpoint.browseId")
        .or_else(|| shelf.string("title.runs.0.navigationEndpoint.browseEndpoint.browseId"));
    Some(TopSongs {
        title: shelf.words("title")?,
        songs,
        list: list.map(|list| list.trim_start_matches("VL").to_owned()),
    })
    .filter(|top| !top.songs.is_empty())
}

fn biography(shelf: &Value) -> Option<Biography> {
    Some(Biography {
        title: shelf.words("header")?,
        text: shelf.words("description")?,
        views: shelf.words("subheader"),
    })
}

#[cfg(test)]
mod tests {
    use super::super::tests::read as answer;
    use super::*;

    const DAFT_PUNK: &str = "UCRr1xG_2WIDs18a6cIiCxeA";

    #[test]
    fn an_artists_page_has_songs_and_shelves() {
        let page = artist(&answer("music_artist"), DAFT_PUNK).unwrap();
        assert_eq!(page.artist.name, "Daft Punk");
        assert_eq!(
            page.artist.details.as_deref(),
            Some("75.7M monthly audience")
        );
        assert!(page.artist.picture.is_some());
        let shuffle = page.shuffle.unwrap();
        assert_eq!(shuffle.song.as_deref(), Some("qe8Q7mjxjig"));
        assert_eq!(shuffle.params.as_deref(), Some("wAEB8gECGAE="));
        let mix = page.mix.unwrap();
        assert_eq!(mix.song, None);
        assert_eq!(mix.playlist.as_deref(), Some("RDEMni3jl65KF37F9JYsJM8DGg"));

        let top = page.songs.unwrap();
        assert_eq!(top.title, "Top songs");
        assert_eq!(
            top.list.as_deref(),
            Some("OLAK5uy_lNVBcjNtiCwq-n95uoxJ-Gd4vsfMkyZNs")
        );
        assert!(top.songs[0].album.is_some());
        assert_eq!(top.songs[0].artists[0].name, "Daft Punk");

        let titles: Vec<&str> = page
            .shelves
            .iter()
            .map(|shelf| shelf.title.as_str())
            .collect();
        assert_eq!(
            titles,
            [
                "Albums",
                "Singles & EPs",
                "Videos",
                "Live performances",
                "Featured on",
                "Playlists by Daft Punk",
                "Fans might also like"
            ]
        );
        let first = |shelf: usize| &page.shelves[shelf].items[0];
        let Item::Collection(album) = first(0) else {
            panic!("an album");
        };
        assert_eq!(album.artists[0].id.as_deref(), Some(DAFT_PUNK));
        let Item::Video(clip) = first(2) else {
            panic!("a video");
        };
        assert_eq!(clip.video.channel.as_deref(), Some("Daft Punk"));
        assert!(clip.video.remark.as_deref().unwrap().ends_with("views"));
        assert_eq!(clip.artists[0].id.as_deref(), Some(DAFT_PUNK));
        let Item::Collection(playlist) = first(4) else {
            panic!("a playlist");
        };
        assert!(playlist.artists.is_empty());
        let Item::Artist(other) = first(6) else {
            panic!("an artist");
        };
        assert!(other.details.is_some());

        let about = page.about.unwrap();
        assert!(about.text.starts_with("Daft Punk"));
        assert!(about.views.unwrap().ends_with("views"));
    }

    #[test]
    #[ignore = "asks YouTube Music"]
    fn youtube_music_still_answers_artists_this_way() {
        let music = Music::new(crate::Http::default(), "TR").speaking("tr");
        let page = music.artist(DAFT_PUNK).unwrap();
        assert_eq!(page.artist.name, "Daft Punk");
        assert!(page.songs.is_some() && page.about.is_some());
        assert!(page.shelves.len() > 3);
        for watch in [page.shuffle.unwrap(), page.mix.unwrap()] {
            assert!(music.queue(&watch, None).unwrap().items.len() > 10);
        }
        assert!(music.artist("UCaaaaaaaaaaaaaaaaaaaaaa").is_err());
    }
}
