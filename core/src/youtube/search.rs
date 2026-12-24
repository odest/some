use serde_json::{Value, json};

use super::{Item, YouTube, items};
use crate::innertube::Client;
use crate::json::Json;
use crate::{Error, Page, Result};

/// What a search looks for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Search {
    /// Videos, live streams, channels, and playlists, in YouTube's order
    #[default]
    All,
    /// Videos and live streams
    Videos,
    Channels,
    Playlists,
}

impl Search {
    /// The filter as YouTube's address for it holds it. The last field turns off correcting the
    /// words, so what is asked for is what is searched for.
    fn filter(self) -> &'static str {
        match self {
            Self::All => "8AEB",
            Self::Videos => "EgIQAfABAQ%3D%3D",
            Self::Channels => "EgIQAvABAQ%3D%3D",
            Self::Playlists => "EgIQA_ABAQ%3D%3D",
        }
    }

    /// Whether the search is for what `item` is. YouTube puts the channel it thinks is meant
    /// above any kind of results.
    fn wants(self, item: &Item) -> bool {
        match self {
            Self::All => true,
            Self::Videos => matches!(item, Item::Video(_)),
            Self::Channels => matches!(item, Item::Channel(_)),
            Self::Playlists => matches!(item, Item::Playlist(_)),
        }
    }
}

impl YouTube {
    /// What YouTube finds for `words`.
    pub fn search(&self, words: &str, kind: Search) -> Result<Page<Item>> {
        let answer = self.0.ask(
            Client::Web,
            "en",
            "search",
            json!({"query": words, "params": kind.filter()}),
        )?;
        first(&answer, kind)
    }

    /// The results of `kind` that follow a [`Page`] of them.
    pub fn search_after(&self, next: &str, kind: Search) -> Result<Page<Item>> {
        let answer = self
            .0
            .ask(Client::Web, "en", "search", json!({"continuation": next}))?;
        after(&answer, kind)
    }
}

fn only(kind: Search, mut page: Page<Item>) -> Page<Item> {
    page.items.retain(|item| kind.wants(item));
    page
}

fn first(answer: &Value, kind: Search) -> Result<Page<Item>> {
    let sections =
        "contents.twoColumnSearchResultsRenderer.primaryContents.sectionListRenderer.contents";
    if !answer.has(sections) {
        return Err(Error::unreadable("no search results"));
    }
    Ok(only(kind, items::page(answer.list(sections))))
}

