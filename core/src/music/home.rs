//! What YouTube Music shows anyone on its own pages: shelves of songs, albums, and playlists.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{Item, Music, rows};
use crate::json::Json;
use crate::{Error, Result};

/// What the home page can be narrowed to, such as "Focus" or "Party".
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mood {
    pub title: String,
    /// What asks for it, which tells moods apart too
    pub key: String,
}

/// Things under a title that belong together. All are of one kind.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shelf {
    pub title: String,
    pub items: Vec<Item>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Home {
    pub moods: Vec<Mood>,
    pub shelves: Vec<Shelf>,
}

impl Music {
    /// The home page, or what it has for the `mood` with this key. It is whole: without an account
    /// nothing follows its first shelves.
    pub fn home(&self, mood: Option<&str>) -> Result<Home> {
        home(&self.ask(
            "browse",
            json!({"browseId": "FEmusic_home", "params": mood}),
        )?)
    }

    /// What is new and popular. Of the page's shelves, those of songs, albums, and playlists.
    pub fn explore(&self) -> Result<Vec<Shelf>> {
        let answer = self.ask("browse", json!({"browseId": "FEmusic_explore"}))?;
        Ok(shelves(page(&answer)?))
    }
}

/// What a page of shelves consists of.
pub(super) fn page(answer: &Value) -> Result<&Value> {
    let page = answer.at(
        "contents.singleColumnBrowseResultsRenderer.tabs.0.tabRenderer.content.sectionListRenderer",
    );
    if page.is_null() {
        return Err(Error::unreadable("no shelves"));
    }
    Ok(page)
}

fn home(answer: &Value) -> Result<Home> {
    let page = page(answer)?;
    let moods = page.list("header.chipCloudRenderer.chips").iter();
    let moods = moods.map(|chip| chip.at("chipCloudChipRenderer"));
    Ok(Home {
        moods: moods
            .filter_map(|chip| {
                Some(Mood {
                    title: chip.words("text")?,
                    key: chip.string("navigationEndpoint.browseEndpoint.params")?,
                })
            })
            .collect(),
        shelves: shelves(page),
    })
}

fn shelves(page: &Value) -> Vec<Shelf> {
    let shelves = page.list("contents").iter().filter_map(shelf);
    // Music videos are left out, and so is what leads to pages of moods and genres.
    shelves
        .filter(|shelf| matches!(shelf.items[0], Item::Song(_) | Item::Collection(_)))
        .collect()
}

/// A shelf that scrolls sideways, unless there is nothing in it that plays or can be opened.
pub(super) fn shelf(section: &Value) -> Option<Shelf> {
    let shelf = section.at("musicCarouselShelfRenderer");
    let found = shelf.list("contents").iter().filter_map(|entry| {
        let row = entry.at("musicResponsiveListItemRenderer");
        if row.is_null() {
            rows::tile(entry.at("musicTwoRowItemRenderer"))
        } else {
            rows::song(row, false).map(Item::Song)
        }
    });
    let mut items: Vec<Item> = Vec::new();
    let mut known = HashSet::new();
    for item in found {
        // Such as a podcast among music videos.
        let of_a_kind = items
            .first()
            .is_none_or(|first| std::mem::discriminant(first) == std::mem::discriminant(&item));
        if of_a_kind && known.insert(item.id().to_owned()) {
            items.push(item);
        }
    }
    Some(Shelf {
        title: shelf.words("header.musicCarouselShelfBasicHeaderRenderer.title")?,
        items,
    })
    .filter(|shelf| !shelf.items.is_empty())
}

#[cfg(test)]
mod tests {
    use super::super::names;
    use super::super::tests::read;
    use super::*;

    #[test]
    fn home_has_moods_and_shelves() {
        let home = home(&read("music_home")).unwrap();
        assert_eq!(home.moods[0].title, "Energize");
        assert!(!home.moods[0].key.is_empty());
        let titles: Vec<&str> = home
            .shelves
            .iter()
            .map(|shelf| shelf.title.as_str())
            .collect();
        assert_eq!(titles, ["Trending community playlists", "Song mixes"]);

        let Item::Collection(playlist) = &home.shelves[0].items[0] else {
            panic!("a playlist");
        };
        assert_eq!(playlist.title, "karışık");
        assert_eq!(
            playlist.details.as_deref(),
            Some("Külüstür Hafıza • 3.3M views")
        );
        assert!(playlist.id.starts_with("PL"));
        assert!(playlist.cover.is_some());

        let Item::Song(song) = &home.shelves[1].items[0] else {
            panic!("a song");
        };
        assert!(!song.artists.is_empty());
    }

    #[test]
    fn of_what_is_new_only_songs_and_albums_are_kept() {
        let shelves = shelves(page(&read("music_explore")).unwrap());
        let titles: Vec<&str> = shelves.iter().map(|shelf| shelf.title.as_str()).collect();
        assert_eq!(titles, ["New albums & singles", "Trending"]);
        let Item::Collection(single) = &shelves[0].items[0] else {
            panic!("a single");
        };
        assert!(single.is_album());
        assert_eq!(single.details.as_deref(), Some("Single • Nazlı Öksüz"));
        assert_eq!(names(&single.artists), "Nazlı Öksüz");
    }

    #[test]
    #[ignore = "asks YouTube Music"]
    fn youtube_music_still_answers_its_own_pages_this_way() {
        let music = Music::new(crate::Http::default(), "TR").speaking("tr");
        let home = music.home(None).unwrap();
        assert!(home.moods.len() > 5);
        assert!(!home.shelves.is_empty());
        let mood = music.home(Some(&home.moods[0].key)).unwrap();
        assert!(mood.shelves.len() > 2);
        assert_ne!(mood.shelves, home.shelves);
        assert!(!music.explore().unwrap().is_empty());
    }
}
