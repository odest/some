//! Mixes: playlists without an end that YouTube makes from a video. They have no page, and are listed
//! beside the video that plays. What asks for more of one follows NewPipe Extractor
//! (GPL-3.0-or-later): https://github.com/TeamNewPipe/NewPipeExtractor

use serde_json::{Value, json};

use super::{Item, Playlist, PlaylistPage, YouTube, items};
use crate::innertube::Client;
use crate::json::Json;
use crate::{Error, Page, Result};

/// Whether the playlist `id` is a mix.
pub(super) fn is_mix(id: &str) -> bool {
    id.starts_with("RD")
}

impl YouTube {
    pub(super) fn mix(&self, id: &str) -> Result<PlaylistPage> {
        read(&self.playing(json!({"playlistId": id}))?, id)
    }

    /// What follows in a mix after the video that `next` asks for.
    pub(super) fn mix_after(&self, next: &str) -> Result<Page<Item>> {
        let answer = self.playing(serde_json::from_str(next)?)?;
        Ok(list(answer.at(PANEL)))
    }

    /// What plays beside a video. YouTube goes on with a mix only for who it began it for.
    fn playing(&self, fields: Value) -> Result<Value> {
        self.0.ask_as_visitor(Client::Web, "next", fields)
    }
}

const PANEL: &str = "contents.twoColumnWatchNextResults.playlist.playlist";

/// The videos of a mix. The last one leads to more, so what asks for it asks for the next part.
fn list(panel: &Value) -> Page<Item> {
    let videos = panel.list("contents");
    let last = videos.last().unwrap_or(&Value::Null);
    let last = last.at("playlistPanelVideoRenderer.navigationEndpoint.watchEndpoint");
    let next = last.has("videoId").then(|| {
        json!({
            "videoId": last.at("videoId"),
            "playlistId": last.at("playlistId"),
            "playlistIndex": last.at("index"),
            "params": last.at("params"),
        })
        .to_string()
    });
    Page {
        next,
        ..items::page(videos)
    }
}

fn read(answer: &Value, id: &str) -> Result<PlaylistPage> {
    let panel = answer.at(PANEL);
    // YouTube says nothing of why, only leaves it out.
    let title = panel
        .string("title")
        .ok_or_else(|| Error::Unavailable("The playlist does not exist.".into()))?;
    let list = list(panel);
    let first = list.items.first().map(Item::id);
    Ok(PlaylistPage {
        playlist: Playlist {
            id: id.to_owned(),
            title,
            thumbnail: first.map(|id| format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg")),
            mix: true,
            ..Playlist::default()
        },
        list,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::youtube::tests::read as recorded;

    #[test]
    fn a_mix_goes_on_from_its_last_video() {
        let page = read(&recorded("mix"), "RDdQw4w9WgXcQ").unwrap();
        assert_eq!(page.playlist.title, "Mix - Example video 1");
        assert!(page.playlist.mix && page.playlist.channel.is_none());
        assert_eq!(page.list.items.len(), 3);
        let Item::Video(first) = &page.list.items[0] else {
            panic!()
        };
        assert_eq!(first.channel.as_deref(), Some("Example channel 1"));
        assert!(first.channel_id.is_some() && first.seconds.is_some());

        let next: Value = serde_json::from_str(&page.list.next.unwrap()).unwrap();
        assert_eq!(next["videoId"], page.list.items[2].id());
        assert_eq!(next["playlistId"], "RDdQw4w9WgXcQ");
        assert_eq!(next["playlistIndex"], 24);
    }

    #[test]
    fn a_mix_that_is_not_there_is_unavailable() {
        assert!(matches!(
            read(&json!({"contents": {}}), "RD"),
            Err(Error::Unavailable(_))
        ));
        assert_eq!(list(&Value::Null), Page::default());
    }

    #[test]
    #[ignore = "asks YouTube"]
    fn youtube_still_has_mixes() {
        let youtube = YouTube::new(crate::Http::default(), "US");
        let page = youtube.playlist("RDdQw4w9WgXcQ").unwrap();
        assert!(page.playlist.mix && page.list.items.len() > 10);
        let more = youtube.after(&page.list.next.unwrap()).unwrap();
        let known: Vec<&str> = page.list.items.iter().map(Item::id).collect();
        assert!(more.items.iter().any(|item| !known.contains(&item.id())));
    }
}
