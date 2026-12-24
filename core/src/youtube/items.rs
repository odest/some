//! Reads the items YouTube puts in its lists. Which fields hold what follows NewPipe Extractor
//! (GPL-3.0-or-later): https://github.com/TeamNewPipe/NewPipeExtractor

use serde_json::Value;

use super::{Channel, Item, Playlist, Video, mix};
use crate::json::{Image, Json};
use crate::{Page, numbers};

/// The items of `list`, with the ones YouTube wraps taken out of their wrapping, and what to ask for
/// the rest with. What it can't read, such as an ad or a premiere yet to start, is left out.
pub(super) fn page(list: &[Value]) -> Page<Item> {
    let now = numbers::now();
    let mut page = Page {
        items: Vec::new(),
        next: None,
    };
    for value in list {
        read(value, now, &mut page);
    }
    page
}

fn read(value: &Value, now: i64, page: &mut Page<Item>) {
    let Some((kind, body)) = value.as_object().and_then(|object| object.iter().next()) else {
        return;
    };
    let item = match kind.as_str() {
        "videoRenderer"
        | "gridVideoRenderer"
        | "playlistVideoRenderer"
        | "playlistPanelVideoRenderer"
        | "compactVideoRenderer" => video(body, now).map(Item::Video),
        "channelRenderer" | "gridChannelRenderer" => channel(body).map(Item::Channel),
        "playlistRenderer" => playlist(body).map(Item::Playlist),
        "lockupViewModel" => lockup(body, now),
        "shortsLockupViewModel" => short(body).map(Item::Video),
        "richItemRenderer" => return read(body.at("content"), now, page),
        "itemSectionRenderer" => {
            return body
                .list("contents")
                .iter()
                .for_each(|value| read(value, now, page));
        }
        // What a list of Shorts is in.
        "richGridRenderer" => {
            return body
                .list("contents")
                .iter()
                .for_each(|value| read(value, now, page));
        }
        "gridRenderer" => {
            return body
                .list("items")
                .iter()
                .for_each(|value| read(value, now, page));
        }
        "continuationItemRenderer" | "continuationItemViewModel" => {
            page.next = continuation(body);
            return;
        }
        _ => None,
    };
    page.items.extend(item);
}

/// The part of a list that an answer brings which only holds what follows.
pub(super) fn following(answer: &Value) -> Option<Page<Item>> {
    ["onResponseReceivedActions", "onResponseReceivedCommands"]
        .into_iter()
        .flat_map(|path| answer.list(path))
        .find_map(|action| {
            action
                .at("appendContinuationItemsAction.continuationItems")
                .as_array()
        })
        .map(|list| page(list))
}

/// What to ask for the next part of a list with.
fn continuation(body: &Value) -> Option<String> {
    let endpoint = body.at("continuationEndpoint");
    endpoint
        .string("continuationCommand.token")
        .or_else(|| {
            endpoint
                .list("commandExecutorCommand.commands")
                .iter()
                .find_map(|command| command.string("continuationCommand.token"))
        })
        .or_else(|| body.string("continuationCommand.innertubeCommand.continuationCommand.token"))
}

const CHANNEL_LINK: &str = "navigationEndpoint.browseEndpoint.browseId";

fn video(body: &Value, now: i64) -> Option<Video> {
    // A premiere yet to start.
    if body.has("upcomingEventData") {
        return None;
    }
    let badges = |path: &str, style: &str| {
        body.list(path)
            .iter()
            .any(|badge| badge.at("metadataBadgeRenderer.style").as_str() == Some(style))
    };
    let overlays = body.list("thumbnailOverlays");
    let live = badges("badges", "BADGE_STYLE_TYPE_LIVE_NOW")
        || overlays.iter().any(|overlay| {
            overlay
                .at("thumbnailOverlayTimeStatusRenderer.style")
                .as_str()
                == Some("LIVE")
        });
    let owner = ["longBylineText", "ownerText", "shortBylineText"]
        .into_iter()
        .find(|path| body.words(path).is_some());
    let length = body.words("lengthText").or_else(|| {
        overlays
            .iter()
            .find_map(|overlay| overlay.words("thumbnailOverlayTimeStatusRenderer.text"))
    });
    Some(Video {
        id: body.string("videoId")?,
        title: body.words("title").or_else(|| body.words("headline"))?,
        channel: owner.and_then(|path| body.words(path)),
        channel_id: owner
            .and_then(|path| body.string(&format!("{path}.runs.0.{CHANNEL_LINK}")))
            // The names of several channels lead to a list of them, and the picture to the first.
            .or_else(|| {
                let picture = "channelThumbnailSupportedRenderers.channelThumbnailWithLinkRenderer";
                body.string(&format!("{picture}.{CHANNEL_LINK}"))
            }),
        avatar: body
            .picture("channelThumbnailSupportedRenderers.channelThumbnailWithLinkRenderer.thumbnail.thumbnails")
            .or_else(|| body.picture("channelThumbnail.thumbnails"))
            .map(|image| image.url),
        thumbnail: body.picture("thumbnail.thumbnails").map(|image| image.url),
        live,
        seconds: length.filter(|_| !live).and_then(|text| numbers::length(&text)),
        views: body.words("viewCountText").and_then(|text| numbers::count(&text)),
        published: body.words("publishedTimeText").and_then(|text| numbers::published(&text, now)),
        ..Video::default()
    })
}

