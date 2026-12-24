//! What the lists show, whatever it is and wherever it comes from.

use std::rc::Rc;

use gpui_kit::SharedString;
use some_core::{
    File,
    music::{Artist, Collection, Link, Song, names},
    youtube::{Channel, Playlist, Video},
};

use crate::{
    app::{Kept, Page},
    language::texts,
    source::Query,
    words,
};

#[derive(Clone, Debug, PartialEq)]
pub enum Media {
    Song(Song),
    /// A video, a live stream, or a Short
    Video(Video),
    /// An album or a playlist of songs
    Music(Collection),
    /// A playlist of videos
    Videos(Playlist),
    Channel(Channel),
    Artist(Artist),
    /// A list kept in the library
    Own(Own),
}

/// The items of a list, shared by everything that draws them or does something with them.
pub type Items = Rc<Vec<Media>>;

/// A list kept in the library, as the lists of them show it.
#[derive(Clone, Debug, PartialEq)]
pub struct Own {
    pub kept: Kept,
    pub title: SharedString,
    /// Whether that is its name, rather than that it has none
    pub named: bool,
    /// How many songs it has, or whose album it is.
    pub details: SharedString,
    pub count: usize,
    /// The pictures its cover is made of: none, one, or four.
    pub covers: Vec<Option<String>>,
}

/// What an item is, which decides its menu.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Song,
    LocalSong,
    Video,
    LocalVideo,
    /// An album or a playlist of songs
    Music,
    /// A playlist of videos
    Videos,
    /// A list of songs or of videos in the library
    OwnMusic,
    OwnVideos,
    Channel,
    Artist,
}

impl Media {
    /// Tells it apart from others of its kind.
    pub fn id(&self) -> &str {
        match self {
            Self::Song(song) => &song.id,
            Self::Video(video) => &video.id,
            Self::Music(collection) => &collection.id,
            Self::Videos(playlist) => &playlist.id,
            Self::Channel(channel) => &channel.id,
            Self::Artist(artist) => &artist.id,
            Self::Own(own) => &own.title,
        }
    }

    pub fn title(&self) -> SharedString {
        match self {
            Self::Song(song) => song.title.clone().into(),
            Self::Video(video) => video.title.clone().into(),
            Self::Music(collection) => collection.title.clone().into(),
            Self::Videos(playlist) => playlist.title.clone().into(),
            Self::Channel(channel) => channel.name.clone().into(),
            Self::Artist(artist) => artist.name.clone().into(),
            Self::Own(own) => own.title.clone(),
        }
    }

    pub fn picture(&self) -> Option<&str> {
        match self {
            Self::Song(song) => song.cover.as_deref(),
            Self::Video(video) => video.thumbnail.as_deref(),
            Self::Music(collection) => collection.cover.as_deref(),
            Self::Videos(playlist) => playlist.thumbnail.as_deref(),
            Self::Channel(channel) => channel.avatar.as_deref(),
            Self::Artist(artist) => artist.picture.as_deref(),
            Self::Own(own) => own.covers.first()?.as_deref(),
        }
    }

    pub fn kind(&self) -> Kind {
        match self {
            Self::Song(song) if song.file.is_some() => Kind::LocalSong,
            Self::Song(_) => Kind::Song,
            Self::Video(video) if video.file.is_some() => Kind::LocalVideo,
            Self::Video(_) => Kind::Video,
            Self::Music(_) => Kind::Music,
            Self::Videos(_) => Kind::Videos,
            Self::Channel(_) => Kind::Channel,
            Self::Artist(_) => Kind::Artist,
            Self::Own(own) if own.kept.holds_videos() => Kind::OwnVideos,
            Self::Own(_) => Kind::OwnMusic,
        }
    }

    /// What asks for what is in it, for a list on YouTube.
    pub fn query(&self) -> Option<Query> {
        match self {
            Self::Music(collection) => Some(Query::Songs(collection.clone())),
            Self::Videos(playlist) => Some(Query::Playlist(playlist.id.clone())),
            _ => None,
        }
    }

