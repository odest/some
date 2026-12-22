//! What plays after a song: the songs of an album or a playlist, or a radio, which is songs like it.

use serde_json::{Value, json};

use super::{Collection, Music, Song, rows};
use crate::json::Json;
use crate::{Error, Page, Result};

/// Where a button on YouTube Music starts playing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Watch {
    /// The song to start with
    pub song: Option<String>,
    /// The playlist whose songs play
    pub playlist: Option<String>,
    /// Anything else YouTube Music wants told, such as that it is a radio
    pub(super) params: Option<String>,
}

impl Watch {
    /// The radio of the song `id`: the playlist YouTube Music makes from it.
    pub fn radio(id: &str) -> Self {
        Self {
            song: Some(id.to_owned()),
            playlist: Some(format!("RDAMVM{id}")),
            params: Some(RADIO.into()),
        }
    }

    /// The songs of the playlist `id`, which an album has too.
    pub fn playlist(id: &str) -> Self {
        Self {
            playlist: Some(id.to_owned()),
            ..Self::default()
        }
    }
}

const RADIO: &str = "wAEB";

impl Music {
    /// What plays when `watch` is started, or what follows `after` in it.
    pub fn queue(&self, watch: &Watch, after: Option<&str>) -> Result<Page<Song>> {
        let Some(after) = after else {
            let answer = self.ask(
                "next",
                json!({
                    "videoId": watch.song,
                    "playlistId": watch.playlist,
                    "params": watch.params,
                }),
            )?;
            let panel = panel(&answer).ok_or_else(|| Error::unreadable("no queue"))?;
            return Ok(page(panel));
        };
        let answer = self.ask(
            "next",
            json!({"playlistId": watch.playlist, "params": RADIO, "continuation": after}),
        )?;
        let panel = answer.at("continuationContents.playlistPanelContinuation");
        if panel.is_null() {
            return Err(Error::unreadable("no more of the queue"));
        }
        Ok(page(panel))
    }

    /// The songs of `collection`, or what follows `after` among them.
    pub fn songs(&self, collection: &Collection, after: Option<&str>) -> Result<Page<Song>> {
        let mut page = self.queue(&Watch::playlist(&collection.id), after)?;
        if collection.is_album() {
            for song in &mut page.items {
                file_under(song, collection);
            }
        }
        Ok(page)
    }

    /// The song or the music video `id`, as a song.
    pub fn song(&self, id: &str) -> Result<Song> {
        own(&self.versions(id)?, id).ok_or_else(|| Error::unreadable("no such song"))
    }

    /// The ID of the video of the song `id`: the song itself if it is a video, or its music video,
    /// which not every song has.
    pub fn video_of(&self, id: &str) -> Result<Option<String>> {
        Ok(video_of(&self.versions(id)?, id))
    }

    /// The queue of the song `id` by itself, which names its music video too.
    fn versions(&self, id: &str) -> Result<Value> {
        self.ask("next", json!({"videoId": id}))
    }
}

/// Some albums list a song's music video in its place, which names no album and shows a frame of the
/// video.
fn file_under(song: &mut Song, album: &Collection) {
    if song.album.is_none() {
        song.album = Some(album.title.clone());
        if album.cover.is_some() {
            song.cover.clone_from(&album.cover);
        }
    }
}

fn panel(answer: &Value) -> Option<&Value> {
    let tabs = "contents.singleColumnMusicWatchNextResultsRenderer.tabbedRenderer.watchNextTabbedResultsRenderer.tabs";
    answer
        .list(tabs)
        .iter()
        .map(|tab| tab.at("tabRenderer.content.musicQueueRenderer.content.playlistPanelRenderer"))
        // A playlist that is gone has an empty one.
        .find(|panel| panel.has("contents"))
}

