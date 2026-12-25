//! What plays, as Windows shows it over its volume and on the lock screen, and what is pressed there
//! or on a keyboard's media keys. On the phone it is the notification of what plays.

use std::time::Instant;

use async_channel::{Receiver, Sender};
use gpui_kit::*;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::{
    Foundation::{TimeSpan, TypedEventHandler},
    Media::{
        MediaPlaybackStatus, MediaPlaybackType, PlaybackPositionChangeRequestedEventArgs,
        SystemMediaTransportControls, SystemMediaTransportControlsButton as Button,
        SystemMediaTransportControlsButtonPressedEventArgs,
        SystemMediaTransportControlsTimelineProperties,
    },
    Storage::Streams::{DataWriter, InMemoryRandomAccessStream, RandomAccessStreamReference},
    Win32::{Foundation::HWND, System::WinRT::ISystemMediaTransportControlsInterop},
    core::{HSTRING, Result, factory},
};

use crate::{
    app::{Player, SomeApp},
    feeds::away,
    media::{Media, artists},
    pictures::jpeg,
};

/// How often Windows is told where it plays. In between it doesn't move the time itself.
const TELL_TIME: f64 = 5.;
/// Further than this from where it would be by itself, it was moved.
const MOVED: f64 = 1.5;
/// How large the picture is, in pixels
const PICTURE: u32 = 300;

/// What is pressed outside the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Press {
    Play,
    Pause,
    Next,
    Previous,
    /// To this second
    To(f64),
}

/// What plays and what can be done with it.
#[derive(Clone, Debug, PartialEq)]
struct Shown {
    title: SharedString,
    by: SharedString,
    album: Option<String>,
    picture: Option<String>,
    is_song: bool,
    has_next: bool,
    playing: bool,
    /// Its length in seconds, or 0 if it has none
    length: f64,
}

pub struct Controls {
    system: SystemMediaTransportControls,
    /// What the two events are known by, to end them
    events: (i64, i64),
    shown: Option<Shown>,
    /// Where Windows was told that it plays, and when
    told: Option<(f64, Instant)>,
    picture: Option<Task<()>>,
}

fn time(seconds: f64) -> TimeSpan {
    TimeSpan {
        Duration: (seconds * 1e7) as i64,
    }
}

impl Controls {
    /// The controls of `window`, which send what is pressed to `presses`.
    fn new(window: &Window, presses: Sender<Press>) -> Result<Option<Self>> {
        let handle = HasWindowHandle::window_handle(window).map(|handle| handle.as_raw());
        let Ok(RawWindowHandle::Win32(handle)) = handle else {
            return Ok(None);
        };
        let interop: ISystemMediaTransportControlsInterop =
            factory::<SystemMediaTransportControls, _>()?;
        // SAFETY: the window is open.
        let system: SystemMediaTransportControls =
            unsafe { interop.GetForWindow(HWND(handle.hwnd.get() as _)) }?;
        let send = presses.clone();
        // These come on a thread of Windows' own.
        let pressed =
            system.ButtonPressed(&TypedEventHandler::new(
                move |_,
                      event: windows::core::Ref<
                    SystemMediaTransportControlsButtonPressedEventArgs,
                >| {
                    let press = match event.ok()?.Button()? {
                        Button::Play => Press::Play,
                        Button::Pause => Press::Pause,
                        Button::Next => Press::Next,
                        Button::Previous => Press::Previous,
                        _ => return Ok(()),
                    };
                    _ = send.try_send(press);
                    Ok(())
                },
            ))?;
        let moved = system.PlaybackPositionChangeRequested(&TypedEventHandler::new(
            move |_, event: windows::core::Ref<PlaybackPositionChangeRequestedEventArgs>| {
                let to = event.ok()?.RequestedPlaybackPosition()?;
                _ = presses.try_send(Press::To(to.Duration as f64 / 1e7));
                Ok(())
            },
        ))?;
        system.SetIsEnabled(false)?;
        Ok(Some(Self {
            system,
            events: (pressed, moved),
            shown: None,
            told: None,
            picture: None,
        }))
    }

    /// Shows `shown`, except for its picture.
    fn show(&self, shown: Option<&Shown>) -> Result<()> {
        let system = &self.system;
        let display = system.DisplayUpdater()?;
        let Some(shown) = shown else {
            display.ClearAll()?;
            display.Update()?;
            system.SetPlaybackStatus(MediaPlaybackStatus::Closed)?;
            return system.SetIsEnabled(false);
        };
        let text = |text: &str| HSTRING::from(text);
        if shown.is_song {
            display.SetType(MediaPlaybackType::Music)?;
            let song = display.MusicProperties()?;
            song.SetTitle(&text(&shown.title))?;
            song.SetArtist(&text(&shown.by))?;
            song.SetAlbumTitle(&text(shown.album.as_deref().unwrap_or_default()))?;
        } else {
            display.SetType(MediaPlaybackType::Video)?;
            let video = display.VideoProperties()?;
            video.SetTitle(&text(&shown.title))?;
            video.SetSubtitle(&text(&shown.by))?;
        }
        display.Update()?;
        system.SetIsPlayEnabled(true)?;
        system.SetIsPauseEnabled(true)?;
        system.SetIsPreviousEnabled(shown.is_song)?;
        system.SetIsNextEnabled(shown.has_next)?;
        system.SetPlaybackStatus(if shown.playing {
            MediaPlaybackStatus::Playing
        } else {
            MediaPlaybackStatus::Paused
        })?;
        system.SetIsEnabled(true)
    }