fn after(answer: &Value, kind: Search) -> Result<Page<Item>> {
    let page =
        items::following(answer).ok_or_else(|| Error::unreadable("no more search results"))?;
    Ok(only(kind, page))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::numbers::now;
    use crate::youtube::{Channel, Playlist, Video, tests::read};

    fn videos(page: &Page<Item>) -> Vec<&Video> {
        page.items
            .iter()
            .filter_map(|item| {
                if let Item::Video(video) = item {
                    Some(video)
                } else {
                    None
                }
            })
            .collect()
    }

    #[test]
    fn a_video_by_several_channels_leads_to_the_first() {
        let answer = json!([{"videoRenderer": {
            "videoId": "WhWc3b3KhnY",
            "title": {"simpleText": "Spring"},
            "longBylineText": {"runs": [{
                "text": "Blender Studio and Blender",
                "navigationEndpoint": {"showDialogCommand": {}},
            }]},
            "channelThumbnailSupportedRenderers": {"channelThumbnailWithLinkRenderer": {
                "navigationEndpoint": {"browseEndpoint": {"browseId": "UCz75RVbH8q2jdBJ4SnwuZZQ"}},
            }},
        }}]);
        let page = items::page(answer.as_array().unwrap());
        let video = videos(&page)[0];
        assert_eq!(
            (video.channel.as_deref(), video.channel_id.as_deref()),
            (
                Some("Blender Studio and Blender"),
                Some("UCz75RVbH8q2jdBJ4SnwuZZQ")
            )
        );
    }

    #[test]
    fn everything_found_is_read_in_order() {
        let page = first(&read("search"), Search::All).unwrap();
        let ids: Vec<&str> = page.items.iter().map(Item::id).collect();
        assert_eq!(
            ids,
            [
                "PL6B3937A5D230E335",
                "WhWc3b3KhnY",
                "PLav47HAVZMjnTFVZL-aImCQIC0uLZtNCz",
                "UXqq0ZvbOnk",
                "UCz75RVbH8q2jdBJ4SnwuZZQ",
            ]
        );
        assert!(page.next.is_some());

        let spring = videos(&page)[0];
        assert_eq!(spring.title, "Spring - Blender Open Movie");
        assert_eq!(spring.channel.as_deref(), Some("Blender Studio"));
        assert_eq!(
            spring.channel_id.as_deref(),
            Some("UCz75RVbH8q2jdBJ4SnwuZZQ")
        );
        assert!(
            spring
                .avatar
                .as_deref()
                .unwrap()
                .starts_with("https://yt3.ggpht.com/")
        );
        assert!(
            spring
                .thumbnail
                .as_deref()
                .unwrap()
                .starts_with("https://i.ytimg.com/vi/WhWc3b3KhnY/")
        );
        assert_eq!(
            (spring.seconds, spring.views, spring.live),
            (Some(465), Some(11_080_308), false)
        );
        let years = (now() - spring.published.unwrap()) / (365 * 24 * 60 * 60);
        assert_eq!(years, 7);

        let Item::Playlist(movies) = &page.items[0] else {
            panic!("not a playlist")
        };
        assert_eq!(movies.title, "Official Blender Open Movies");
        assert_eq!(movies.channel.as_deref(), Some("Blender"));
        assert_eq!(
            movies.channel_id.as_deref(),
            Some("UCSMOQeBJ2RAnuFungnQOxLg")
        );
        assert_eq!(
            (movies.videos, movies.mix, movies.square),
            (Some(17), false, false)
        );

        let Item::Channel(studio) = &page.items[4] else {
            panic!("not a channel")
        };
        let Channel {
            name,
            subscribers,
            verified,
            about,
            ..
        } = studio;
        assert_eq!(
            (name.as_str(), *subscribers, *verified),
            ("Blender Studio", Some(579_000), true)
        );
        assert!(
            about
                .as_deref()
                .unwrap()
                .starts_with("Welcome to the official Blender Studio channel!")
        );
    }

    #[test]
    fn only_what_is_looked_for_is_kept() {
        for (kind, found) in [
            (Search::Videos, 2),
            (Search::Channels, 1),
            (Search::Playlists, 2),
        ] {
            let page = first(&read("search"), kind).unwrap();
            assert_eq!(page.items.len(), found, "{kind:?}");
            assert!(page.next.is_some());
        }
    }

    #[test]
    fn the_next_page_is_read() {
        let page = after(&read("search_more"), Search::All).unwrap();
        assert!(!videos(&page).is_empty());
        assert!(page.next.is_some());
    }

    #[test]
    fn live_streams_and_mixes_are_told_apart() {
        let page = first(&read("search_live"), Search::All).unwrap();
        let live = videos(&page)[0];
        assert!(live.live);
        assert_eq!(
            (live.seconds, live.views, live.published),
            (None, Some(13_253), None)
        );
        assert!(!videos(&page)[1].live);

        let mixes: Vec<&Playlist> = page
            .items
            .iter()
            .filter_map(|item| {
                if let Item::Playlist(playlist) = item {
                    Some(playlist)
                } else {
                    None
                }
            })
            .collect();
        assert!(mixes[0].mix);
        assert_eq!((mixes[0].channel.as_deref(), mixes[0].videos), (None, None));
        assert!(!mixes[1].mix);
        assert!(mixes[1].channel.is_some());
    }

    #[test]
    fn an_answer_laid_out_differently_is_an_error() {
        assert!(matches!(
            first(&json!({"contents": {}}), Search::All),
            Err(Error::Unreadable(_))
        ));
        assert!(matches!(
            after(&json!({}), Search::All),
            Err(Error::Unreadable(_))
        ));
    }

    #[test]
    #[ignore = "asks YouTube"]
    fn youtube_still_answers_searches_this_way() {
        let youtube = YouTube::new(crate::Http::default(), "US");
        let page = youtube.search("blender open movie", Search::All).unwrap();
        assert!(videos(&page).len() > 5, "{page:?}");
        let more = youtube
            .search_after(page.next.as_deref().unwrap(), Search::All)
            .unwrap();
        assert!(!more.items.is_empty());
        for (kind, is) in [
            (
                Search::Videos,
                (|item| matches!(item, Item::Video(_))) as fn(&Item) -> bool,
            ),
            (Search::Channels, |item| matches!(item, Item::Channel(_))),
            (Search::Playlists, |item| matches!(item, Item::Playlist(_))),
        ] {
            let page = youtube.search("daft punk", kind).unwrap();
            assert!(
                !page.items.is_empty() && page.items.iter().all(is),
                "{kind:?}: {page:?}"
            );
        }
    }
}
