//! The feeds YouTube has of its channels, for news readers. They are small and come quickly, but
//! don't say how long a video is.

use roxmltree::{Document, Node};

use super::{Video, YouTube};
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
