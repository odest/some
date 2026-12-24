use std::collections::HashSet;

use serde_json::{Value, json};

use super::rows::{self, Byline};
use super::{Item, Link, Music};
use crate::innertube::Client;
use crate::json::Json;
use crate::{Error, Page, Result};

/// The kinds of things a search can be narrowed to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Search {
    Songs,
    Videos,
    Albums,
    Playlists,
    Artists,
    Podcasts,
}

impl Search {
    /// The filter as YouTube Music's own buttons send it. They differ in the kind they name.
    fn filter(self) -> &'static str {
        match self {
            Self::Songs => "EgWKAQIIAWoMEA4QChADEAQQCRAF",
            Self::Videos => "EgWKAQIQAWoMEA4QChADEAQQCRAF",
            Self::Albums => "EgWKAQIYAWoMEA4QChADEAQQCRAF",
            Self::Playlists => "EgWKAQIoAWoMEA4QChADEAQQCRAF",
            Self::Artists => "EgWKAQIgAWoMEA4QChADEAQQCRAF",
            Self::Podcasts => "EgWKAQJQAWoMEA4QChADEAQQCRAF",
        }
    }

    fn of(item: &Item) -> Self {
        match item {
            Item::Song(_) => Self::Songs,
            Item::Video(_) => Self::Videos,
            Item::Collection(collection) if collection.is_album() => Self::Albums,
            Item::Collection(_) => Self::Playlists,
            Item::Artist(_) => Self::Artists,
            Item::Podcast(_) => Self::Podcasts,
        }
    }
}

/// What a search for every kind finds. YouTube Music sends it whole, as one list of mixed kinds
/// under the best match. Nothing is in it twice.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// What is most likely meant
    pub best: Option<Match>,
    /// What comes with it, such as an artist's songs
    pub brought: Vec<Match>,
    pub rest: Vec<Item>,
}

/// The best match of a search or what comes with it, which are of any kind.
#[derive(Clone, Debug, PartialEq)]
pub struct Match {
    pub item: Item,
    /// What it is, as YouTube Music says it, such as "Artist" or "Episode"
    pub kind: Option<String>,
}

/// `items` by kind, in the order the first of each came.
pub fn by_kind(items: impl IntoIterator<Item = Item>) -> Vec<(Search, Vec<Item>)> {
    let mut groups: Vec<(Search, Vec<Item>)> = Vec::new();
    for item in items {
        let kind = Search::of(&item);
        match groups.iter_mut().find(|group| group.0 == kind) {
            Some((_, items)) => items.push(item),
            None => groups.push((kind, vec![item])),
        }
    }
    groups
}

impl Music {
    /// What YouTube Music finds for `words`, of every kind.
    pub fn search(&self, words: &str) -> Result<Found> {
        everything(&self.ask("search", json!({"query": words}))?)
    }

    /// The start of what YouTube Music finds for `words` of one kind.
    pub fn search_for(&self, words: &str, kind: Search) -> Result<Page<Item>> {
        let answer = self.ask("search", json!({"query": words, "params": kind.filter()}))?;
        first(&answer, kind)
    }

    /// The results of `kind` that follow a [`Page`] of them.
    pub fn search_after(&self, next: &str, kind: Search) -> Result<Page<Item>> {
        let answer = self.ask("search", json!({"continuation": next}))?;
        let shelf = answer.at("continuationContents.musicShelfContinuation");
        if shelf.is_null() {
            return Err(Error::unreadable("no more search results"));
        }
        Ok(page(shelf, kind))
    }

    pub(super) fn ask(&self, endpoint: &str, fields: Value) -> Result<Value> {
        self.tube
            .ask(Client::Music, &self.language, endpoint, fields)
    }
}

const ROW: &str = "musicResponsiveListItemRenderer";

fn sections(answer: &Value) -> Result<impl Iterator<Item = &Value>> {
    let tabs = answer
        .at("contents.tabbedSearchResultsRenderer.tabs")
        .as_array()
        .ok_or_else(|| Error::unreadable("no search results"))?;
    Ok(tabs
        .iter()
        .flat_map(|tab| tab.list("tabRenderer.content.sectionListRenderer.contents")))
}

fn first(answer: &Value, kind: Search) -> Result<Page<Item>> {
    let shelf = sections(answer)?
        .map(|section| section.at("musicShelfRenderer"))
        .find(|shelf| !shelf.is_null());
    // Without a shelf nothing was found.
    Ok(shelf.map(|shelf| page(shelf, kind)).unwrap_or_default())
}