    fn show_picture(&self, picture: Option<&RandomAccessStreamReference>) -> Result<()> {
        let display = self.system.DisplayUpdater()?;
        display.SetThumbnail(picture)?;
        display.Update()
    }

    /// Has Windows told everything again, since the picture isn't the same any more.
    pub fn tell_anew(&mut self) {
        self.shown = None;
        _ = self.show_picture(None);
    }

    fn show_time(&self, second: f64, length: f64) -> Result<()> {
        let line = SystemMediaTransportControlsTimelineProperties::new()?;
        line.SetStartTime(time(0.))?;
        line.SetMinSeekTime(time(0.))?;
        line.SetPosition(time(second.min(length)))?;
        line.SetMaxSeekTime(time(length))?;
        line.SetEndTime(time(length))?;
        self.system.UpdateTimelineProperties(&line)
    }
}

impl Drop for Controls {
    fn drop(&mut self) {
        _ = self.show(None);
        _ = self.system.RemoveButtonPressed(self.events.0);
        _ = self
            .system
            .RemovePlaybackPositionChangeRequested(self.events.1);
    }
}

/// The picture at `url`, as Windows takes it.
fn picture(url: &str) -> Option<RandomAccessStreamReference> {
    let bytes = jpeg(url, PICTURE)?;
    let stream = || -> Result<_> {
        let stream = InMemoryRandomAccessStream::new()?;
        let writer = DataWriter::CreateDataWriter(&stream.GetOutputStreamAt(0)?)?;
        writer.WriteBytes(&bytes)?;
        writer.StoreAsync()?.join()?;
        RandomAccessStreamReference::CreateFromStream(&stream)
    };
    stream()
        .inspect_err(|error| log::warn!("Windows didn't take a picture: {error}"))
        .ok()
}

/// Whether Windows has to be told that it is at `second`, after it was `told` something else.
fn is_news(told: Option<(f64, Instant)>, second: f64, playing: bool) -> bool {
    let Some((then, at)) = told else {
        return true;
    };
    let since = at.elapsed().as_secs_f64();
    let now = if playing { then + since } else { then };
    (now - second).abs() > MOVED || (playing && since >= TELL_TIME)
}

impl SomeApp {
    /// Lets Windows show what plays, and does what is pressed there.
    pub fn use_controls(&mut self, window: &Window, cx: &mut Context<Self>) {
        let (sender, presses): (_, Receiver<Press>) = async_channel::unbounded();
        match Controls::new(window, sender) {
            Ok(controls) => self.controls = controls,
            Err(error) => return log::warn!("Windows' media controls can't be used: {error}"),
        }
        cx.spawn(async move |app, cx| {
            while let Ok(press) = presses.recv().await {
                let done = app.update(cx, |app, cx| {
                    app.press(press, cx);
                    cx.notify();
                });
                if done.is_err() {
                    break;
                }
            }
        })
        .detach();
        // Also while the window isn't drawn.
        cx.observe_self(Self::tell_windows).detach();
    }

    pub fn press(&mut self, press: Press, cx: &mut Context<Self>) {
        let is_song = self.player == Some(Player::Music);
        match press {
            Press::Play if !self.playing => self.toggle_play(cx),
            Press::Pause if self.playing => self.toggle_play(cx),
            Press::Next if is_song => self.skip(true, cx),
            Press::Previous if is_song => self.skip(false, cx),
            Press::To(second) if is_song => self.seek_song(second, cx),
            Press::To(second) if self.has_film() && !self.film.is_live() => self.seek(second, cx),
            _ => {}
        }
    }

    /// What plays, and at which second it is.
    fn shown(&self) -> Option<(Shown, f64)> {
        let shown = |media: &Media| Shown {
            title: media.title(),
            by: SharedString::default(),
            album: None,
            picture: media.picture().map(str::to_owned),
            is_song: false,
            has_next: false,
            playing: self.playing,
            length: 0.,
        };
        if self.has_film() {
            let media = Media::Video(self.film.video.clone());
            let shown = Shown {
                by: media.channel().map(|by| by.name).unwrap_or_default(),
                length: if self.film.is_live() {
                    0.
                } else {
                    self.film.length()
                },
                ..shown(&media)
            };
            return Some((shown, self.film.time()));
        }
        let queue = &self.deck.queue;
        let song = queue.song().filter(|_| self.player.is_some())?;
        let shown = Shown {
            by: artists(song),
            album: song.album.clone(),
            is_song: true,
            has_next: queue.beside(true).is_some(),
            length: self.deck.length(),
            ..shown(&Media::Song(song.clone()))
        };
        Some((shown, self.deck.status.position))
    }

