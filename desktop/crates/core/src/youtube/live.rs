//! What is live now on YouTube. The page's ID follows NewPipe Extractor (GPL-3.0-or-later):
//! https://github.com/TeamNewPipe/NewPipeExtractor

use serde_json::{Value, json};

use super::{Item, YouTube, channel, items};
use crate::innertube::Client;
use crate::{Error, Page, Result};

impl YouTube {
    /// The streams YouTube shows on its page of them, the most watched ones first.
    pub fn live(&self) -> Result<Page<Item>> {
        let page = json!({
            "browseId": "UC4R8DWoMoI7CAwX8_LjQHig",
            "params": "EgdsaXZldGFikgEDCKEK",
        });
        first(&self.0.ask_as_visitor(Client::Web, "browse", page)?)
    }

    /// The streams that follow a [`Page`] of them.
    pub fn live_after(&self, next: &str) -> Result<Page<Item>> {
        let next = json!({"continuation": next});
        // Only who got the first part gets the others.
        let answer = self.0.ask_as_visitor(Client::Web, "browse", next)?;
        Ok(items::following(&answer).map(only_live).unwrap_or_default())
    }
}

fn first(answer: &Value) -> Result<Page<Item>> {
    let list = channel::open_tab(answer).ok_or_else(|| Error::unreadable("no live streams"))?;
    Ok(only_live(channel::list(list)))
}

/// Without streams that ended while the answer was put together.
fn only_live(mut page: Page<Item>) -> Page<Item> {
    page.items
        .retain(|item| matches!(item, Item::Video(video) if video.live));
    page
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::youtube::tests::read;

    #[test]
    fn live_streams_are_read_with_who_streams_them() {
        let page = first(&read("live")).unwrap();
        assert_eq!(page.items.len(), 3);
        assert!(page.next.is_some());
        let mut watching = Vec::new();
        for item in &page.items {
            let Item::Video(stream) = item else {
                panic!("not a stream")
            };
            assert!(stream.live && stream.channel.is_some() && stream.avatar.is_some());
            watching.push(stream.views);
        }
        // Some streams keep it to themselves.
        assert_eq!(watching, [Some(1_938), Some(36_601), None]);
    }

    #[test]
    #[ignore = "asks YouTube"]
    fn youtube_still_lists_live_streams_this_way() {
        let youtube = YouTube::new(crate::Http::default(), "US");
        let page = youtube.live().unwrap();
        assert!(page.items.len() > 5, "{page:?}");
        let more = youtube.live_after(page.next.as_deref().unwrap()).unwrap();
        assert!(!more.items.is_empty());
    }
}