/// A shelf of results of one `kind`, or its continuation.
fn page(shelf: &Value, kind: Search) -> Page<Item> {
    let rows = shelf.list("contents");
    let next = shelf
        .string("continuations.0.nextContinuationData.continuation")
        .or_else(|| {
            rows.iter().find_map(|row| {
                row.string(
                    "continuationItemRenderer.continuationEndpoint.continuationCommand.token",
                )
            })
        });
    let items = rows
        .iter()
        .filter_map(|row| rows::found(row.at(ROW), false))
        .filter(|item| Search::of(item) == kind)
        .collect();
    Page { items, next }
}

fn everything(answer: &Value) -> Result<Found> {
    let mut best = None;
    let mut brought = Vec::new();
    let mut rest = Vec::new();
    for section in sections(answer)? {
        let card = section.at("musicCardShelfRenderer");
        if !card.is_null() {
            best = rows::card(card).map(|item| Match {
                item,
                kind: Byline::read(card.list("subtitle.runs")).kind(),
            });
            // What the card brings along leaves out what it says itself.
            for row in card.list("contents").iter().map(|row| row.at(ROW)) {
                let line =
                    row.list("flexColumns.1.musicResponsiveListItemFlexColumnRenderer.text.runs");
                let says_kind = !line
                    .first()
                    .is_some_and(|run| run.has("navigationEndpoint"));
                brought.extend(rows::found(row, says_kind).map(|item| Match {
                    item: by_artist(item, &best),
                    kind: Byline::read(line).kind().filter(|_| says_kind),
                }));
            }
            continue;
        }
        for shelf in ["itemSectionRenderer", "musicShelfRenderer"] {
            let rows = section.at(shelf).list("contents").iter();
            rest.extend(rows.filter_map(|row| rows::found(row.at(ROW), true)));
        }
    }

    // The best match comes up again among the rows.
    let key = |item: &Item| (Search::of(item), item.id().to_owned());
    let mut seen: HashSet<_> = best.iter().map(|best| key(&best.item)).collect();
    brought.retain(|brought| seen.insert(key(&brought.item)));
    rest.retain(|item| seen.insert(key(item)));
    Ok(Found {
        best,
        brought,
        rest,
    })
}

/// `item` with the artist whose card brought it, if it names no one itself.
fn by_artist(mut item: Item, card: &Option<Match>) -> Item {
    if let Item::Song(song) = &mut item
        && let Some(Item::Artist(artist)) = card.as_ref().map(|card| &card.item)
        && song.artists.is_empty()
    {
        song.artists.push(Link {
            id: Some(artist.id.clone()),
            name: artist.name.clone(),
        });
    }
    item
}

#[cfg(test)]
mod tests {
    use super::super::tests::read;
    use super::*;

    fn titles(items: &[Item]) -> Vec<&str> {
        items
            .iter()
            .map(|item| match item {
                Item::Song(song) => song.title.as_str(),
                Item::Video(clip) => &clip.video.title,
                Item::Collection(collection) => &collection.title,
                Item::Artist(artist) => &artist.name,
                Item::Podcast(podcast) => &podcast.title,
            })
            .collect()
    }

    #[test]
    fn everything_found_is_put_together_by_kind() {
        let found = everything(&read("music_search")).unwrap();
        let Some(Match { item, kind }) = &found.best else {
            panic!("no best match");
        };
        assert_eq!(kind.as_deref(), Some("Artist"));
        let Item::Artist(best) = item else {
            panic!("{item:?}");
        };
        assert_eq!(best.name, "Daft Punk");
        assert_eq!(best.id, "UCRr1xG_2WIDs18a6cIiCxeA");
        assert_eq!(best.details.as_deref(), Some("75.7M monthly audience"));

        let brought: Vec<Item> = found.brought.into_iter().map(|own| own.item).collect();
        assert_eq!(
            titles(&brought),
            [
                "Instant Crush (feat. Julian Casablancas)",
                "The Game of Love"
            ]
        );
        let groups = by_kind(brought.into_iter().chain(found.rest));
        let kinds: Vec<Search> = groups.iter().map(|group| group.0).collect();
        assert_eq!(
            kinds,
            [
                Search::Songs,
                Search::Albums,
                Search::Artists,
                Search::Playlists,
                Search::Videos,
                Search::Podcasts,
            ]
        );
        let group = |at: usize| groups[at].1.as_slice();
        // First what came with the card, which leaves its own artist out.
        assert_eq!(
            titles(group(0)),
            [
                "Instant Crush (feat. Julian Casablancas)",
                "The Game of Love",
                "Giorgio by Moroder",
            ]
        );
        for item in group(0) {
            let Item::Song(song) = item else { panic!() };
            assert_eq!(super::super::names(&song.artists), "Daft Punk");
            assert_eq!(song.artists[0].id.as_deref(), Some(best.id.as_str()));
        }

        let Item::Collection(album) = &group(1)[0] else {
            panic!()
        };
        assert_eq!(album.id, "OLAK5uy_kNhM2yaBTOVwrcZJepB1C9P3-n5_Sfy5c");
        assert_eq!(album.details.as_deref(), Some("Album • Daft Punk • 2013"));
        assert_eq!(album.artists[0].name, "Daft Punk");
        let Item::Collection(playlist) = &group(3)[0] else {
            panic!()
        };
        assert_eq!(
            playlist.details.as_deref(),
            Some("YouTube Music • 25 songs")
        );
        let Item::Artist(artist) = &group(2)[0] else {
            panic!()
        };
        assert_eq!(artist.details.as_deref(), Some("265M monthly audience"));

        // A music video by an artist, and an episode of a podcast.
        let videos: Vec<_> = group(4)
            .iter()
            .map(|item| match item {
                Item::Video(clip) => (
                    clip.video.channel.as_deref(),
                    clip.video.remark.as_deref(),
                    clip.details.as_deref(),
                    clip.artists.len(),
                ),
                _ => panic!(),
            })
            .collect();
        assert_eq!(
            videos,
            [
                (
                    Some("Daft Punk"),
                    Some("165M views"),
                    Some("Daft Punk • 165M views"),
                    1
                ),
                (
                    Some("Synthwave Pro Music Spotlight"),
                    Some("Nov 21, 2025"),
                    Some("Nov 21, 2025 • Synthwave Pro Music Spotlight"),
                    0
                ),
            ]
        );
    }

