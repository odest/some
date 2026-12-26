use serde_json::{Value, json};

use super::{Storyboard, YouTube};
use crate::hls::Tracks;
use crate::innertube::{Client, VISIONOS_AGENT};
use crate::json::Json;
use crate::{Error, Result, numbers};

/// A video or live stream as the player needs it.
#[derive(Clone, Debug, PartialEq)]
pub struct Stream {
    pub id: String,
    pub title: String,
    pub channel: Option<String>,
    pub channel_id: Option<String>,
    pub live: bool,
    /// Its length, or `None` for live streams
    pub seconds: Option<u64>,
    /// Frames to preview the seek bar with; live streams have none.
    pub storyboard: Option<Storyboard>,
    /// The address of the HLS list that names its tracks
    pub list: String,
    /// The qualities and sound tracks to choose from
    pub tracks: Tracks,
}

/// What is around a video: what its page says and its chapters.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Details {
    pub channel: Option<String>,
    pub channel_id: Option<String>,
    pub avatar: Option<String>,
    pub subscribers: Option<u64>,
    /// Views, or for live streams the number of people watching
    pub views: Option<u64>,
    /// When it was uploaded, in seconds since 1970, as near as YouTube's "2 days ago" tells
    pub published: Option<i64>,
    /// In order; empty if its uploader named none
    pub chapters: Vec<Chapter>,
}

/// A part of a video its uploader named.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chapter {
    pub title: String,
    /// Where it starts, in seconds
    pub start: u64,
    /// A frame from it
    pub thumbnail: Option<String>,
}

impl YouTube {
    /// What to send as `User-Agent` when fetching what a [`Stream`] names.
    pub const STREAM_AGENT: &str = VISIONOS_AGENT;

    /// The video or live stream `id`, ready to play.
    pub fn stream(&self, id: &str) -> Result<Stream> {
        let stream = self.stream_without_tracks(id)?;
        let list = self
            .0
            .http
            .text(&stream.list, &[("User-Agent", VISIONOS_AGENT)])?;
        let tracks = Tracks::read(&list);
        if tracks.qualities.is_empty() {
            return Err(Error::unreadable("no quality to play"));
        }
        Ok(Stream { tracks, ..stream })
    }

    /// As [`Self::stream`], for a player that reads the list of tracks itself, which saves a
    /// request.
    pub fn stream_without_tracks(&self, id: &str) -> Result<Stream> {
        match self.player(id) {
            // YouTube may have stopped trusting the visitor. A new one costs a request once.
            Err(error @ (Error::Unavailable(_) | Error::Refused(_))) => {
                log::info!("asking for {id} again as another visitor: {error}");
                self.0.forget_visitor();
                self.player(id)
            }
            answer => answer,
        }
    }

    fn player(&self, id: &str) -> Result<Stream> {
        let fields = json!({"videoId": id, "contentCheckOk": true, "racyCheckOk": true});
        player(&self.0.ask_as_visitor(Client::VisionOs, "player", fields)?)
    }

    /// What is around the video `id`. It takes longer than [`Self::stream`], and playing doesn't
    /// need it.
    pub fn details(&self, id: &str) -> Result<Details> {
        let answer = self
            .0
            .ask(Client::Web, "en", "next", json!({"videoId": id}))?;
        details(&answer)
    }
}

fn player(answer: &Value) -> Result<Stream> {
    let status = answer.at("playabilityStatus");
    if status.at("status").as_str() != Some("OK") {
        let reason = status
            .words("reason")
            .or_else(|| status.string("messages.0"))
            .or_else(|| status.string("status"));
        let reason = reason.unwrap_or_default();
        // Videos for adults ask to sign in, too, but always do.
        return Err(if reason.contains("not a bot") {
            Error::Refused(reason)
        } else {
            Error::Unavailable(reason)
        });
    }
    let about = answer.at("videoDetails");
    let live = about.at("isLive").as_bool() == Some(true);
    Ok(Stream {
        id: about
            .string("videoId")
            .ok_or_else(|| Error::unreadable("no video ID"))?,
        title: about.string("title").unwrap_or_default(),
        channel: about.string("author"),
        channel_id: about.string("channelId"),
        live,
        seconds: about
            .string("lengthSeconds")
            .and_then(|text| text.parse().ok())
            .filter(|seconds| !live && *seconds > 0),
        storyboard: answer
            .string("storyboards.playerStoryboardSpecRenderer.spec")
            .and_then(|spec| Storyboard::read(&spec)),
        list: answer
            .string("streamingData.hlsManifestUrl")
            .ok_or_else(|| Error::unreadable("no HLS address"))?,
        tracks: Tracks::default(),
    })
}

