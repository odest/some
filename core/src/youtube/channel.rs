//! A channel's page and its lists. How the lists are told apart follows NewPipe Extractor
//! (GPL-3.0-or-later): https://github.com/TeamNewPipe/NewPipeExtractor

use serde_json::{Value, json};

use super::{Channel, Item, YouTube, items};
use crate::innertube::Client;
use crate::json::Json;
use crate::{Error, Page, Result, numbers};

/// One of a channel's lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tab {
    Videos,
    Shorts,
    /// Live streams, past and present
    Live,
    Podcasts,
    Courses,
    /// Albums and singles
    Releases,
    Playlists,
}

impl Tab {
    pub const ALL: [Self; 7] = [
        Self::Videos,
        Self::Shorts,
        Self::Live,
        Self::Podcasts,
        Self::Courses,
        Self::Releases,
        Self::Playlists,
    ];

    /// The end of its page's address, and what asks for it.
    fn address(self) -> (&'static str, &'static str) {
        match self {
            Self::Videos => ("videos", "EgZ2aWRlb3PyBgQKAjoA"),
            Self::Shorts => ("shorts", "EgZzaG9ydHPyBgUKA5oBAA%3D%3D"),
            Self::Live => ("streams", "EgdzdHJlYW1z8gYECgJ6AA%3D%3D"),
            Self::Podcasts => ("podcasts", "Eghwb2RjYXN0c_IGBQoDugEA"),
            Self::Courses => ("courses", "Egdjb3Vyc2Vz8gYFCgPCAQA%3D"),
            Self::Releases => ("releases", "EghyZWxlYXNlc_IGBQoDsgEA"),
            Self::Playlists => ("playlists", "EglwbGF5bGlzdHPyBgQKAkIA"),
        }
    }

    /// The list a tab of the page leads to, unless it is one the app doesn't show, such as posts.
    fn of(tab: &Value) -> Option<Self> {
        let address = tab.string("endpoint.commandMetadata.webCommandMetadata.url")?;
        let end = address.rsplit('/').next()?;
        Self::ALL.into_iter().find(|tab| tab.address().0 == end)
    }
}

/// A channel's page with one of its lists open.
#[derive(Clone, Debug, PartialEq)]
pub struct ChannelPage {
    pub channel: Channel,
    /// Its name in addresses, such as "@BlenderOfficial".
    pub handle: Option<String>,
    /// The wide picture at the top of its page.
    pub banner: Option<String>,
    /// The lists it has.
    pub tabs: Vec<Tab>,
    /// The list that is open, or `None` if the channel has none.
    pub open: Option<Tab>,
    pub list: Page<Item>,
}

impl YouTube {
    /// The channel `id` with its list `tab`, or without one with its videos, or the first list of
    /// a channel that has no videos.
    pub fn channel(&self, id: &str, tab: Option<Tab>) -> Result<ChannelPage> {
        let ask = |tab: Tab| {
            let page = json!({"browseId": id, "params": tab.address().1});
            let answer = self.0.ask(Client::Web, "en", "browse", page)?;
            read(&answer, id)
        };
        let page = ask(tab.unwrap_or(Tab::Videos))?;
        match page.tabs.first() {
            // YouTube opens the channel's home for a list it doesn't have.
            Some(first) if page.open.is_none() && tab.is_none() => ask(*first),
            _ => Ok(page),
        }
    }

    /// The ID of the channel at `address`, such as "https://www.youtube.com/@BlenderOfficial".
    /// An address with a name in place of the ID has to be asked about.
    pub fn channel_id(&self, address: &str) -> Result<String> {
        if let Some(id) = id_in(address) {
            return Ok(id.to_owned());
        }
        let page = json!({"url": address});
        let answer = self
            .0
            .ask(Client::Web, "en", "navigation/resolve_url", page)
            .map_err(|error| match error {
                Error::Status(404) => Error::Unavailable("This channel does not exist.".into()),
                error => error,
            })?;
        answer
            .string("endpoint.browseEndpoint.browseId")
            .filter(|id| id.starts_with("UC"))
            .ok_or_else(|| Error::unreadable("not a channel's address"))
    }

    /// What follows a [`Page`] of a channel's list or of a playlist.
    pub fn after(&self, next: &str) -> Result<Page<Item>> {
        // Any other list is asked for with a word of YouTube's, but a mix with several fields.
        if next.starts_with('{') {
            return self.mix_after(next);
        }
        let next = json!({"continuation": next});
        let answer = self.0.ask(Client::Web, "en", "browse", next)?;
        // After the end YouTube answers without a list.
        Ok(items::following(&answer).unwrap_or_default())
    }
}

/// The channel's ID, if `address` has it.
fn id_in(address: &str) -> Option<&str> {
    let (_, id) = address.split_once("/channel/")?;
    id.split(['/', '?', '#']).next().filter(|id| !id.is_empty())
}

