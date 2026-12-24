//! What can be done with songs, videos, and the lists of them, from menus, buttons, and selections.

use gpui_kit::*;
use some_core::Saving;

use crate::{
    app::{Dialog, Kept, Page, SomeApp},
    downloads::{Running, can_be_saved},
    language::texts,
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
            Self::Like => texts::music_like(),
            Self::Unlike => texts::music_unlike(),
            Self::Later => texts::video_watch_later_add(),
            Self::NotLater => texts::video_watch_later_remove(),
            Self::Next => texts::track_play_next(),
            Self::Queue => texts::track_add_to_queue(),
            Self::Add => texts::playlist_add(),
            Self::Remove => texts::playlist_remove(),
            Self::AsMusic => texts::track_download_music(),
            Self::AsVideo => texts::track_download_video(),
            Self::NotMusic | Self::NotVideo => texts::download_cancel(),
            Self::Save => texts::collection_save(),
            Self::Forget => texts::collection_unsave(),
            Self::Share => texts::share(),
            Self::Delete => texts::delete(),
            Self::Unsubscribe => texts::subscriptions_unsubscribe(),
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
                texts::liked()
            }
            Action::Unlike => {
                self.like(&items, false);
                texts::removed()
            }
            Action::Later => {
                self.keep(Kept::WatchLater, &items, true);
                texts::video_watch_later_added()
            }
            Action::NotLater => {
                self.keep(Kept::WatchLater, &items, false);
                texts::removed()
            }
            Action::Save => {
                self.save(&items, true);
                texts::saved()
            }
            Action::Forget => {
                self.save(&items, false);
                texts::removed()
            }
            Action::Remove => {
                if let Some(Page::Kept(kept)) = self.pages.last() {
                    self.keep(*kept, &items, false);
                }
                texts::removed()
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
                Ok(()) if files.len() == 1 => texts::file_copied(),
                Ok(()) => texts::files_copied(),
                Err(error) => {
                    log::warn!("couldn't copy files: {error}");
                    texts::copy_failed()
                }
            };
            return self.say(message, cx);
        }
        let links: Vec<String> = items.iter().filter_map(link).collect();
        cx.write_to_clipboard(ClipboardItem::new_string(links.join("\n")));
        let message = if links.len() == 1 {
            texts::link_copied()
        } else {
            texts::links_copied()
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