    /// The page it opens, unless it plays.
    pub fn page(&self) -> Option<Page> {
        match self {
            Self::Song(_) | Self::Video(_) => None,
            Self::Music(collection) => Some(Page::Collection(collection.clone())),
            Self::Videos(playlist) => Some(Page::VideoPlaylist(playlist.clone())),
            Self::Channel(channel) => Some(Page::Channel(channel.clone())),
            Self::Artist(artist) => Some(Page::Artist(artist.clone())),
            Self::Own(own) => Some(Page::Kept(own.kept)),
        }
    }

    pub fn song(&self) -> Option<&Song> {
        match self {
            Self::Song(song) => Some(song),
            _ => None,
        }
    }

    pub fn video(&self) -> Option<&Video> {
        match self {
            Self::Video(video) => Some(video),
            _ => None,
        }
    }

    /// Where it is, for a song or a video on this computer.
    pub fn file(&self) -> Option<&File> {
        match self {
            Self::Song(song) => song.file.as_ref(),
            Self::Video(video) => video.file.as_ref(),
            _ => None,
        }
    }

    /// The pages of the artists it is by, as far as they have one.
    pub fn artists(&self) -> Vec<Page> {
        let links = match self {
            Self::Song(song) => song.artists.as_slice(),
            Self::Music(collection) => &collection.artists,
            _ => &[],
        };
        links.iter().filter_map(artist_page).collect()
    }

    /// The channel it is by, where it has one.
    pub fn channel(&self) -> Option<By> {
        match self {
            Self::Video(video) => By::new(&video.channel, &video.channel_id, &video.avatar),
            Self::Videos(playlist) => {
                By::new(&playlist.channel, &playlist.channel_id, &playlist.avatar)
            }
            _ => None,
        }
    }
}

/// The song that `video`, a music video, is of.
pub fn sound_of(video: &Video) -> Song {
    Song {
        id: video.id.clone(),
        title: video.title.clone(),
        artists: video
            .channel
            .iter()
            .map(|name| Link {
                id: video.channel_id.clone(),
                name: name.clone(),
            })
            .collect(),
        album: None,
        cover: video.thumbnail.clone(),
        seconds: video.seconds,
        file: None,
    }
}

/// The page of an artist who is only known by a link.
pub fn artist_page(link: &Link) -> Option<Page> {
    Some(Page::Artist(Artist {
        id: link.id.clone()?,
        name: link.name.clone(),
        details: None,
        picture: None,
    }))
}

/// The channel something is by, as much as a list says about it.
#[derive(Clone, Debug, PartialEq)]
pub struct By {
    pub id: Option<String>,
    pub name: SharedString,
    pub picture: Option<String>,
}

impl By {
    fn new(name: &Option<String>, id: &Option<String>, picture: &Option<String>) -> Option<Self> {
        Some(Self {
            id: id.clone(),
            name: name.clone()?.into(),
            picture: picture.clone(),
        })
    }

    /// What its picture's shape goes by.
    pub fn seed(&self) -> &str {
        self.id.as_deref().unwrap_or(&self.name)
    }

    pub fn page(&self) -> Option<Page> {
        Some(Page::Channel(Channel {
            id: self.id.clone()?,
            name: self.name.to_string(),
            avatar: self.picture.clone(),
            subscribers: None,
            about: None,
            verified: false,
        }))
    }
}

/// Everyone a song is by.
pub fn artists(song: &Song) -> SharedString {
    if song.artists.is_empty() {
        return texts::unknown_artist().into();
    }
    names(&song.artists).into()
}

/// The line under a video: how many saw it and when it came out, or how many watch a live stream.
pub fn details(video: &Video) -> SharedString {
    let count = video.views.map(|views| {
        if video.live {
            words::watching(views)
        } else {
            words::views(views)
        }
    });
    let published = video.published.map(words::ago);
    let remark = video.remark.clone();
    let parts: Vec<String> = count.into_iter().chain(published).chain(remark).collect();
    parts.join(" · ").into()
}
