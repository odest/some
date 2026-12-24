//! Reads the rows and cards of YouTube Music. Their second line is a byline, such as
//! "Song • Daft Punk • Discovery • 3:45", whose parts are told apart by the pages they lead to.

use serde_json::Value;

use super::{Artist, Clip, Collection, Item, Link, Song};
use crate::json::Json;
use crate::numbers;
use crate::youtube::{Playlist, Video};

const DOT: &str = " • ";
/// A song uploaded as sound with a still cover, which has no video of its own.
const SOUND_ONLY: &str = "MUSIC_VIDEO_TYPE_ATV";

/// The page a run or a row leads to, such as "ALBUM".
fn page_type(value: &Value) -> Option<&str> {
    value
        .at("navigationEndpoint.browseEndpoint.browseEndpointContextSupportedConfigs.browseEndpointContextMusicConfig.pageType")
        .as_str()?
        .strip_prefix("MUSIC_PAGE_TYPE_")
}

fn browse_id(value: &Value) -> Option<String> {
    value.string("navigationEndpoint.browseEndpoint.browseId")
}

fn is_artist(run: &Value) -> bool {
    matches!(page_type(run), Some("ARTIST" | "USER_CHANNEL"))
}

/// Whether a watch endpoint plays a song rather than a video.
pub(super) fn is_song(watch: &Value) -> bool {
    watch
        .at("watchEndpointMusicSupportedConfigs.watchEndpointMusicConfig.musicVideoType")
        .as_str()
        == Some(SOUND_ONLY)
}

/// The line under a title, in the parts its dots make.
#[derive(Clone)]
pub(super) struct Byline<'a>(Vec<&'a [Value]>);

fn words(part: &[Value]) -> String {
    part.iter()
        .filter_map(|run| run.at("text").as_str())
        .collect()
}

impl<'a> Byline<'a> {
    pub fn read(runs: &'a [Value]) -> Self {
        let mut parts: Vec<&[Value]> = runs
            .split(|run| run.at("text").as_str() == Some(DOT))
            .collect();
        parts.retain(|part| !words(part).trim().is_empty());
        Self(parts)
    }

    /// Its first part, which says what something is where every kind is listed.
    pub fn kind(&self) -> Option<String> {
        self.0.first().map(|part| words(part))
    }

    /// Without its first part.
    pub fn without_kind(mut self) -> Self {
        if !self.0.is_empty() {
            self.0.remove(0);
        }
        self
    }

    pub fn words(&self) -> Option<String> {
        let parts: Vec<String> = self.0.iter().map(|part| words(part)).collect();
        Some(parts.join(DOT)).filter(|line| !line.is_empty())
    }

    /// Those named by the part that leads to an artist's page, or by the first part if none does:
    /// artists without a page aren't links.
    pub fn artists(&self) -> Vec<Link> {
        if let Some(part) = self.0.iter().find(|part| part.iter().any(is_artist)) {
            // What is between two names, such as ", " or " & ", touches them with a space.
            let is_name = |run: &&Value| {
                let text = run.at("text").as_str().unwrap_or_default();
                is_artist(run) || !(text.trim().is_empty() || text != text.trim())
            };
            let link = |run: &Value| {
                Some(Link {
                    id: browse_id(run).filter(|_| is_artist(run)),
                    name: run.string("text")?.trim().to_owned(),
                })
            };
            return part.iter().filter(is_name).filter_map(link).collect();
        }
        let first = self.0.first().map(|part| words(part));
        // Some bylines hold nothing but a length.
        first
            .filter(|text| numbers::length(text).is_none())
            .map(|name| Link { id: None, name })
            .into_iter()
            .collect()
    }

    fn album(&self) -> Option<String> {
        self.0
            .iter()
            .flat_map(|part| part.iter())
            .find(|run| page_type(run) == Some("ALBUM"))?
            .string("text")
    }

    fn seconds(&self) -> Option<u64> {
        self.0
            .iter()
            .rev()
            .find_map(|part| numbers::length(&words(part)))
    }
}

/// The largest of a row's pictures.
pub(super) fn picture(value: &Value) -> Option<String> {
    Some(
        value
            .picture("musicThumbnailRenderer.thumbnail.thumbnails")?
            .url,
    )
}