fn tabs(answer: &Value) -> impl Iterator<Item = &Value> {
    let tabs = answer.list("contents.twoColumnBrowseResultsRenderer.tabs");
    tabs.iter().map(|tab| tab.at("tabRenderer"))
}

/// What is on the open tab of a page.
pub(super) fn open_tab(answer: &Value) -> Option<&Value> {
    tabs(answer)
        .find(|tab| tab.at("selected").as_bool() == Some(true))
        .map(|tab| tab.at("content"))
}

/// The list on a tab.
pub(super) fn list(content: &Value) -> Page<Item> {
    let grid = content.list("richGridRenderer.contents");
    if grid.is_empty() {
        items::page(content.list("sectionListRenderer.contents"))
    } else {
        items::page(grid)
    }
}

fn read(answer: &Value, id: &str) -> Result<ChannelPage> {
    let header = answer.at("header.pageHeaderRenderer.content.pageHeaderViewModel");
    let about = answer.at("metadata.channelMetadataRenderer");
    let Some(name) = about
        .string("title")
        .or_else(|| header.words("title.dynamicTextViewModel.text"))
        .or_else(|| answer.string("header.pageHeaderRenderer.pageTitle"))
    else {
        // "This channel does not exist."
        return Err(match answer.words("alerts.0.alertRenderer.text") {
            Some(reason) => Error::Unavailable(reason),
            None => Error::unreadable("no channel"),
        });
    };
    let words: Vec<String> = header
        .list("metadata.contentMetadataViewModel.metadataRows")
        .iter()
        .flat_map(|row| row.list("metadataParts"))
        .filter_map(|part| part.words("text"))
        .collect();
    let marks = header.list("title.dynamicTextViewModel.text.attachmentRuns");
    let verified = marks.iter().any(|mark| {
        let pictures = mark.list("element.type.imageType.image.sources");
        pictures.iter().any(|picture| {
            matches!(
                picture.at("clientResource.imageName").as_str(),
                // A musician's own channel has a note in place of the tick.
                Some("CHECK_CIRCLE_FILLED" | "AUDIO_BADGE")
            )
        })
    });
    let tabs: Vec<(Tab, &Value)> = tabs(answer)
        .filter_map(|tab| Some((Tab::of(tab)?, tab)))
        .collect();
    let open = tabs
        .iter()
        .find(|(_, tab)| tab.at("selected").as_bool() == Some(true));
    Ok(ChannelPage {
        channel: Channel {
            id: id.to_owned(),
            name,
            avatar: about
                .picture("avatar.thumbnails")
                .or_else(|| {
                    header.picture(
                        "image.decoratedAvatarViewModel.avatar.avatarViewModel.image.sources",
                    )
                })
                .map(|image| image.url),
            subscribers: words
                .iter()
                .find(|text| text.contains("subscriber"))
                .and_then(|text| numbers::count(text)),
            about: about.string("description"),
            verified,
        },
        handle: words.into_iter().find(|text| text.starts_with('@')),
        banner: header
            .picture("banner.imageBannerViewModel.image.sources")
            .map(|image| image.url),
        list: open.map_or_else(Page::default, |(_, tab)| list(tab.at("content"))),
        open: open.map(|(tab, _)| *tab),
        tabs: Tab::ALL
            .into_iter()
            .filter(|known| tabs.iter().any(|(tab, _)| tab == known))
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::youtube::tests::read as answer;
    use crate::youtube::{Playlist, Video};

    const BLENDER: &str = "UCSMOQeBJ2RAnuFungnQOxLg";

    fn videos(page: &ChannelPage) -> Vec<&Video> {
        page.list
            .items
            .iter()
            .map(|item| match item {
                Item::Video(video) => video,
                other => panic!("not a video: {other:?}"),
            })
            .collect()
    }

    fn playlists(page: &ChannelPage) -> Vec<&Playlist> {
        page.list
            .items
            .iter()
            .map(|item| match item {
                Item::Playlist(playlist) => playlist,
                other => panic!("not a playlist: {other:?}"),
            })
            .collect()
    }

    #[test]
    fn a_channel_is_read_with_its_videos() {
        let page = read(&answer("channel"), BLENDER).unwrap();
        let channel = &page.channel;
        assert_eq!(
            (channel.id.as_str(), channel.name.as_str()),
            (BLENDER, "Blender")
        );
        assert_eq!(
            (channel.subscribers, channel.verified),
            (Some(1_260_000), true)
        );
        let about = channel.about.as_deref().unwrap();
        assert!(about.starts_with("Official YouTube channel for Blender"));
        assert!(channel.avatar.as_deref().unwrap().contains("=s900"));
        assert_eq!(page.handle.as_deref(), Some("@BlenderOfficial"));
        assert!(page.banner.as_deref().unwrap().starts_with("https://yt3."));
        assert_eq!(
            page.tabs,
            [
                Tab::Videos,
                Tab::Shorts,
                Tab::Live,
                Tab::Podcasts,
                Tab::Playlists
            ]
        );
        assert_eq!(page.open, Some(Tab::Videos));

        let videos = videos(&page);
        assert_eq!(videos.len(), 3);
        assert!(page.list.next.is_some());
        for video in videos {
            assert!(!video.title.is_empty() && video.thumbnail.is_some());
            assert!(video.seconds.is_some() && video.views.is_some() && video.published.is_some());
        }
    }

    #[test]
    fn shorts_are_read() {
        let page = read(&answer("channel_shorts"), BLENDER).unwrap();
        assert_eq!(page.open, Some(Tab::Shorts));
        let shorts = videos(&page);
        assert_eq!(shorts.len(), 2);
        assert_eq!(shorts[0].id, "ljj8nhLYt6A");
        assert_eq!(
            shorts[0].title,
            "Participate in Blender Fundraiser for 2027"
        );
        assert_eq!(shorts[0].views, Some(15_000));
        assert!(shorts[0].thumbnail.is_some());
    }

    #[test]
    fn playlists_are_read() {
        let page = read(&answer("channel_playlists"), BLENDER).unwrap();
        assert_eq!(page.open, Some(Tab::Playlists));
        assert!(page.list.next.is_some());
        let playlists = playlists(&page);
        assert_eq!(playlists[0].title, "Blender Conference 2026");
        assert_eq!(
            (playlists[0].videos, playlists[0].square),
            (Some(95), false)
        );
        // The page says "Playlist" where others name the channel.
        assert_eq!(playlists[0].channel, None);
    }

    #[test]
    fn releases_are_read_with_their_square_covers() {
        let id = "UC_kRDKYrUlrbtrSiyu5Tflg";
        let page = read(&answer("channel_releases"), id).unwrap();
        assert_eq!(page.open, Some(Tab::Releases));
        let release = playlists(&page)[0];
        assert_eq!(release.title, "Veridis Quo");
        assert!(release.id.starts_with("OLAK5uy_"));
        assert!(release.square);
        assert_eq!(release.videos, Some(2));
        assert_eq!(release.channel.as_deref(), Some("Daft Punk"));
        assert_eq!(release.channel_id.as_deref(), Some(id));
    }

    #[test]
    fn an_address_with_an_id_is_not_asked_about() {
        for end in ["", "/videos", "?view=0"] {
            let address = format!("https://www.youtube.com/channel/{BLENDER}{end}");
            assert_eq!(id_in(&address), Some(BLENDER));
        }
        for address in ["https://www.youtube.com/@BlenderOfficial", "/channel/", ""] {
            assert_eq!(id_in(address), None);
        }
    }

    #[test]
    fn a_channel_without_lists_has_none_open() {
        let id = "UCidyEq0ZC6rcqZmwKt_g_2g";
        let page = read(&answer("channel_topic"), id).unwrap();
        assert_eq!(page.channel.name, "Boards of Canada - Topic");
        assert_eq!((page.tabs.len(), page.open), (0, None));
        assert!(page.list.items.is_empty());
    }

    #[test]
    fn a_channel_that_is_gone_says_so() {
        let gone = json!({"alerts": [{"alertRenderer": {
            "type": "ERROR", "text": {"simpleText": "This channel does not exist."}
        }}]});
        assert_eq!(
            read(&gone, "UC"),
            Err(Error::Unavailable("This channel does not exist.".into()))
        );
        assert!(matches!(read(&json!({}), "UC"), Err(Error::Unreadable(_))));
    }

    #[test]
    #[ignore = "asks YouTube"]
    fn youtube_still_lays_channels_out_this_way() {
        let youtube = YouTube::new(crate::Http::default(), "US");
        let address = "https://www.youtube.com/@BlenderOfficial";
        assert_eq!(youtube.channel_id(address).unwrap(), BLENDER);
        let page = youtube.channel(BLENDER, None).unwrap();
        assert_eq!(page.open, Some(Tab::Videos));
        assert!(page.list.items.len() > 10, "{page:?}");
        let next = page.list.next.as_deref().unwrap();
        assert!(!youtube.after(next).unwrap().items.is_empty());
        for tab in page.tabs {
            let page = youtube.channel(BLENDER, Some(tab)).unwrap();
            assert_eq!(page.open, Some(tab));
            assert!(!page.list.items.is_empty(), "{tab:?}");
        }
        // Courses and releases, which that channel doesn't have.
        for (id, tab) in [
            ("UCX6b17PVsYBQ0ip5gyeme-Q", Tab::Courses),
            ("UC_kRDKYrUlrbtrSiyu5Tflg", Tab::Releases),
        ] {
            let page = youtube.channel(id, Some(tab)).unwrap();
            assert_eq!(page.open, Some(tab));
            assert!(!playlists(&page).is_empty());
        }
    }
}