    /// Tells Windows what plays, where that has changed.
    fn tell_windows(&mut self, cx: &mut Context<Self>) {
        let shown = self.shown();
        let Some(controls) = &mut self.controls else {
            return;
        };
        let (shown, second) = shown.unzip();
        let failed = |result: Result<()>| {
            if let Err(error) = result {
                log::warn!("couldn't tell Windows what plays: {error}");
            }
        };
        let is_new = controls.shown != shown;
        if is_new {
            failed(controls.show(shown.as_ref()));
            let url = |shown: Option<&Shown>| shown.and_then(|shown| shown.picture.clone());
            let new = url(shown.as_ref());
            if new != url(controls.shown.as_ref()) {
                failed(controls.show_picture(None));
                controls.picture = new.map(|url| {
                    cx.spawn(async move |app, cx| {
                        let picture = away(cx, move || picture(&url)).await;
                        let _ = app.update(cx, |app, _| {
                            if let (Some(controls), Some(picture)) = (&app.controls, picture) {
                                failed(controls.show_picture(Some(&picture)));
                            }
                        });
                    })
                });
            }
            controls.shown = shown;
        }
        if let (Some(shown), Some(second)) = (&controls.shown, second)
            && (is_new || is_news(controls.told, second, shown.playing))
        {
            controls.told = Some((second, Instant::now()));
            failed(controls.show_time(second, shown.length));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample;
    use core::prelude::v1::test;
    use std::time::Duration;

    #[test]
    fn windows_is_told_where_it_plays_when_it_cant_know() {
        let told = |second, ago| {
            let at = Instant::now().checked_sub(Duration::from_secs(ago));
            Some((second, at.unwrap()))
        };
        assert!(is_news(None, 0., true));
        assert!(!is_news(told(10., 2), 12., true));
        assert!(is_news(told(10., 6), 16., true));
        assert!(is_news(told(10., 2), 40., true));
        // While it is paused it stays where it is.
        assert!(!is_news(told(10., 60), 10., false));
        assert!(is_news(told(10., 60), 70., false));
    }

    #[gpui_kit::test]
    fn what_plays_is_shown_and_follows_what_is_pressed(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit_material::init(cx);
        });
        let (app, cx) =
            cx.add_window_view(|window, cx| SomeApp::new(sample::services(), window, cx));
        app.update(cx, |app, cx| {
            assert_eq!(app.shown(), None);
            // Nothing plays that could be played on.
            app.press(Press::Next, cx);
            app.press(Press::To(20.), cx);
            assert_eq!(app.shown(), None);
            app.play_songs(&sample::songs(2), 0, None, cx);
        });
        cx.run_until_parked();
        let title = |index| Some(SharedString::from(sample::a_song(index).title));
        app.update(cx, |app, cx| {
            let (shown, second) = app.shown().unwrap();
            assert!(shown.is_song && shown.has_next && shown.playing);
            assert_eq!((Some(shown.title), second), (title(0), 0.));
            app.press(Press::Pause, cx);
            app.press(Press::Pause, cx);
            assert!(!app.shown().unwrap().0.playing);
            app.press(Press::Play, cx);
            app.press(Press::To(20.), cx);
            let (shown, second) = app.shown().unwrap();
            assert_eq!((shown.playing, second), (true, 20.));
            app.press(Press::Next, cx);
        });
        cx.run_until_parked();
        app.update(cx, |app, cx| {
            let (shown, _) = app.shown().unwrap();
            assert_eq!((Some(shown.title), shown.has_next), (title(1), false));
            app.press(Press::Previous, cx);
            assert_eq!(app.shown().map(|(shown, _)| shown.title), title(0));
            app.play_video(sample::a_video(1), cx);
        });
        cx.run_until_parked();
        app.update(cx, |app, cx| {
            let (shown, _) = app.shown().unwrap();
            assert!(!shown.is_song && !shown.has_next);
            assert_eq!(shown.title, SharedString::from(sample::a_video(1).title));
            app.press(Press::To(30.), cx);
            assert_eq!(app.shown().unwrap().1, 30.);
            // Shown as it is where it plays: a live stream has no end to go to.
            app.play_video(
                some_core::youtube::Video {
                    live: true,
                    ..sample::a_video(2)
                },
                cx,
            );
            app.press(Press::To(30.), cx);
            let (shown, second) = app.shown().unwrap();
            assert_eq!((shown.length, second), (0., 0.));
        });
    }
}