fn channel(body: &Value) -> Option<Channel> {
    // The count moved to the field for the number of videos when handles took its own.
    let subscribers = ["videoCountText", "subscriberCountText"]
        .into_iter()
        .filter_map(|path| body.words(path))
        .find(|text| text.contains("subscriber"));
    Some(Channel {
        id: body.string("channelId")?,
        name: body.words("title")?,
        avatar: body.picture("thumbnail.thumbnails").map(|image| image.url),
        subscribers: subscribers.and_then(|text| numbers::count(&text)),
        about: body
            .words("descriptionSnippet")
            .map(|text| text.split_whitespace().collect::<Vec<_>>().join(" ")),
        verified: body.list("ownerBadges").iter().any(|badge| {
            matches!(
                badge.at("metadataBadgeRenderer.style").as_str(),
                Some("BADGE_STYLE_TYPE_VERIFIED" | "BADGE_STYLE_TYPE_VERIFIED_ARTIST")
            )
        }),
    })
}

/// How high a playlist's own cover has to be. The largest take megabytes.
pub(super) const COVER: u32 = 480;

/// The form a channel's courses and releases still have.
fn playlist(body: &Value) -> Option<Playlist> {
    let image = [
        "playlistCustomThumbnailRenderer",
        "playlistVideoThumbnailRenderer",
    ]
    .into_iter()
    .find_map(|kind| {
        let path = format!("thumbnailRenderer.{kind}.thumbnail.thumbnails");
        body.picture_from(&path, COVER)
    })
    .or_else(|| body.picture("thumbnails.0.thumbnails"));
    // "Daft Punk · Album"
    let maker = body.at("shortBylineText.runs.0");
    let id = maker.string("navigationEndpoint.browseEndpoint.browseId");
    Some(Playlist {
        id: body.string("playlistId")?,
        title: body.words("title")?,
        square: image.as_ref().is_some_and(Image::is_square),
        thumbnail: image.map(|image| image.url),
        channel: maker.string("text").filter(|_| id.is_some()),
        channel_id: id,
        videos: body
            .words("videoCountText")
            .or_else(|| body.string("videoCount"))
            .and_then(|text| numbers::count(&text)),
        ..Playlist::default()
    })
}

/// A Short on a channel's page, which doesn't say when it came out or how long it is.
fn short(body: &Value) -> Option<Video> {
    let views = body
        .words("overlayMetadata.secondRow.metadataParts.0.text")
        .or_else(|| body.words("overlayMetadata.secondaryText"));
    Some(Video {
        id: body.string("onTap.innertubeCommand.reelWatchEndpoint.videoId")?,
        title: body.words("overlayMetadata.primaryText")?,
        thumbnail: body
            .picture("thumbnailViewModel.thumbnailViewModel.image.sources")
            .or_else(|| body.picture("thumbnail.sources"))
            .map(|image| image.url),
        views: views.and_then(|text| numbers::count(&text)),
        ..Video::default()
    })
}

/// The form YouTube is moving all its lists to, which holds its details as lines of words.
fn lockup(body: &Value, now: i64) -> Option<Item> {
    match body.at("contentType").as_str()? {
        "LOCKUP_CONTENT_TYPE_VIDEO" => video_lockup(body, now).map(Item::Video),
        "LOCKUP_CONTENT_TYPE_PLAYLIST"
        | "LOCKUP_CONTENT_TYPE_PODCAST"
        | "LOCKUP_CONTENT_TYPE_ALBUM" => playlist_lockup(body).map(Item::Playlist),
        _ => None,
    }
}

