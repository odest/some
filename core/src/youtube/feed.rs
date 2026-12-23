//! What channels uploaded last. YouTube has feeds of it, for news readers. They are small and come
//! quickly, but don't say how long a video is, and YouTube refuses them to who asks for many. The
//! lists of a channel's uploads say the same, and take ten times as much.

use std::collections::HashSet;

use roxmltree::{Document, Node};

use super::{Item, Video, YouTube};
use crate::{Error, Result, numbers};

/// What a channel uploaded last, the newest first: up to 15 videos and Shorts together.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Newest {
    pub videos: Vec<Video>,
    pub shorts: Vec<Video>,
}

impl YouTube {
    /// What the channel `id` uploaded last. YouTube makes the answer anew every 15 minutes.
    pub fn newest(&self, id: &str) -> Result<Newest> {
        let url = format!("https://www.youtube.com/feeds/videos.xml?channel_id={id}");
        newest(&self.0.http.text(&url, &[])?, id)
    }

    /// The same as [`Self::newest`] from the lists of the channel's uploads, for when YouTube refuses
    /// its feed. It says when something came out only as near as "2 days ago".
    pub fn uploads(&self, id: &str) -> Result<Newest> {
        let list = |kind| list_of(id, kind).ok_or_else(|| Error::unreadable("no channel's ID"));
        let uploads = match self.playlist(&list(EVERYTHING)?) {
            Ok(page) => videos(page.list.items),
            Err(Error::Unavailable(_)) => {
                // Without uploads there is no list of them, and neither is there without a channel.
                self.channel(id, None)?;
                return Ok(Newest::default());
            }
            Err(error) => return Err(error),
        };
        let uploads: Vec<Video> = uploads.take(MOST).collect();
        // They don't say which of them are Shorts, but another list does.
        let shorts = if uploads.iter().any(may_be_short) {
            match self.playlist(&list(SHORTS)?) {
                Ok(page) => videos(page.list.items).map(|short| short.id).collect(),
                Err(Error::Unavailable(_)) => HashSet::new(),
                Err(error) => return Err(error),
            }
        } else {
            HashSet::new()
        };
        Ok(told_apart(uploads, &shorts, id))
    }
}

/// As many as a feed has.
const MOST: usize = 15;
/// How long a Short can be, in seconds.
const LONGEST_SHORT: u64 = 3 * 60;

/// What the ID of the list of all that a channel uploaded starts with, in place of the channel's "UC".
const EVERYTHING: &str = "UU";
/// The same for the list of its Shorts.
const SHORTS: &str = "UUSH";

/// The list of what the channel `id` uploaded that starts with `kind`.
fn list_of(id: &str, kind: &str) -> Option<String> {
    Some(format!("{kind}{}", id.strip_prefix("UC")?))
}

fn videos(items: Vec<Item>) -> impl Iterator<Item = Video> {
    items.into_iter().filter_map(|item| match item {
        Item::Video(video) => Some(video),
        _ => None,
    })
}

/// The list doesn't say how long they are if the channel uploads nothing but Shorts.
fn may_be_short(video: &Video) -> bool {
    !video.live && video.seconds.is_none_or(|length| length <= LONGEST_SHORT)
}

/// What the channel `id` uploaded, of which `shorts` are the IDs of the Shorts.
fn told_apart(uploads: Vec<Video>, shorts: &HashSet<String>, id: &str) -> Newest {
    let by_it = |video| Video {
        // Of a video by more than one the list names another one too.
        channel_id: Some(id.to_owned()),
        ..video
    };
    let uploads = uploads.into_iter().map(by_it);
    let (shorts, videos) = uploads.partition(|video| shorts.contains(&video.id));
    Newest { videos, shorts }
}

fn newest(feed: &str, channel: &str) -> Result<Newest> {
    let feed = Document::parse(feed).map_err(|error| Error::unreadable(error.to_string()))?;
    let feed = feed.root_element();
    if !is(&feed, "feed") {
        return Err(Error::unreadable("no feed"));
    }
    let mut newest = Newest::default();
    for entry in feed.children().filter(|node| is(node, "entry")) {
        match read(entry, channel) {
            Some((video, true)) => newest.shorts.push(video),
            Some((video, false)) => newest.videos.push(video),
            None => {}
        }
    }
    Ok(newest)
}

/// Whether `node` has this name, in whichever of the feed's vocabularies.
fn is(node: &Node, name: &str) -> bool {
    node.is_element() && node.tag_name().name() == name
}