/// What a row or a card starts when its cover's play button is pressed.
fn play_button(value: &Value) -> &Value {
    value.at(
        "musicItemThumbnailOverlayRenderer.content.musicPlayButtonRenderer.playNavigationEndpoint",
    )
}

/// The lines of a row, the title first.
fn columns(row: &Value) -> Vec<Byline<'_>> {
    let runs = "musicResponsiveListItemFlexColumnRenderer.text.runs";
    row.list("flexColumns")
        .iter()
        .map(|column| Byline::read(column.list(runs)))
        .collect()
}

/// A song's row. `kind_first` says whether its byline starts with what it is.
pub(super) fn song(row: &Value, kind_first: bool) -> Option<Song> {
    let title = "flexColumns.0.musicResponsiveListItemFlexColumnRenderer.text.runs.0";
    let mut columns = columns(row);
    if kind_first && columns.len() > 1 {
        columns[1] = columns[1].clone().without_kind();
    }
    let fixed = row.list("fixedColumns").iter().find_map(|column| {
        numbers::length(&column.words("musicResponsiveListItemFixedColumnRenderer.text")?)
    });
    Some(Song {
        id: row
            .string("playlistItemData.videoId")
            .or_else(|| row.string(&format!("{title}.navigationEndpoint.watchEndpoint.videoId")))?,
        title: row.string(&format!("{title}.text"))?,
        artists: columns.get(1).map(Byline::artists).unwrap_or_default(),
        // In a line of its own among an artist's songs.
        album: columns.iter().find_map(Byline::album),
        cover: picture(row.at("thumbnail")),
        seconds: fixed.or_else(|| columns.iter().skip(1).find_map(Byline::seconds)),
        file: None,
    })
}

/// A video, by its `id` and what its `byline` says: who made it, how often it was seen, and how long
/// it is, or for an episode, when it came out and in which podcast.
fn clip(id: String, title: String, byline: &Byline, thumbnail: Option<String>) -> Clip {
    let is_podcast = |run: &Value| page_type(run) == Some("PODCAST_SHOW_DETAIL_PAGE");
    let by = byline
        .0
        .iter()
        .position(|part| part.iter().any(|run| is_artist(run) || is_podcast(run)));
    let by = by.or((byline.0.len() > 1).then_some(0));
    let said = |at: usize| words(byline.0[at]);
    let channel_id = by.and_then(|at| {
        // An artist's page isn't the channel the video is on.
        let run = byline.0[at]
            .iter()
            .find(|run| page_type(run) == Some("USER_CHANNEL"))?;
        browse_id(run)
    });
    let about: Vec<String> = (0..byline.0.len())
        .filter(|at| Some(*at) != by)
        .map(said)
        .filter(|text| numbers::length(text).is_none())
        .collect();
    Clip {
        video: Video {
            id,
            title,
            channel: by.map(said).map(|name| name.trim().to_owned()),
            channel_id,
            thumbnail,
            seconds: byline.seconds(),
            remark: Some(about.join(DOT)).filter(|about| !about.is_empty()),
            ..Video::default()
        },
        details: byline.words(),
        artists: linked(byline),
    }
}

/// What a row of a search is, told by the page it leads to, or for what plays, by its play button.
/// Rows with anything else, such as someone's profile, are left out.
pub(super) fn found(row: &Value, kind_first: bool) -> Option<Item> {
    let page = page_type(row);
    let columns = columns(row);
    let title = columns.first()?.words()?;
    let whole = columns.get(1).cloned().unwrap_or(Byline(Vec::new()));
    // An artist's line starts with its kind even in a list of artists.
    let byline = if kind_first || page == Some("ARTIST") {
        whole.clone().without_kind()
    } else {
        whole.clone()
    };
    let cover = picture(row.at("thumbnail"));
    let play = play_button(row.at("overlay"));
    match page {
        Some("ARTIST") => Some(Item::Artist(Artist {
            id: browse_id(row)?,
            name: title,
            details: byline.words(),
            picture: cover,
        })),
        Some(page @ ("ALBUM" | "PLAYLIST")) => Some(Item::Collection(Collection {
            id: play
                .string("watchPlaylistEndpoint.playlistId")
                .or_else(|| Some(browse_id(row)?.trim_start_matches("VL").to_owned()))?,
            title,
            // "Single" and "EP" are worth saying even among albums.
            details: if page == "ALBUM" {
                whole.words()
            } else {
                byline.words()
            },
            cover,
            artists: linked(&byline),
        })),
        Some("PODCAST_SHOW_DETAIL_PAGE") => Some(Item::Podcast(podcast(
            browse_id(row)?.trim_start_matches("MPSP").to_owned(),
            title,
            &byline,
            cover,
        ))),
        Some(_) => None,
        None => {
            let watch = play.at("watchEndpoint");
            if is_song(watch) {
                return song(row, kind_first).map(Item::Song);
            }
            let id = watch.string("videoId")?;
            Some(Item::Video(clip(id, title, &byline, cover)))
        }
    }
}