fn details(answer: &Value) -> Result<Details> {
    let contents = answer.list("contents.twoColumnWatchNextResults.results.results.contents");
    let part = |name: &str| {
        contents
            .iter()
            .map(|part| part.at(name))
            .find(|part| !part.is_null())
    };
    let main =
        part("videoPrimaryInfoRenderer").ok_or_else(|| Error::unreadable("no video details"))?;
    let owner = part("videoSecondaryInfoRenderer")
        .unwrap_or(&Value::Null)
        .at("owner.videoOwnerRenderer");

    // Chapters YouTube guessed itself are in a panel of another name, and aren't used.
    let panel = answer
        .list("engagementPanels")
        .iter()
        .map(|panel| panel.at("engagementPanelSectionListRenderer"))
        .find(|panel| {
            panel.at("panelIdentifier").as_str()
                == Some("engagement-panel-macro-markers-description-chapters")
        });
    let mut chapters: Vec<Chapter> = panel
        .map_or(&[][..], |panel| {
            panel.list("content.macroMarkersListRenderer.contents")
        })
        .iter()
        .filter_map(|item| {
            let item = item.at("macroMarkersListItemRenderer");
            Some(Chapter {
                title: item.words("title")?,
                start: item.at("onTap.watchEndpoint.startTimeSeconds").as_u64()?,
                thumbnail: item.picture("thumbnail.thumbnails").map(|image| image.url),
            })
        })
        .collect();
    chapters.sort_by_key(|chapter| chapter.start);
    chapters.dedup_by_key(|chapter| chapter.start);

    Ok(Details {
        channel: owner.words("title"),
        channel_id: owner.string("title.runs.0.navigationEndpoint.browseEndpoint.browseId"),
        avatar: owner.picture("thumbnail.thumbnails").map(|image| image.url),
        subscribers: owner
            .words("subscriberCountText")
            .and_then(|text| numbers::count(&text)),
        views: main
            .words("viewCount.videoViewCountRenderer.viewCount")
            .and_then(|text| numbers::count(&text)),
        published: main
            .words("relativeDateText")
            .and_then(|text| numbers::published(&text, numbers::now())),
        chapters,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::youtube::tests::read;

    #[test]
    fn a_video_is_read_from_the_players_answer() {
        let stream = player(&read("player")).unwrap();
        assert_eq!(stream.id, "aqz-KE-bpKQ");
        assert!(stream.title.starts_with("Big Buck Bunny 60fps 4K"));
        assert_eq!(stream.channel.as_deref(), Some("Blender"));
        assert_eq!((stream.live, stream.seconds), (false, Some(635)));
        assert_eq!(stream.storyboard.unwrap().pages.len(), 6);
        assert!(stream.list.starts_with("https://"));
    }

    #[test]
    fn a_live_stream_has_no_length_and_no_storyboard() {
        let stream = player(&read("player_live")).unwrap();
        assert!(stream.live);
        assert_eq!((stream.seconds, stream.storyboard), (None, None));
    }

    #[test]
    fn a_video_that_is_gone_gives_youtubes_reason() {
        let answer = json!({"playabilityStatus": {"status": "ERROR", "reason": "This video is unavailable"}});
        assert_eq!(
            player(&answer),
            Err(Error::Unavailable("This video is unavailable".into()))
        );
    }

    #[test]
    fn being_taken_for_a_bot_says_nothing_of_the_video() {
        let answer = |reason: &str| json!({"playabilityStatus": {"status": "LOGIN_REQUIRED", "reason": reason}});
        let bot = "Sign in to confirm you\u{2019}re not a bot";
        assert_eq!(player(&answer(bot)), Err(Error::Refused(bot.into())));
        let age = "Sign in to confirm your age";
        assert_eq!(player(&answer(age)), Err(Error::Unavailable(age.into())));
    }

    #[test]
    fn details_and_chapters_are_read() {
        let details = details(&read("next")).unwrap();
        assert_eq!(details.channel.as_deref(), Some("Blender Guru"));
        assert!(details.subscribers.unwrap() > 1_000_000 && details.views.unwrap() > 1_000_000);
        assert!(
            details.published.is_some() && details.avatar.is_some() && details.channel_id.is_some()
        );
        assert!(details.chapters.len() > 3);
        assert_eq!(details.chapters[0].start, 0);
        assert!(
            details
                .chapters
                .is_sorted_by(|one, next| one.start < next.start)
        );
        assert!(
            details
                .chapters
                .iter()
                .all(|chapter| chapter.thumbnail.is_some())
        );
    }

    #[test]
    #[ignore = "asks YouTube"]
    fn youtube_still_answers_the_player_this_way() {
        let youtube = YouTube::new(crate::Http::default(), "US");
        let stream = youtube.stream("aqz-KE-bpKQ").unwrap();
        assert!(stream.tracks.at_most(1080).unwrap().lines() == 1080);
        assert!(stream.storyboard.is_some());
        // The addresses it names answer, too.
        let (picture, sound) = stream
            .tracks
            .urls(stream.tracks.at_most(360).unwrap(), None);
        for url in [picture, sound.unwrap()] {
            let list = youtube
                .0
                .http
                .text(&url, &[("User-Agent", YouTube::STREAM_AGENT)])
                .unwrap();
            assert!(list.contains("#EXTINF"));
        }
        assert!(
            youtube
                .stream("rFZHOHl-L8A")
                .is_ok_and(|stream| stream.live)
        );
        assert!(matches!(
            youtube.stream("aaaaaaaaaaa"),
            Err(Error::Unavailable(_))
        ));
        assert!(!youtube.details("nIoXOplUvAw").unwrap().chapters.is_empty());
    }
}
