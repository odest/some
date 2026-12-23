//! What the files of songs say about them.

use std::path::Path;

use lofty::{
    config::{ParseOptions, WriteOptions},
    file::{AudioFile, TaggedFile, TaggedFileExt},
    picture::{Picture, PictureType},
    probe::Probe,
    tag::{ItemKey, Tag, TagExt, TagType},
};
use serde::{Deserialize, Serialize};

use crate::{Error, Result};

/// What a file says about its song.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Tags {
    pub title: Option<String>,
    /// All of them, in one line
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub seconds: Option<u64>,
    /// Whether it has a cover in it
    pub cover: bool,
}

fn open(path: &Path, options: ParseOptions) -> Result<TaggedFile> {
    let unreadable = |error: String| Error::unreadable(error);
    Probe::open(path)
        .map_err(|error| unreadable(error.to_string()))?
        .options(options)
        // The ending can be wrong.
        .guess_file_type()?
        .read()
        .map_err(|error| unreadable(error.to_string()))
}

fn tag(file: &TaggedFile) -> Option<&Tag> {
    file.primary_tag().or_else(|| file.first_tag())
}

/// What the file at `path` says about its song.
pub fn read_tags(path: &Path) -> Result<Tags> {
    let file = open(path, ParseOptions::new())?;
    let length = file.properties().duration().as_secs_f64().round() as u64;
    let tags = Tags {
        seconds: (length > 0).then_some(length),
        ..Tags::default()
    };
    let Some(tag) = tag(&file) else {
        return Ok(tags);
    };
    let text = |key| {
        let known = tag.get_strings(key).map(str::trim);
        let known: Vec<&str> = known.filter(|text| !text.is_empty()).collect();
        (!known.is_empty()).then(|| known.join(", "))
    };
    Ok(Tags {
        title: text(ItemKey::TrackTitle),
        artist: text(ItemKey::TrackArtist),
        album: text(ItemKey::AlbumTitle),
        album_artist: text(ItemKey::AlbumArtist),
        cover: !tag.pictures().is_empty(),
        ..tags
    })
}

/// The cover in the file at `path`, as the picture file it is.
pub fn read_cover(path: &Path) -> Option<Vec<u8>> {
    let file = open(path, ParseOptions::new().read_properties(false)).ok()?;
    let pictures = tag(&file)?.pictures();
    let front = pictures
        .iter()
        .find(|picture| picture.pic_type() == PictureType::CoverFront);
    Some(front.or(pictures.first())?.data().to_vec())
}

/// Makes the M4A file at `path` say what `tags` do, with `cover`, which is a JPEG or a PNG.
pub fn write_tags(path: &Path, tags: &Tags, cover: Option<&[u8]>) -> Result<()> {
    let mut tag = Tag::new(TagType::Mp4Ilst);
    for (key, text) in [
        (ItemKey::TrackTitle, &tags.title),
        (ItemKey::TrackArtist, &tags.artist),
        (ItemKey::AlbumTitle, &tags.album),
        (ItemKey::AlbumArtist, &tags.album_artist),
    ] {
        if let Some(text) = text {
            tag.insert_text(key, text.clone());
        }
    }
    if let Some(mut cover) = cover {
        let mut cover = Picture::from_reader(&mut cover)
            .map_err(|error| Error::unreadable(error.to_string()))?;
        cover.set_pic_type(PictureType::CoverFront);
        tag.push_picture(cover);
    }
    tag.save_to_path(path, WriteOptions::default())
        .map_err(|error| Error::unreadable(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(name: &str) -> std::path::PathBuf {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
        folder.join("tests/data").join(name)
    }

    #[test]
    fn a_file_says_what_song_it_is() {
        let tags = read_tags(&data("song.mp3")).unwrap();
        let text = |text: &str| Some(text.to_owned());
        assert_eq!(
            tags,
            Tags {
                title: text("Örnek Şarkı"),
                artist: text("Bir Grup"),
                album: text("Kısa Albüm"),
                album_artist: text("Çeşitli"),
                seconds: Some(2),
                cover: true,
            }
        );
        let cover = read_cover(&data("song.mp3")).unwrap();
        assert!(cover.starts_with(b"\x89PNG"));
    }

    #[test]
    fn what_is_no_song_says_nothing() {
        assert!(read_tags(&data("newest.xml")).is_err());
        assert_eq!(read_cover(&data("no such file")), None);
    }
}