    #[test]
    fn a_podcast_is_a_playlist_of_videos() {
        let found = everything(&read("music_search")).unwrap();
        let is_podcast = |item: &&Item| matches!(item, Item::Podcast(_));
        let podcasts: Vec<&Item> = found.rest.iter().filter(is_podcast).collect();
        let [Item::Podcast(podcast)] = podcasts.as_slice() else {
            panic!("{podcasts:?}");
        };
        assert_eq!(podcast.id, "PLd5n_pQBLVT5-7ECxrYu44dh_JmihOH0a");
        assert_eq!(podcast.title, "Speakeasy Unfiltered");
        assert_eq!(podcast.channel.as_deref(), Some("Speak Easy Unfiltered"));
        assert!(podcast.channel_id.is_some() && podcast.square);
    }

    #[test]
    fn an_album_can_be_the_best_match() {
        let found = everything(&read("music_album_card")).unwrap();
        let Some(Item::Collection(album)) = found.best.map(|best| best.item) else {
            panic!("no album");
        };
        assert_eq!(album.id, "OLAK5uy_kNhM2yaBTOVwrcZJepB1C9P3-n5_Sfy5c");
        assert!(album.is_album());
        assert_eq!(album.title, "Random Access Memories");
    }

    #[test]
    fn songs_name_their_artists_album_and_length() {
        let page = first(&read("music_songs"), Search::Songs).unwrap();
        assert!(page.next.is_some());
        let Item::Song(song) = &page.items[0] else {
            panic!()
        };
        assert_eq!(song.id, "khnokW3Mw24");
        let artists: Vec<&str> = song.artists.iter().map(|link| &*link.name).collect();
        assert_eq!(artists, ["Daft Punk", "Julian Casablancas"]);
        assert!(song.artists.iter().all(|link| link.id.is_some()));
        assert_eq!(song.album.as_deref(), Some("Random Access Memories"));
        assert_eq!(song.seconds, Some(338));
        assert!(song.cover.as_deref().unwrap().contains("=w120-h120"));
    }

    #[test]
    fn nothing_found_is_not_an_error() {
        let answer = json!({"contents": {"tabbedSearchResultsRenderer": {"tabs": []}}});
        assert_eq!(first(&answer, Search::Songs).unwrap(), Page::default());
        assert_eq!(everything(&answer).unwrap(), Found::default());
        assert!(everything(&json!({})).is_err());
    }

    #[test]
    #[ignore = "asks YouTube Music"]
    fn youtube_music_still_answers_searches_this_way() {
        let music = Music::new(crate::Http::default(), "TR").speaking("tr");
        let found = music.search("daft punk").unwrap();
        let best = found.best.unwrap().item;
        assert!(matches!(best, Item::Artist(artist) if artist.name == "Daft Punk"));
        assert!(!found.brought.is_empty());
        let groups = by_kind(found.rest);
        assert!(groups.len() >= 4, "{groups:?}");
        for kind in [
            Search::Songs,
            Search::Videos,
            Search::Albums,
            Search::Playlists,
            Search::Artists,
            Search::Podcasts,
        ] {
            let page = music.search_for("tarih", kind).unwrap();
            assert!(!page.items.is_empty(), "{kind:?}");
            if let Some(next) = &page.next {
                let more = music.search_after(next, kind).unwrap();
                assert!(!more.items.is_empty(), "{kind:?}");
            }
        }
    }
}
