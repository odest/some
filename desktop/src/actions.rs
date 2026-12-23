//! What can be done with songs, videos, and the lists of them, from menus, buttons, and selections.

use gpui_kit::*;
use some_core::Saving;

use crate::{
    app::{Dialog, Kept, Page, SomeApp},
    downloads::{Running, can_be_saved},
    language::t,
    library::Library,
    media::{Items, Media},
    system::copy_files,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Like,
    Unlike,
    /// Saves it to Watch later
    Later,
    NotLater,
    Next,
    Queue,
    Add,
    /// Takes it out of the open playlist
    Remove,
    AsMusic,
    AsVideo,
    /// Ends the download as music
    NotMusic,
    NotVideo,
    /// Saves an album or a playlist to the library
    Save,
    Forget,
    Share,
    Delete,
    Unsubscribe,
}

impl Action {
    /// Its icon.
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Like => "favorite",
            Self::Unlike | Self::NotLater | Self::Remove | Self::Forget => "do_not_disturb_on",
            Self::Later => "schedule",
            Self::Next => "playlist_play",
            Self::Queue => "queue_music",
            Self::Add => "library_add",
            Self::AsMusic | Self::NotMusic => "music_note",
            Self::AsVideo | Self::NotVideo => "smart_display",
            Self::Save => "bookmark",
            Self::Share => "share",
            Self::Delete => "delete",
            Self::Unsubscribe => "person_remove",
        }
    }

    /// What it is for `items`: the other way around where it is done already, and nothing where it
    /// can't be done.
    pub fn fitting(self, items: &[Media], library: &Library, running: &Running) -> Option<Self> {
        let is_live = |media: &Media| media.video().is_some_and(|video| video.live);
        let on_device = items.iter().filter(|item| item.file().is_some()).count();
        match self {
            Self::Like if library.likes(items) => Some(Self::Unlike),
            // A live stream is gone once it ends.
            Self::Later | Self::Add if items.iter().any(is_live) => None,
            Self::AsMusic | Self::AsVideo if !items.iter().any(can_be_saved) => None,
            Self::AsMusic if running.holds(items, Saving::Sound) => Some(Self::NotMusic),
            Self::AsVideo if running.holds(items, Saving::Video) => Some(Self::NotVideo),
            Self::Later if library.holds(Kept::WatchLater, items) => Some(Self::NotLater),
            Self::Save if library.has_saved(items) => Some(Self::Forget),
            // Links and files don't go together.
            Self::Share if on_device != 0 && on_device != items.len() => None,
            action => Some(action),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Like => t("Like"),
            Self::Unlike => t("Remove like"),
            Self::Later => t("Save to Watch later"),
            Self::NotLater => t("Remove from Watch later"),
            Self::Next => t("Play next"),
            Self::Queue => t("Add to queue"),
            Self::Add => t("Add to playlist"),
            Self::Remove => t("Remove from this playlist"),
            Self::AsMusic => t("Download as music"),
            Self::AsVideo => t("Download as video"),
            Self::NotMusic | Self::NotVideo => t("Cancel download"),
            Self::Save => t("Save"),
            Self::Forget => t("Remove from saved"),
            Self::Share => t("Share"),
            Self::Delete => t("Delete"),
            Self::Unsubscribe => t("Unsubscribe"),
        }
    }
}

/// Where `media` is on the web, or `None` for what is only on this computer.
fn link(media: &Media) -> Option<String> {
    let id = media.id();
    match media {
        Media::Song(song) if song.file.is_none() => {
            Some(format!("https://music.youtube.com/watch?v={id}"))
        }
        Media::Video(video) if video.file.is_none() => {
            Some(format!("https://www.youtube.com/watch?v={id}"))
        }
        Media::Music(_) => Some(format!("https://music.youtube.com/playlist?list={id}")),
        Media::Videos(_) => Some(format!("https://www.youtube.com/playlist?list={id}")),
        Media::Channel(_) => Some(format!("https://www.youtube.com/channel/{id}")),
        _ => None,
    }
}

impl SomeApp {
    /// Does `action` with `items`.
    pub fn act(&mut self, action: Action, items: Items, cx: &mut Context<Self>) {
        self.open_menu = None;
        let done = match action {
            Action::Add => return self.ask_about(Dialog::AddToPlaylist, items),
            Action::Delete => return self.ask_about(Dialog::DeleteFiles, items),
            Action::Unsubscribe => return self.ask_about(Dialog::Unsubscribe, items),
            Action::Share => return self.share(&items, cx),
            Action::Next => return self.enqueue(items, true, cx),
            Action::Queue => return self.enqueue(items, false, cx),
            Action::AsMusic => return self.download(&items, Saving::Sound, cx),
            Action::AsVideo => return self.download(&items, Saving::Video, cx),
            Action::NotMusic => return self.stop_downloads(&items, Saving::Sound),
            Action::NotVideo => return self.stop_downloads(&items, Saving::Video),
            Action::Like => {
                self.like(&items, true);
                t("Liked")
            }
            Action::Unlike => {
                self.like(&items, false);
                t("Removed")
            }
            Action::Later => {
                self.keep(Kept::WatchLater, &items, true);
                t("Saved to Watch later")
            }
            Action::NotLater => {
                self.keep(Kept::WatchLater, &items, false);
                t("Removed")
            }
            Action::Save => {
                self.save(&items, true);
                t("Saved@done")
            }
            Action::Forget => {
                self.save(&items, false);
                t("Removed")
            }
            Action::Remove => {
                if let Some(Page::Kept(kept)) = self.pages.last() {
                    self.keep(*kept, &items, false);
                }
                t("Removed")
            }
        };
        self.say(done, cx);
    }

    /// Copies the links of `items`, one on each line, or the files of those on this computer.
    fn share(&mut self, items: &[Media], cx: &mut Context<Self>) {
        let files: Vec<_> = items
            .iter()
            .filter_map(|item| Some(item.file()?.path.clone()))
            .collect();
        if !files.is_empty() {
            let message = match copy_files(&files) {
                Ok(()) if files.len() == 1 => t("File copied"),
                Ok(()) => t("Files copied"),
                Err(error) => {
                    log::warn!("couldn't copy files: {error}");
                    t("Couldn't copy")
                }
            };
            return self.say(message, cx);
        }
        let links: Vec<String> = items.iter().filter_map(link).collect();
        cx.write_to_clipboard(ClipboardItem::new_string(links.join("\n")));
        let message = if links.len() == 1 {
            t("Link copied")
        } else {
            t("Links copied")
        };
        self.say(message, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    #[test]
    fn only_what_is_online_has_a_link() {
        let video = Media::Video(crate::sample::a_video(1));
        let id = video.id().to_owned();
        assert_eq!(
            link(&video),
            Some(format!("https://www.youtube.com/watch?v={id}"))
        );
        assert_eq!(link(&crate::sample::device_songs(1)[0]), None);
    }

    #[test]
    fn links_and_files_arent_shared_together() {
        let online = Media::Song(crate::sample::a_song(1));
        let file = crate::sample::device_songs(1)[0].clone();
        let fits = |items: &[Media]| {
            Action::Share
                .fitting(items, &Library::default(), &Running::default())
                .is_some()
        };
        assert!(fits(std::slice::from_ref(&online)) && fits(std::slice::from_ref(&file)));
        assert!(!fits(&[online, file]));
    }
}
