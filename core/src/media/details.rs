//! What a song says about itself, and correcting it.

use std::{
    error::Error as _,
    io::{self, Cursor, Read, Seek, SeekFrom},
    panic::{self, AssertUnwindSafe},
};

use lofty::{
    config::{ParseOptions, WriteOptions},
    error::FileEncodingError,
    file::{AudioFile, TaggedFile, TaggedFileExt},
    io::FileLike,
    picture::{Picture, PictureType},
    probe::Probe,
    tag::{Accessor, ItemKey, Tag, TagType, items::Timestamp},
};

use super::{Error, Result};

/// What a song says about itself, as far as it can be corrected.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Details {
    pub title: Option<String>,
    /// All of them, in one line
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub year: Option<u16>,
    /// Its number on the album
    pub track: Option<u32>,
}

/// What becomes of the cover of a song.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cover<'a> {
    Keep,
    Remove,
    /// This picture takes its place: a JPEG or a PNG
    Replace(&'a [u8]),
}

const TEXTS: [ItemKey; 4] = [
    ItemKey::TrackTitle,
    ItemKey::TrackArtist,
    ItemKey::AlbumTitle,
    ItemKey::AlbumArtist,
];

impl Details {
    /// What `file` says, whatever it is called.
    pub fn read(file: &mut (impl Read + Seek)) -> Result<Self> {
        let file = open(file, false)?;
        let tag = file.primary_tag().or_else(|| file.first_tag());
        Ok(tag.map(Self::of).unwrap_or_default())
    }

    fn of(tag: &Tag) -> Self {
        let [title, artist, album, album_artist] = TEXTS.map(|key| {
            let texts = tag.get_strings(key).map(str::trim);
            let texts: Vec<&str> = texts.filter(|text| !text.is_empty()).collect();
            (!texts.is_empty()).then(|| texts.join(", "))
        });
        Self {
            title,
            artist,
            album,
            album_artist,
            year: tag.date().map(|date| date.year).filter(|year| *year > 0),
            track: tag.track().filter(|track| *track > 0),
        }
    }

    /// Makes `tag` say this. What it says already stays as it is, since it can say more: the day a
    /// song came out, or its artists one by one.
    fn write(&self, tag: &mut Tag) {
        let old = Self::of(tag);
        let texts = |it: &Self| {
            let texts = [&it.title, &it.artist, &it.album, &it.album_artist];
            texts.map(|text| {
                let text = text.as_deref().map(str::trim).unwrap_or_default();
                text.to_owned()
            })
        };
        for ((key, old), new) in TEXTS.into_iter().zip(texts(&old)).zip(texts(self)) {
            if old != new {
                tag.remove_key(key);
                if !new.is_empty() {
                    tag.insert_text(key, new);
                }
            }
        }
        if self.year != old.year {
            tag.remove_date();
            if let Some(year) = self.year {
                tag.set_date(Timestamp {
                    year,
                    ..Timestamp::default()
                });
            }
        }
        if self.track != old.track {
            match self.track {
                Some(track) => tag.set_track(track),
                None => {
                    tag.remove_track();
                    tag.remove_track_total();
                }
            }
        }
    }
}

const UNREADABLE: Error = Error::Broken("what it says about itself can't be read");

/// What lofty makes of a file, which can be a panic if the file is damaged.
fn careful<T>(work: impl FnOnce() -> T) -> Result<T> {
    panic::catch_unwind(AssertUnwindSafe(work)).map_err(|_| UNREADABLE)
}

fn open(file: &mut (impl Read + Seek), covers: bool) -> Result<TaggedFile> {
    let options = ParseOptions::new()
        .read_properties(false)
        .read_cover_art(covers);
    file.seek(SeekFrom::Start(0))?;
    let probe = Probe::new(file).options(options).guess_file_type()?;
    if probe.file_type().is_none() {
        return Err(Error::Unsupported("this kind of file"));
    }
    careful(|| probe.read())?.map_err(|_| UNREADABLE)
}

/// The cover of `file`, as the picture file it is.
pub fn cover(file: &mut (impl Read + Seek)) -> Result<Option<Vec<u8>>> {
    let file = open(file, true)?;
    let tag = file.primary_tag().or_else(|| file.first_tag());
    let pictures = tag.map(Tag::pictures).unwrap_or_default();
    let front = pictures
        .iter()
        .find(|picture| picture.pic_type() == PictureType::CoverFront);
    Ok(front.or(pictures.first()).map(|it| it.data().to_vec()))
}