const TITLE: &str = "metadata.lockupMetadataViewModel.title";
const ROWS: &str =
    "metadata.lockupMetadataViewModel.metadata.contentMetadataViewModel.metadataRows";
const AVATAR: &str = "metadata.lockupMetadataViewModel.image.decoratedAvatarViewModel.avatar.avatarViewModel.image.sources";

/// The channel a part of a line links to.
pub(super) fn linked_channel(part: &Value) -> Option<String> {
    part.list("text.commandRuns").iter().find_map(|run| {
        run.string("onTap.innertubeCommand.browseEndpoint.browseId")
            .filter(|id| id.starts_with("UC"))
    })
}

fn video_lockup(body: &Value, now: i64) -> Option<Video> {
    let badges: Vec<&Value> = body
        .list("contentImage.thumbnailViewModel.overlays")
        .iter()
        .flat_map(|overlay| {
            let bottom = overlay.list("thumbnailBottomOverlayViewModel.badges");
            bottom
                .iter()
                .chain(overlay.list("thumbnailOverlayBadgeViewModel.thumbnailBadges"))
        })
        .map(|badge| badge.at("thumbnailBadgeViewModel"))
        .collect();
    let live = badges
        .iter()
        .any(|badge| badge.at("badgeStyle").as_str() == Some("THUMBNAIL_OVERLAY_BADGE_STYLE_LIVE"));

    let mut video = Video {
        id: body.string("contentId")?,
        title: body.words(TITLE)?,
        channel: None,
        channel_id: None,
        avatar: body.picture(AVATAR).map(|image| image.url),
        thumbnail: body
            .picture("contentImage.thumbnailViewModel.image.sources")
            .map(|image| image.url),
        live,
        seconds: badges
            .iter()
            .find_map(|badge| numbers::length(&badge.words("text")?))
            .filter(|_| !live),
        ..Video::default()
    };
    for (line, row) in body.list(ROWS).iter().enumerate() {
        for part in row.list("metadataParts") {
            let Some(text) = part.words("text") else {
                continue;
            };
            if text.starts_with("Premieres ") || text.starts_with("Scheduled for ") {
                return None;
            }
            if let Some(channel) = linked_channel(part) {
                video.channel_id.get_or_insert(channel);
                video.channel.get_or_insert(text);
            } else if ["view", "views", "watching"]
                .iter()
                .any(|word| text.ends_with(word))
            {
                video.views = numbers::count(&text);
            } else if let Some(published) = numbers::published(&text, now) {
                video.published = Some(published);
            } else if line == 0 {
                // Videos of more than one channel name them without a link to either.
                video.channel.get_or_insert(text);
            }
        }
    }
    Some(video)
}

fn playlist_lockup(body: &Value) -> Option<Playlist> {
    let id = body.string("contentId")?;
    let image = body
        .picture("contentImage.collectionThumbnailViewModel.primaryThumbnail.thumbnailViewModel.image.sources")
        .or_else(|| body.picture("contentImage.thumbnailViewModel.image.sources"));
    let overlays =
        "contentImage.collectionThumbnailViewModel.primaryThumbnail.thumbnailViewModel.overlays";
    let videos = body.list(overlays).iter().find_map(|overlay| {
        let badges = overlay.list("thumbnailOverlayBadgeViewModel.thumbnailBadges");
        // "17 videos", "1 episode", or "Mix".
        badges
            .iter()
            .find_map(|badge| numbers::count(&badge.words("thumbnailBadgeViewModel.text")?))
    });
    // A mix's maker is YouTube's own wording, such as "Mixes are playlists YouTube makes for you".
    let mix = mix::is_mix(&id);
    let maker = (!mix)
        .then(|| {
            let first = body.list(ROWS).first()?;
            first
                .list("metadataParts")
                .iter()
                .find_map(|part| Some((part.words("text")?, linked_channel(part)?)))
        })
        .flatten()
        // Lists of a channel's own playlists say this in place of its name.
        .filter(|(name, _)| name != "Playlist");
    let (channel, channel_id) = maker.unzip();
    Some(Playlist {
        id,
        title: body.words(TITLE)?,
        square: image.as_ref().is_some_and(Image::is_square),
        thumbnail: image.map(|image| image.url),
        channel,
        channel_id,
        videos,
        mix,
        ..Playlist::default()
    })
}