/// The versions of an entry: the one it shows, then what it is paired with, which is a song's music
/// video or a music video's song.
fn versions(entry: &Value) -> Vec<&Value> {
    const PLAIN: &str = "playlistPanelVideoRenderer";
    let pair = entry.at("playlistPanelVideoWrapperRenderer");
    let others = pair.list("counterpart").iter();
    [entry.at(PLAIN), pair.at("primaryRenderer").at(PLAIN)]
        .into_iter()
        .chain(others.map(|other| other.at("counterpartRenderer").at(PLAIN)))
        .filter(|version| !version.is_null())
        .collect()
}

fn is_song(version: &Value) -> bool {
    rows::is_song(version.at("navigationEndpoint.watchEndpoint"))
}

fn page(panel: &Value) -> Page<Song> {
    let song = |entry: &Value| {
        let versions = versions(entry);
        // Only the song names its album and shows the album's cover.
        let best = versions
            .iter()
            .find(|version| is_song(version))
            .or(versions.first())?;
        rows::queued(best)
    };
    let next = panel.list("continuations").iter().find_map(|next| {
        next.string("nextRadioContinuationData.continuation")
            .or_else(|| next.string("nextContinuationData.continuation"))
    });
    Page {
        items: panel.list("contents").iter().filter_map(song).collect(),
        next,
    }
}

/// The entry of the song `id` in its own queue.
fn entry<'a>(answer: &'a Value, id: &str) -> Vec<&'a Value> {
    let entries = panel(answer).map_or(&[] as &[Value], |panel| panel.list("contents"));
    entries
        .iter()
        .map(versions)
        .find(|versions| versions.iter().any(|version| is(version, id)))
        .unwrap_or_default()
}

fn is(version: &Value, id: &str) -> bool {
    version.at("videoId").as_str() == Some(id)
}

/// A music video takes the album and the cover of the song it is paired with.
fn own(answer: &Value, id: &str) -> Option<Song> {
    let versions = entry(answer, id);
    let mut song = rows::queued(versions.iter().find(|version| is(version, id))?)?;
    if song.album.is_none() {
        let paired = versions.iter().find(|version| is_song(version));
        if let Some(paired) = paired.and_then(|version| rows::queued(version))
            && paired.album.is_some()
        {
            song.album = paired.album;
            song.cover = paired.cover;
        }
    }
    Some(song)
}

fn video_of(answer: &Value, id: &str) -> Option<String> {
    let versions = entry(answer, id);
    let asked = versions.iter().find(|version| is(version, id))?;
    if !is_song(asked) {
        return Some(id.to_owned());
    }
    versions
        .iter()
        .find(|version| !is_song(version))?
        .string("videoId")
}

#[cfg(test)]
mod tests {
    use super::super::{names, tests::read};
    use super::*;

    #[test]
    fn a_radio_goes_on_page_after_page() {
        let first = page(panel(&read("music_radio")).unwrap());
        let ids: Vec<&str> = first.items.iter().map(|song| song.id.as_str()).collect();
        assert_eq!(ids, ["khnokW3Mw24", "4D7u5KF7SP8", "7bBjiHl6mIQ"]);
        assert!(first.next.is_some());
        let song = &first.items[1];
        assert_eq!(
            names(&song.artists),
            "Daft Punk, Pharrell Williams, Nile Rodgers"
        );
        assert_eq!(song.album.as_deref(), Some("Random Access Memories"));
        assert_eq!(song.seconds, Some(370));

        let more = read("music_radio_more");
        let more = page(more.at("continuationContents.playlistPanelContinuation"));
        assert_eq!(more.items.len(), 2);
        assert!(more.next.is_some());
        // A music video says how often it was seen where a song names its album.
        assert_eq!(more.items[0].album, None);
        assert_eq!(names(&more.items[0].artists), "The Neighbourhood");
    }