/// Writes the song `file` to `out`, which is empty, saying what `details` do. Its sound, and whatever
/// else it says, stay as they are.
pub fn correct(
    file: &mut (impl Read + Seek),
    details: &Details,
    cover: Cover,
    out: &mut impl FileLike,
) -> Result<()> {
    let mut song = open(file, true)?;
    let kind = song.primary_tag_type();
    if song.primary_tag().is_none() {
        song.insert_tag(Tag::new(kind));
    }
    let picture = match cover {
        Cover::Replace(mut picture) => Some(
            Picture::from_reader(&mut picture)
                .map_err(|_| Error::Unsupported("this kind of picture"))?,
        ),
        _ => None,
    };
    let kinds: Vec<TagType> = song.tags().iter().map(Tag::tag_type).collect();
    for kind in &kinds {
        let Some(tag) = song.tag_mut(*kind) else {
            continue;
        };
        details.write(tag);
        // Others can be of the back or the artist. Many programs don't say what theirs is.
        let shown = [PictureType::CoverFront, PictureType::Other];
        let goes = |picture: &Picture| match cover {
            Cover::Keep => false,
            Cover::Remove => true,
            Cover::Replace(_) => shown.contains(&picture.pic_type()),
        };
        while let Some(at) = tag.pictures().iter().position(goes) {
            tag.remove_picture(at);
        }
        if let Some(picture) = &picture {
            let mut picture = picture.clone();
            picture.set_pic_type(PictureType::CoverFront);
            tag.push_picture(picture);
        }
    }

    file.seek(SeekFrom::Start(0))?;
    let mut start = Vec::new();
    file.by_ref().take(10).read_to_end(&mut start)?;
    // The older version is the one most other programs write, so it isn't changed for no reason.
    let older = start.starts_with(b"ID3\x03");
    io::copy(&mut Cursor::new(start).chain(file), out)?;
    let mut options = WriteOptions::default();
    options.use_id3v23(older);
    careful(|| song.save_to(out, options))?.map_err(failed)?;
    out.flush()?;
    Ok(())
}

/// Why it couldn't be written, which can be no more than a full disk
fn failed(error: FileEncodingError) -> Error {
    let mut source = error.source();
    while let Some(error) = source {
        if let Some(error) = error.downcast_ref::<io::Error>() {
            return io::Error::new(error.kind(), error.to_string()).into();
        }
        source = error.source();
    }
    log::warn!("couldn't write what a song says: {error:?}");
    Error::Unsupported("changing what this kind of file says")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::tests::data;

    const PICTURE: &[u8] = b"\x89PNG\x0d\x0a\x1a\x0a and the rest of it";

    fn text(text: &str) -> Option<String> {
        Some(text.to_owned())
    }

    fn corrected(file: &[u8], details: &Details, cover: Cover) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        correct(&mut Cursor::new(file), details, cover, &mut out).unwrap();
        out.into_inner()
    }

    fn read(file: &[u8]) -> Details {
        Details::read(&mut Cursor::new(file)).unwrap()
    }

    fn shown(file: &[u8]) -> Option<Vec<u8>> {
        cover(&mut Cursor::new(file)).unwrap()
    }

    #[test]
    fn a_song_says_what_it_was_told_to() {
        let details = Details {
            title: text("Example Song"),
            artist: text("Example Artist"),
            album: text("Example Album"),
            album_artist: None,
            year: Some(2020),
            track: Some(7),
        };
        for name in ["song.mp3", "song.m4a"] {
            let song = data(name);
            let changed = corrected(&song, &details, Cover::Replace(PICTURE));
            assert_eq!(read(&changed), details);
            assert_eq!(shown(&changed).as_deref(), Some(PICTURE));

            let same = corrected(&changed, &details, Cover::Keep);
            assert_eq!(read(&same), details);
            assert_eq!(shown(&same).as_deref(), Some(PICTURE));

            let bare = corrected(&changed, &Details::default(), Cover::Remove);
            assert_eq!(read(&bare), Details::default());
            assert_eq!(shown(&bare), None);
        }
    }

    #[test]
    fn what_does_not_change_is_left_alone() {
        let mut tag = Tag::new(TagType::VorbisComments);
        for artist in ["One", "Other"] {
            let artist = lofty::tag::ItemValue::Text(artist.to_owned());
            tag.push(lofty::tag::TagItem::new(ItemKey::TrackArtist, artist));
        }
        tag.insert_text(ItemKey::RecordingDate, "2001-02-03".to_owned());
        tag.set_track(4);
        tag.set_track_total(12);
        let mut details = Details::of(&tag);
        assert_eq!(details.artist, text("One, Other"));
        details.title = text(" Example Song ");
        details.write(&mut tag);
        let artists: Vec<&str> = tag.get_strings(ItemKey::TrackArtist).collect();
        assert_eq!(artists, ["One", "Other"]);
        assert_eq!(tag.get_string(ItemKey::RecordingDate), Some("2001-02-03"));
        assert_eq!(tag.get_string(ItemKey::TrackTitle), Some("Example Song"));
        assert_eq!(tag.track_total(), Some(12));

        details.track = None;
        details.year = Some(1999);
        details.write(&mut tag);
        assert_eq!((tag.track(), tag.track_total()), (None, None));
        assert_eq!(tag.get_string(ItemKey::RecordingDate), Some("1999"));
    }

    #[test]
    fn damaged_files_do_no_harm() {
        for name in ["song.m4a", "song.mp3", "song.flac", "song.opus"] {
            let song = data(name);
            for length in (0..song.len()).step_by(song.len() / 200 + 1) {
                let mut file = Cursor::new(&song[..length]);
                let Ok(mut details) = Details::read(&mut file) else {
                    continue;
                };
                details.title = text("Another");
                let mut out = Cursor::new(Vec::new());
                let _ = correct(&mut file, &details, Cover::Replace(PICTURE), &mut out);
            }
        }
    }

    #[test]
    fn what_cannot_be_corrected_says_why() {
        let correct = |file: &[u8], cover| {
            let mut out = Cursor::new(Vec::new());
            correct(&mut Cursor::new(file), &Details::default(), cover, &mut out)
        };
        let page = correct(b"<html>not a song</html>", Cover::Keep);
        assert!(matches!(page, Err(Error::Unsupported(_))));
        let picture = correct(&data("song.mp3"), Cover::Replace(b"not a picture"));
        assert!(matches!(picture, Err(Error::Unsupported(_))));
    }
}