/// The artists of a byline that have a page.
fn linked(byline: &Byline) -> Vec<Link> {
    let mut artists = byline.artists();
    artists.retain(|artist| artist.id.is_some());
    artists
}

fn podcast(id: String, title: String, byline: &Byline, cover: Option<String>) -> Playlist {
    let by = byline.artists().into_iter().next();
    Playlist {
        id,
        title,
        thumbnail: cover,
        square: true,
        channel_id: by.as_ref().and_then(|by| by.id.clone()),
        channel: by.map(|by| by.name),
        ..Playlist::default()
    }
}

/// The best match of a search, which has a card of its own above the rows.
pub(super) fn card(card: &Value) -> Option<Item> {
    let run = card.at("title.runs.0");
    let title = run.string("text")?;
    let whole = Byline::read(card.list("subtitle.runs"));
    let byline = whole.clone().without_kind();
    let cover = picture(card.at("thumbnail"));
    match page_type(run) {
        Some("ARTIST") => Some(Item::Artist(Artist {
            id: browse_id(run)?,
            name: title,
            details: byline.words(),
            picture: cover,
        })),
        Some("ALBUM" | "PLAYLIST") => Some(Item::Collection(Collection {
            id: play_button(card.at("thumbnailOverlay"))
                .string("watchPlaylistEndpoint.playlistId")?,
            title,
            details: whole.words(),
            cover,
            artists: linked(&byline),
        })),
        Some(_) => None,
        None => {
            let watch = run.at("navigationEndpoint.watchEndpoint");
            let id = watch.string("videoId")?;
            if !is_song(watch) {
                return Some(Item::Video(clip(id, title, &byline, cover)));
            }
            Some(Item::Song(Song {
                id,
                title,
                artists: byline.artists(),
                album: byline.album(),
                cover,
                seconds: byline.seconds(),
                file: None,
            }))
        }
    }
}

/// A cover with its lines under it, as shelves have them. What plays where it is pressed is a video.
pub(super) fn tile(tile: &Value) -> Option<Item> {
    let title = tile.words("title")?;
    let byline = Byline::read(tile.list("subtitle.runs"));
    let cover = picture(tile.at("thumbnailRenderer"));
    if is_artist(tile) {
        return Some(Item::Artist(Artist {
            id: browse_id(tile)?,
            name: title,
            details: byline.words(),
            picture: cover,
        }));
    }
    if let Some(id) = tile.string("navigationEndpoint.watchEndpoint.videoId") {
        return Some(Item::Video(clip(id, title, &byline, cover)));
    }
    Some(Item::Collection(Collection {
        id: play_button(tile.at("thumbnailOverlay")).string("watchPlaylistEndpoint.playlistId")?,
        title,
        details: byline.words(),
        cover,
        artists: linked(&byline),
    }))
}

/// A song as a queue lists it, whose byline reads like "Artist • Album • 2023".
pub(super) fn queued(entry: &Value) -> Option<Song> {
    let byline = Byline::read(entry.list("longBylineText.runs"));
    Some(Song {
        id: entry.string("videoId")?,
        title: entry.words("title")?,
        artists: byline.artists(),
        album: byline.album(),
        cover: entry.picture("thumbnail.thumbnails").map(|image| image.url),
        seconds: entry
            .words("lengthText")
            .and_then(|text| numbers::length(&text)),
        file: None,
    })
}