    #[test]
    fn an_albums_songs_are_filed_under_it() {
        let mut songs = page(panel(&read("music_album")).unwrap());
        // The last entry isn't a song.
        assert_eq!(songs.items.len(), 2);
        assert_eq!(songs.next, None);
        let album = Collection {
            id: "OLAK5uy_kNhM2yaBTOVwrcZJepB1C9P3-n5_Sfy5c".into(),
            title: "Random Access Memories".into(),
            details: None,
            cover: Some("cover".into()),
            artists: Vec::new(),
        };
        let song = &mut songs.items[0];
        assert_eq!(song.album, None);
        file_under(song, &album);
        assert_eq!(song.album.as_deref(), Some("Random Access Memories"));
        assert_eq!(song.cover.as_deref(), Some("cover"));
    }

    #[test]
    fn a_song_and_its_music_video_are_told_apart() {
        let version = |id: &str, kind: &str, byline: Value| {
            json!({"playlistPanelVideoRenderer": {
                "videoId": id,
                "title": {"runs": [{"text": "Song"}]},
                "longBylineText": {"runs": byline},
                "thumbnail": {"thumbnails": [{"url": format!("https://{id}"), "width": 1, "height": 1}]},
                "navigationEndpoint": {"watchEndpoint": {
                    "watchEndpointMusicSupportedConfigs": {
                        "watchEndpointMusicConfig": {"musicVideoType": kind},
                    },
                }},
            }})
        };
        let album = json!([
            {"text": "Someone"},
            {"text": " • "},
            {"text": "Album", "navigationEndpoint": {"browseEndpoint": {
                "browseEndpointContextSupportedConfigs": {
                    "browseEndpointContextMusicConfig": {"pageType": "MUSIC_PAGE_TYPE_ALBUM"},
                },
            }}},
        ]);
        let song = version("song", "MUSIC_VIDEO_TYPE_ATV", album);
        let video = version(
            "video",
            "MUSIC_VIDEO_TYPE_OMV",
            json!([{"text": "Someone"}, {"text": " • "}, {"text": "1M views"}]),
        );
        let queue = |entry: Value| {
            json!({"contents": {"singleColumnMusicWatchNextResultsRenderer": {
                "tabbedRenderer": {"watchNextTabbedResultsRenderer": {"tabs": [
                    {"tabRenderer": {"content": {"musicQueueRenderer": {"content": {
                        "playlistPanelRenderer": {"contents": [entry]},
                    }}}}},
                ]}},
            }}})
        };
        let pair = queue(json!({"playlistPanelVideoWrapperRenderer": {
            "primaryRenderer": video,
            "counterpart": [{"counterpartRenderer": song}],
        }}));
        let own_video = own(&pair, "video").unwrap();
        assert_eq!(own_video.id, "video");
        assert_eq!(own_video.album.as_deref(), Some("Album"));
        assert_eq!(own_video.cover.as_deref(), Some("https://song"));
        assert_eq!(video_of(&pair, "song").as_deref(), Some("video"));
        assert_eq!(video_of(&pair, "video").as_deref(), Some("video"));
        assert_eq!(page(panel(&pair).unwrap()).items[0].id, "song");
        assert_eq!(video_of(&queue(song), "song"), None);
    }

    #[test]
    #[ignore = "asks YouTube Music"]
    fn youtube_music_still_answers_queues_this_way() {
        let music = Music::new(crate::Http::default(), "TR").speaking("tr");
        let song = music.song("khnokW3Mw24").unwrap();
        assert_eq!(song.album.as_deref(), Some("Random Access Memories"));
        let radio = Watch::radio(&song.id);
        let first = music.queue(&radio, None).unwrap();
        assert!(first.items.len() > 10);
        let more = music.queue(&radio, first.next.as_deref()).unwrap();
        assert!(more.items.len() > 10);
        assert!(more.next.is_some());
        let gone = Watch::playlist("OLAK5uy_kunInnOpcKECWIBQGB0Qj6ZququDvfckg");
        assert!(music.queue(&gone, None).is_err());
    }
}
