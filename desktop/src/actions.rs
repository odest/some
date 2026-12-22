//! What can be done with songs, videos, and the lists of them, from menus, buttons, and selections.

use gpui_kit::*;

use crate::{
    app::{Dialog, Kept, Page, SomeApp},
    library::Library,
    media::{Items, Media},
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
            Self::AsMusic => "music_note",
            Self::AsVideo => "smart_display",
            Self::Save => "bookmark",
            Self::Share => "share",
            Self::Delete => "delete",
            Self::Unsubscribe => "person_remove",
        }
    }

    /// What it is for `items`: the other way around where it is done already, and nothing where it
    /// can't be done.
    pub fn fitting(self, items: &[Media], library: &Library) -> Option<Self> {
        let is_live = |media: &Media| media.video().is_some_and(|video| video.live);
        match self {
            Self::Like if library.likes(items) => Some(Self::Unlike),
            // A live stream is gone once it ends.
            Self::Later | Self::Add if items.iter().any(is_live) => None,
            Self::AsMusic | Self::AsVideo if items.iter().all(is_live) => None,
            Self::Later if library.holds(Kept::WatchLater, items) => Some(Self::NotLater),
            Self::Save if library.has_saved(items) => Some(Self::Forget),
            action => Some(action),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Like => "Like",
            Self::Unlike => "Remove like",
            Self::Later => "Save to Watch later",
            Self::NotLater => "Remove from Watch later",
            Self::Next => "Play next",
            Self::Queue => "Add to queue",
            Self::Add => "Add to playlist",
            Self::Remove => "Remove from this playlist",
            Self::AsMusic => "Download as music",
            Self::AsVideo => "Download as video",
            Self::Save => "Save",
            Self::Forget => "Remove from saved",
            Self::Share => "Share",
            Self::Delete => "Delete",
            Self::Unsubscribe => "Unsubscribe",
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
            Action::AsMusic | Action::AsVideo => "Downloading",
            Action::Like => {
                self.like(&items, true);
                "Liked"
            }
            Action::Unlike => {
                self.like(&items, false);
                "Removed"
            }
            Action::Later => {
                self.keep(Kept::WatchLater, &items, true);
                "Saved to Watch later"
            }
            Action::NotLater => {
                self.keep(Kept::WatchLater, &items, false);
                "Removed"
            }
            Action::Save => {
                self.save(&items, true);
                "Saved"
            }
            Action::Forget => {
                self.save(&items, false);
                "Removed"
            }
            Action::Remove => {
                if let Some(Page::Kept(kept)) = self.pages.last() {
                    self.keep(*kept, &items, false);
                }
                "Removed"
            }
        };
        self.say(done, cx);
    }

    /// Copies the links of `items`, one on each line.
    fn share(&mut self, items: &[Media], cx: &mut Context<Self>) {
        let links: Vec<String> = items.iter().filter_map(link).collect();
        if links.is_empty() {
            return self.say("There is no link to it", cx);
        }
        cx.write_to_clipboard(ClipboardItem::new_string(links.join("\n")));
        let message = if links.len() == 1 {
            "Link copied"
        } else {
            "Links copied"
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
}
