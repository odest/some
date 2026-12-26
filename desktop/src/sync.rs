//! Having the same library on the devices the user has paired.

use std::mem;

use gpui_kit::*;
use some_core::sync::{Paired, State};

use crate::{
    app::{Dialog, Kept, Page, SomeApp, Tab},
    feeds::away,
    library::Everything,
    system,
};

#[derive(Default)]
pub struct Syncing {
    pub state: State,
    /// The device that is asked about, whether it is to be forgotten
    pub leaving: Option<Paired>,
    /// Whether somebody looks at the paired devices
    looking: bool,
}

impl SomeApp {
    /// Follows what is synced, from now on.
    pub fn follow_sync(&mut self, cx: &mut Context<Self>) {
        let Some(sync) = self.services.sync.clone() else {
            return;
        };
        cx.spawn(async move |app, cx| {
            let mut now = sync.state();
            loop {
                let (seen, state) = now;
                if app.update(cx, |app, cx| app.sync_is(state, cx)).is_err() {
                    return;
                }
                let sync = sync.clone();
                let Some(next) = away(cx, move || sync.state_after(seen)).await else {
                    return;
                };
                now = next;
            }
        })
        .detach();

        let library = self.services.library.library.clone();
        cx.spawn(async move |app, cx| {
            let mut seen = library.changes();
            loop {
                let library = library.clone();
                let Some(now) = away(cx, move || library.changed_after(seen)).await else {
                    return;
                };
                let has_come = now.there != seen.there;
                if has_come && app.update(cx, Self::read_library).is_err() {
                    return;
                }
                seen = now;
            }
        })
        .detach();
    }

    /// Shows the `state` of what is synced.
    pub fn sync_is(&mut self, state: State, cx: &mut Context<Self>) {
        let is_asked = |state: &State| state.pairing.as_ref().is_some_and(|it| it.asked_there);
        if is_asked(&state) && !is_asked(&self.sync.state) {
            self.call_attention(cx);
        }
        let begins = |is: fn(&State) -> bool| is(&state) && !is(&self.sync.state);
        let needs_network = begins(|state| state.on) || begins(|state| state.adding);
        self.sync.state = state;
        if needs_network {
            self.join_nearby(cx);
        }
        cx.notify();
    }

    /// Flashes the taskbar's button while another window is in front.
    pub fn call_attention(&self, cx: &mut Context<Self>) {
        let window = self.window;
        cx.defer(move |cx| {
            let _ = window.update(cx, |_, window, _| {
                if !window.is_window_active() {
                    system::call_attention(window);
                }
            });
        });
    }

    /// Reads what the user keeps anew, as another device has changed it.
    fn read_library(&mut self, cx: &mut Context<Self>) {
        let keeper = self.services.library.clone();
        let reading = keeper.read();
        cx.spawn(async move |app, cx| {
            let Some(everything) = away(cx, move || reading.recv().ok()).await else {
                return;
            };
            let _ = app.update(cx, |app, cx| {
                if keeper.is_latest(&everything) {
                    app.library_is(everything, cx);
                } else {
                    // What has changed here meanwhile isn't in it.
                    app.read_library(cx);
                }
            });
        })
        .detach();
    }

    fn library_is(&mut self, mut everything: Everything, cx: &mut Context<Self>) {
        self.positions = mem::take(&mut everything.positions);
        self.subscriptions_are(mem::take(&mut everything.subscriptions), cx);
        let library = everything.library();
        if *self.library != library {
            // What was selected may be at another place, or gone.
            self.selection = None;
            self.library = library.into();
            self.retain_pages(|app, page| match page {
                Page::Kept(kept @ (Kept::Songs(_) | Kept::Videos(_))) => {
                    app.library.items(*kept).is_some()
                }
                _ => true,
            });
        }
        cx.notify();
    }

    /// Has the paired devices looked for while they are on screen. Called once in every frame.
    pub fn look_synced(&mut self) {
        let looking = self.tab == Tab::Settings && self.pages.is_empty() && !self.player_open;
        if mem::replace(&mut self.sync.looking, looking) != looking
            && let Some(sync) = &self.services.sync
        {
            sync.look(looking);
        }
    }

    /// Has the paired devices get the same, or no longer. Without any, one is to be added first.
    pub fn set_sync(&mut self, on: bool) {
        if let Some(sync) = &self.services.sync {
            sync.turn(on);
        }
    }

    /// Begins to look for a device to add, or ends that along with the pairing, whoever has asked.
    pub fn add_device(&mut self, adding: bool) {
        if let Some(sync) = &self.services.sync {
            sync.add(adding);
        }
    }

    pub fn pair(&mut self, id: &str) {
        if let Some(sync) = &self.services.sync {
            sync.pair(id);
        }
    }

    /// Says that both devices show the same code.
    pub fn agree_to_pair(&mut self) {
        if let Some(sync) = &self.services.sync {
            sync.agree();
        }
    }

    pub fn sync_now(&mut self, id: &str) {
        if let Some(sync) = &self.services.sync {
            sync.sync(id);
        }
    }

    /// Asks whether `device` is to be forgotten.
    pub fn ask_to_unpair(&mut self, device: Paired) {
        self.sync.leaving = Some(device);
        self.ask(Dialog::Unpair);
    }

    pub fn unpair(&mut self) {
        if let (Some(sync), Some(device)) = (&self.services.sync, self.sync.leaving.take()) {
            sync.unpair(&device.id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{media::Media, sample};
    use core::prelude::v1::test;
    use gpui_kit::TestAppContext;
    use some_core::library::List;

    #[gpui_kit::test]
    fn what_another_device_changes_is_shown(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit_material::init(cx);
        });
        let (app, cx) =
            cx.add_window_view(|window, cx| SomeApp::new(sample::services(), window, cx));
        app.update(cx, |app, cx| {
            sample::keep(app);
            app.services.library.flush();
            let list = sample::playlist(app, false, 0);
            app.open(Page::Kept(list));
            let Kept::Songs(id) = list else {
                unreachable!()
            };
            let library = app.services.library.library.clone();
            library.delete_playlist(false, id);
            library.clear(List::LikedVideos);
            library.leave("video", Some(12.));
            app.read_library(cx);
            // This isn't in what is being read, and mustn't be lost.
            app.keep(Kept::LikedVideos, &sample::videos(1), true);
        });
        cx.run_until_parked();
        app.update(cx, |app, _| {
            assert!(!app.has_page(&Page::Kept(sample::playlist(app, false, 0))));
            assert_eq!(app.pages.len(), 0);
            let liked = app.library.items(Kept::LikedVideos).unwrap();
            assert_eq!(liked.iter().map(Media::id).count(), 1);
            assert_eq!(app.positions.get("video"), Some(&12.));
        });
    }
}
