use serde_json::{Value, json};

use super::{Item, Playlist, YouTube, channel, items, mix};
use crate::innertube::Client;
use crate::json::Json;
use crate::{Error, Page, Result, numbers};

/// A playlist's page with the start of its videos.
#[derive(Clone, Debug, PartialEq)]
pub struct PlaylistPage {
    pub playlist: Playlist,
    pub list: Page<Item>,
}

impl YouTube {
    /// The playlist, podcast, or mix `id`.
    pub fn playlist(&self, id: &str) -> Result<PlaylistPage> {
        if mix::is_mix(id) {
            return self.mix(id);
        }
        let page = json!({"browseId": format!("VL{id}")});
        read(&self.0.ask(Client::Web, "en", "browse", page)?, id)
    }
}

fn read(answer: &Value, id: &str) -> Result<PlaylistPage> {
    let header = answer.at("header.pageHeaderRenderer.content.pageHeaderViewModel");
    let Some(title) = answer
        .string("metadata.playlistMetadataRenderer.title")
        .or_else(|| header.words("title.dynamicTextViewModel.text"))
    else {
        return Err(match answer.words("alerts.0.alertRenderer.text") {
            Some(reason) => Error::Unavailable(reason),
            None => Error::unreadable("no playlist"),
        });
    };
    let parts: Vec<&Value> = header
        .list("metadata.contentMetadataViewModel.metadataRows")
        .iter()
        .flat_map(|row| row.list("metadataParts"))
        .collect();
    let owner = parts
        .iter()
        .map(|part| part.at("avatarStack.avatarStackViewModel"))
        .find(|owner| owner.has("text"));
    // "by Blender"
    let name = owner.and_then(|owner| owner.words("text"));
    let name = name.map(|name| name.strip_prefix("by ").unwrap_or(&name).to_owned());
    let side = answer.at("sidebar.playlistSidebarRenderer.items.0.playlistSidebarPrimaryInfoRenderer.thumbnailRenderer");
    let image = [
        "playlistCustomThumbnailRenderer",
        "playlistVideoThumbnailRenderer",
    ]
    .into_iter()
    .find_map(|kind| side.picture_from(&format!("{kind}.thumbnail.thumbnails"), items::COVER))
    .or_else(|| {
        let path = "microformat.microformatDataRenderer.thumbnail.thumbnails";
        answer.picture_from(path, items::COVER)
    });
    // What the page has under them are other playlists.
    let videos = channel::open_tab(answer).map_or(&[][..], |tab| {
        tab.list("sectionListRenderer.contents.0.itemSectionRenderer.contents")
    });
    Ok(PlaylistPage {
        playlist: Playlist {
            id: id.to_owned(),
            title,
            square: image.as_ref().is_some_and(|image| image.is_square()),
            thumbnail: image.map(|image| image.url),
            channel: name,
            channel_id: owner.and_then(items::linked_channel),
            avatar: owner
                .and_then(|owner| owner.picture("avatars.0.avatarViewModel.image.sources"))
                .map(|image| image.url),
            videos: parts
                .iter()
                .filter_map(|part| part.words("text"))
                .find(|text| ["video", "episode"].iter().any(|word| text.contains(word)))
                .and_then(|text| numbers::count(&text)),
            mix: false,
        },
        list: items::page(videos),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::youtube::tests::read as answer;

    #[test]
    fn a_playlist_is_read_with_its_videos() {
        let id = "PL8dPuuaLjXtMwmepBjTSG593eG7ObzO7s";
        let PlaylistPage { playlist, list } = read(&answer("playlist"), id).unwrap();
        assert_eq!(
            (playlist.id.as_str(), playlist.title.as_str()),
            (id, "US History")
        );
        assert_eq!(playlist.channel.as_deref(), Some("CrashCourse"));
        assert_eq!(
            playlist.channel_id.as_deref(),
            Some("UCX6b17PVsYBQ0ip5gyeme-Q")
        );
        assert!(playlist.avatar.is_some() && playlist.thumbnail.is_some());
        assert_eq!((playlist.videos, playlist.square), (Some(49), false));
        assert_eq!(list.items.len(), 3);
        // More follows on the page, but none of it is of the playlist.
        assert_eq!(list.next, None);
        let Item::Video(video) = &list.items[0] else {
            panic!("not a video")
        };
        assert_eq!(video.channel.as_deref(), Some("CrashCourse"));
        assert!(video.seconds.is_some() && video.views.is_some());
    }

    #[test]
    #[ignore = "asks YouTube"]
    fn youtube_still_lays_playlists_out_this_way() {
        let youtube = YouTube::new(crate::Http::default(), "US");
        // More than a hundred videos.
        let id = "PL55713C70BA91BD6E";
        let page = youtube.playlist(id).unwrap();
        assert!(page.playlist.videos.unwrap() > 100, "{:?}", page.playlist);
        assert!(page.list.items.len() > 50, "{}", page.list.items.len());
        let more = youtube.after(page.list.next.as_deref().unwrap()).unwrap();
        let known = &page.list.items;
        assert!(more.items.iter().any(|item| !known.contains(item)));
    }
}