/// A video, and whether it is a Short.
fn read(entry: Node, channel: &str) -> Option<(Video, bool)> {
    // The first of its name: the title and the link come before those of the media in the entry.
    let part = |name| entry.descendants().find(|node| is(node, name));
    let text = |name| {
        let text = part(name)?.text()?.trim();
        (!text.is_empty()).then(|| text.to_owned())
    };
    let said = |name, field| part(name)?.attribute(field).map(str::to_owned);
    let video = Video {
        id: text("videoId")?,
        title: text("title")?,
        channel: text("name"),
        channel_id: Some(channel.to_owned()),
        // The next larger one. A Short's is its upright frame between black bars.
        thumbnail: said("thumbnail", "url").map(|url| url.replace("/mqdefault.", "/hqdefault.")),
        views: said("statistics", "views").and_then(|views| views.parse().ok()),
        published: text("published").and_then(|date| numbers::date(&date)),
        ..Video::default()
    };
    let short = said("link", "href").is_some_and(|link| link.contains("/shorts/"));
    Some((video, short))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINUS: &str = "UCsXVk37bltHxD1rDPwtNM8Q";

    #[test]
    fn a_feed_tells_shorts_from_videos() {
        let path = format!("{}/tests/data/newest.xml", env!("CARGO_MANIFEST_DIR"));
        let newest = newest(&std::fs::read_to_string(path).unwrap(), LINUS).unwrap();
        assert_eq!((newest.videos.len(), newest.shorts.len()), (2, 1));
        let video = &newest.videos[0];
        assert_eq!(video.id, "h_eoe--f5Jk");
        assert_eq!(video.channel_id.as_deref(), Some(LINUS));
        assert!(video.channel.is_some() && video.views.is_some());
        assert!(video.published.unwrap() > newest.videos[1].published.unwrap());
        assert!(video.thumbnail.as_deref().unwrap().contains("hqdefault"));
        assert_eq!(newest.shorts[0].id, "_ak28Nr7JAU");
    }

    #[test]
    fn a_page_of_something_else_is_no_feed() {
        let page = newest("<html><body/></html>", LINUS);
        assert!(matches!(page, Err(Error::Unreadable(_))));
    }

    #[test]
    fn uploads_are_told_apart_by_the_list_of_shorts() {
        let upload = |id: &str, seconds| Video {
            id: id.into(),
            seconds,
            channel_id: Some("UCanother".into()),
            ..Video::default()
        };
        let uploads = vec![
            upload("long", Some(181)),
            upload("short", Some(180)),
            upload("trailer", Some(60)),
            Video {
                live: true,
                ..upload("stream", None)
            },
            upload("unknown", None),
        ];
        let may_be: Vec<bool> = uploads.iter().map(may_be_short).collect();
        assert_eq!(may_be, [false, true, true, false, true]);
        let shorts = HashSet::from(["short", "unknown", "older"].map(str::to_owned));
        let newest = told_apart(uploads, &shorts, LINUS);
        let ids = |videos: &[Video]| -> Vec<String> {
            videos.iter().map(|video| video.id.clone()).collect()
        };
        assert_eq!(ids(&newest.videos), ["long", "trailer", "stream"]);
        assert_eq!(ids(&newest.shorts), ["short", "unknown"]);
        assert_eq!(newest.shorts[0].channel_id.as_deref(), Some(LINUS));
    }

    #[test]
    fn a_channels_id_leads_to_its_lists() {
        assert_eq!(
            list_of(LINUS, SHORTS).as_deref(),
            Some("UUSHsXVk37bltHxD1rDPwtNM8Q")
        );
        assert_eq!(list_of("@handle", EVERYTHING), None);
    }

    #[test]
    #[ignore = "asks YouTube"]
    fn youtube_still_lists_uploads() {
        let youtube = YouTube::new(crate::Http::default(), "US");
        let newest = youtube.uploads(LINUS).unwrap();
        assert!(!newest.videos.is_empty() && !newest.shorts.is_empty());
        assert_eq!(newest.videos.len() + newest.shorts.len(), MOST);
        let mut all = newest.videos.iter().chain(&newest.shorts);
        assert!(all.all(|video| video.published.is_some() && video.seconds.is_some()));
        // A channel without uploads, and none at all.
        let empty = youtube.uploads("UCidyEq0ZC6rcqZmwKt_g_2g");
        assert!(empty.is_ok(), "{empty:?}");
        let gone = youtube.uploads("UCaaaaaaaaaaaaaaaaaaaaaa");
        assert!(matches!(gone, Err(Error::Unavailable(_))), "{gone:?}");
    }

    #[test]
    #[ignore = "asks YouTube"]
    fn youtube_still_has_feeds() {
        let youtube = YouTube::new(crate::Http::default(), "US");
        let newest = youtube.newest(LINUS).unwrap();
        assert!(newest.videos.len() + newest.shorts.len() > 5);
        assert!(newest.videos.iter().all(|video| video.published.is_some()));
        let gone = youtube.newest("UCaaaaaaaaaaaaaaaaaaaaaa");
        assert_eq!(gone, Err(Error::Status(404)));
    }
}
