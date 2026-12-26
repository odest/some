//! The channels the user follows, and what they uploaded last, which Home shows.

use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet, VecDeque},
    path::PathBuf,
    rc::Rc,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use gpui_kit::{prelude::*, *};
use serde::{Deserialize, Serialize};
use some_core::{
    Store, Subscription,
    library::{Library, List},
    read_subscriptions, write_subscriptions,
    youtube::{Channel, Video},
};

use crate::{
    app::SomeApp,
    feeds::away,
    language::texts,
    media::{Items, Media},
    source::Source,
    words,
};

/// What their videos are kept as.
const VIDEOS: &str = "newest";
/// What the file is called that the channels are written to for another app.
const FILE: &str = "subscriptions.csv";

/// How long what a channel uploaded stays fresh, in seconds. YouTube would answer the same sooner.
const FRESH: i64 = 15 * 60;
/// How long a channel's picture is kept before it is asked for again.
const PICTURE_FRESH: i64 = 30 * 24 * 60 * 60;
/// How old a video gets before it isn't shown anymore, as in the mobile app.
const OLDEST: i64 = 13 * 7 * 24 * 60 * 60;
/// How many channels are asked for at once.
const AT_ONCE: usize = 8;
/// After how many pictures those that came are shown and kept. All of them can take a while.
const PICTURES: usize = 40;

/// What was last known of a channel.
#[derive(Clone, Default, Serialize, Deserialize)]
struct Known {
    /// When its videos came, in seconds since 1970
    asked: i64,
    videos: Vec<Video>,
    shorts: Vec<Video>,
    picture: Option<Picture>,
}

/// A channel's picture, which comes apart from its videos.
#[derive(Clone, Serialize, Deserialize)]
struct Picture {
    /// `None` if the channel has none
    url: Option<String>,
    asked: i64,
}

/// What is known of the channels, by their IDs.
type Channels = HashMap<String, Known>;

/// Works on what is known of the channels, away from the window's thread.
#[derive(Clone)]
struct Work {
    subscribed: Arc<[Subscription]>,
    /// `None` until it is read from the disk
    known: Arc<Mutex<Option<Channels>>>,
    source: Arc<dyn Source>,
    cache: Store,
}

/// What there is to show. It crosses threads, so its lists aren't [`Items`] yet.
#[derive(Default)]
struct Found {
    videos: Vec<Media>,
    shorts: Vec<Media>,
    channels: Vec<Media>,
    uploads: HashMap<String, i64>,
}

fn is_fresh(asked: i64, now: i64, long: i64) -> bool {
    (0..long).contains(&(now - asked))
}

impl Work {
    fn known(&self) -> MutexGuard<'_, Option<Channels>> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What there is to show already, whether that is more than the channels themselves, and which
    /// of them are to be asked for.
    fn start(&self) -> (Found, bool, Vec<String>) {
        let mut known = self.known();
        let known = known.get_or_insert_with(|| self.cache.read(VIDEOS));
        let subscribed: HashSet<&str> = self.subscribed.iter().map(|by| by.id.as_str()).collect();
        known.retain(|id, _| subscribed.contains(id.as_str()));
        let now = words::now();
        let old = self.subscribed.iter().filter(|channel| {
            let known = known.get(&channel.id);
            known.is_none_or(|known| !is_fresh(known.asked, now, FRESH))
        });
        let old = old.map(|channel| channel.id.clone()).collect();
        let found = found(&self.subscribed, known, now);
        (found, !known.is_empty(), old)
    }

    /// Asks for what the channel `id` uploaded last, and says whether it came.
    fn ask_videos(&self, id: &str) -> bool {
        let newest = match self.source.newest(id) {
            Ok(newest) => newest,
            Err(error) => {
                log::warn!("couldn't get the videos of {id}: {error}");
                return false;
            }
        };
        let now = words::now();
        let mut known = self.known();
        let channel = known.get_or_insert_default().entry(id.into()).or_default();
        channel.asked = now;
        channel.videos = newest.videos;
        channel.shorts = newest.shorts;
        for list in [&mut channel.videos, &mut channel.shorts] {
            list.retain(|video| !is_old(video, now));
        }
        true
    }

    /// The channels whose picture isn't known or may have changed.
    fn without_picture(&self) -> Vec<String> {
        let now = words::now();
        let known = self.known();
        let old = |known: &Known| {
            let picture = known.picture.as_ref();
            picture.is_none_or(|picture| !is_fresh(picture.asked, now, PICTURE_FRESH))
        };
        let channels = known.iter().flatten();
        let old = channels.filter(|(_, channel)| old(channel));
        old.map(|(id, _)| id.clone()).collect()
    }

    /// Asks for the picture of the channel `id`, and says whether it came.
    fn ask_picture(&self, id: &str) -> bool {
        let url = match self.source.picture(id) {
            Ok(url) => url,
            Err(error) => {
                log::warn!("couldn't get the picture of {id}: {error}");
                return false;
            }
        };
        if let Some(channel) = self.known().get_or_insert_default().get_mut(id) {
            channel.picture = Some(Picture {
                url,
                asked: words::now(),
            });
        }
        true
    }

    /// Keeps what is known, and says what there is to show, unless nothing is known.
    fn end(&self) -> Option<Found> {
        let known = self.known();
        let known = known.as_ref().filter(|known| !known.is_empty())?;
        self.cache.write(VIDEOS, known);
        Some(found(&self.subscribed, known, words::now()))
    }

    /// Drops everything known. What was never read from the disk goes with the next update.
    fn forget(&self) {
        let mut known = self.known();
        if known.as_ref().is_some_and(|known| !known.is_empty()) {
            *known = Some(Channels::default());
            self.cache.write(VIDEOS, &Channels::default());
        }
    }
}

fn is_old(video: &Video, now: i64) -> bool {
    video.published.is_some_and(|time| now - time >= OLDEST)
}

/// The videos and the Shorts of the `subscribed` channels, the newest first, and the channels
/// themselves, the one that uploaded last first.
fn found(subscribed: &[Subscription], known: &Channels, now: i64) -> Found {
    let merged = |of: fn(&Known) -> &Vec<Video>| {
        let mut seen = HashSet::new();
        let mut videos = Vec::new();
        for channel in subscribed {
            let Some(known) = known.get(&channel.id) else {
                continue;
            };
            let picture = known.picture.as_ref().and_then(|known| known.url.clone());
            for video in of(known) {
                if !is_old(video, now) && seen.insert(video.id.as_str()) {
                    videos.push(Video {
                        avatar: picture.clone(),
                        // Some lists leave it out.
                        channel: video.channel.clone().or_else(|| Some(channel.name.clone())),
                        ..video.clone()
                    });
                }
            }
        }
        videos.sort_by_key(|video| std::cmp::Reverse(video.published));
        videos
    };
    let videos = merged(|known| &known.videos);
    let shorts = merged(|known| &known.shorts);
    let mut uploads = HashMap::new();
    for video in videos.iter().chain(&shorts) {
        if let (Some(id), Some(time)) = (&video.channel_id, video.published) {
            let last = uploads.entry(id.clone()).or_insert(time);
            *last = time.max(*last);
        }
    }
    let mut channels: Vec<Channel> = subscribed
        .iter()
        .map(|channel| {
            let picture = known
                .get(&channel.id)
                .and_then(|known| known.picture.clone());
            Channel {
                id: channel.id.clone(),
                name: channel.name.clone(),
                avatar: picture.and_then(|picture| picture.url),
                ..Channel::default()
            }
        })
        .collect();
    channels.sort_by_key(|channel| std::cmp::Reverse(uploads.get(&channel.id).copied()));
    // Shorts don't say when they came out, as on YouTube.
    let short = |video| {
        Media::Video(Video {
            published: None,
            ..video
        })
    };
    Found {
        videos: videos.into_iter().map(Media::Video).collect(),
        shorts: shorts.into_iter().map(short).collect(),
        channels: channels.into_iter().map(Media::Channel).collect(),
        uploads,
    }
}

/// How it is with the videos of the subscriptions.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    /// Nothing is there yet but this share of the channels, once the first one answered
    Loading(Option<f32>),
    Failed,
    Ready {
        /// Whether newer videos are asked for
        updating: bool,
    },
}

/// How it is with the list of channels that is read from a file.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Import {
    #[default]
    None,
    Reading,
    Failed,
}

pub struct Subscriptions {
    /// In the order they were added
    subscribed: Arc<[Subscription]>,
    known: Arc<Mutex<Option<Channels>>>,
    /// The newest first, as the Shorts
    pub videos: Items,
    pub shorts: Items,
    /// The one that uploaded last first
    pub channels: Items,
    uploads: HashMap<String, i64>,
    pub state: State,
    pub import: Import,
    /// When the channels were last asked for, if they were
    asked: Option<Instant>,
    /// Whether this frame shows the videos, and whether the last one did
    drawn: Cell<bool>,
    shown: bool,
    updating: Option<Task<()>>,
    importing: Option<Task<()>>,
}

impl Subscriptions {
    pub fn new(library: &Library) -> Self {
        Self {
            subscribed: library.items(List::Subscriptions).into(),
            known: Arc::default(),
            videos: Items::default(),
            shorts: Items::default(),
            channels: Items::default(),
            uploads: HashMap::new(),
            state: State::Loading(None),
            import: Import::default(),
            asked: None,
            drawn: Cell::default(),
            shown: false,
            updating: None,
            importing: None,
        }
    }

    pub fn len(&self) -> usize {
        self.subscribed.len()
    }

    pub fn is_empty(&self) -> bool {
        self.subscribed.is_empty()
    }

    pub fn holds(&self, id: &str) -> bool {
        self.subscribed.iter().any(|channel| channel.id == id)
    }

    /// When the channel `id` last uploaded something, if that is known.
    pub fn upload(&self, id: &str) -> Option<i64> {
        self.uploads.get(id).copied()
    }

    /// Whether the last frame showed the videos.
    pub fn is_shown(&self) -> bool {
        self.shown
    }

    /// Says that this frame shows the videos.
    pub fn draw(&self) {
        self.drawn.set(true);
    }

    fn show(&mut self, found: Found) {
        self.videos = Items::new(found.videos);
        self.shorts = Items::new(found.shorts);
        self.channels = Items::new(found.channels);
        self.uploads = found.uploads;
    }
}

/// Does `ask` for each of `ids`, a few at once, and counts for how many it worked. `through` hears
/// how many are done.
async fn each(
    work: &Work,
    ids: Vec<String>,
    ask: fn(&Work, &str) -> bool,
    through: impl Fn(usize, &mut AsyncApp) + 'static,
    cx: &mut AsyncApp,
) -> usize {
    struct Shared<F> {
        left: RefCell<VecDeque<String>>,
        done: Cell<usize>,
        worked: Cell<usize>,
        through: F,
    }
    let shared = Rc::new(Shared {
        left: RefCell::new(ids.into()),
        done: Cell::new(0),
        worked: Cell::new(0),
        through,
    });
    let workers: Vec<Task<()>> = (0..AT_ONCE)
        .map(|_| {
            let (work, shared) = (work.clone(), shared.clone());
            cx.spawn(async move |cx| {
                loop {
                    let Some(id) = shared.left.borrow_mut().pop_front() else {
                        return;
                    };
                    let work = work.clone();
                    if away(cx, move || ask(&work, &id)).await {
                        shared.worked.update(|count| count + 1);
                    }
                    shared.done.update(|count| count + 1);
                    (shared.through)(shared.done.get(), cx);
                }
            })
        })
        .collect();
    for worker in workers {
        worker.await;
    }
    shared.worked.get()
}

impl SomeApp {
    /// Follows `channel`, whose videos show on Home from now on.
    pub fn subscribe(&mut self, channel: &Channel, cx: &mut Context<Self>) {
        self.add_subscriptions(
            vec![Subscription {
                id: channel.id.clone(),
                name: channel.name.clone(),
            }],
            cx,
        );
    }

    /// Adds those of `channels` that aren't there yet after the others.
    pub fn add_subscriptions(&mut self, channels: Vec<Subscription>, cx: &mut Context<Self>) {
        let mut subscribed = self.subscriptions.subscribed.to_vec();
        let known = &self.subscriptions;
        subscribed.extend(channels.into_iter().filter(|new| !known.holds(&new.id)));
        self.keep_subscriptions(subscribed, cx);
    }

    /// Stops following `channels`.
    pub fn unsubscribe(&mut self, channels: &[Media], cx: &mut Context<Self>) {
        let mut subscribed = self.subscriptions.subscribed.to_vec();
        subscribed.retain(|known| channels.iter().all(|channel| channel.id() != known.id));
        self.keep_subscriptions(subscribed, cx);
    }

    /// Stops following every channel.
    pub fn remove_subscriptions(&mut self, cx: &mut Context<Self>) {
        self.keep_subscriptions(Vec::new(), cx);
    }

    fn keep_subscriptions(&mut self, channels: Vec<Subscription>, cx: &mut Context<Self>) {
        if channels.len() == self.subscriptions.len() {
            return;
        }
        let gone = self.subscriptions.subscribed.iter().filter(|known| {
            let mut left = channels.iter();
            left.all(|channel| channel.id != known.id)
        });
        let gone: Vec<String> = gone.map(|channel| channel.id.clone()).collect();
        let left = channels.clone();
        self.services.library.write(move |library| {
            library.take(&[List::Subscriptions], &gone);
            library.put(List::Subscriptions, &left);
        });
        self.subscriptions.subscribed = channels.into();
        self.subscriptions.import = Import::None;
        self.update_subscriptions(cx);
    }

    /// Follows `channels` from now on, as another device says.
    pub fn subscriptions_are(&mut self, channels: Vec<Subscription>, cx: &mut Context<Self>) {
        if *self.subscriptions.subscribed != channels[..] {
            self.subscriptions.subscribed = channels.into();
            self.update_subscriptions(cx);
        }
    }

    fn work(&self) -> Work {
        Work {
            subscribed: self.subscriptions.subscribed.clone(),
            known: self.subscriptions.known.clone(),
            source: self.services.source.clone(),
            cache: self.services.cache.clone(),
        }
    }

    /// Asks for the videos as the app starts, and when Home comes back after a while. Called once
    /// in every frame.
    pub fn watch_subscriptions(&mut self, cx: &mut Context<Self>) {
        let list = &mut self.subscriptions;
        let drawn = list.drawn.replace(false);
        let back = !std::mem::replace(&mut list.shown, drawn) && drawn;
        let old = list
            .asked
            .is_none_or(|asked| back && asked.elapsed() > Duration::from_secs(FRESH as u64));
        if old && !self.is_updating() {
            self.update_subscriptions(cx);
        }
    }

    pub fn is_updating(&self) -> bool {
        matches!(
            self.subscriptions.state,
            State::Ready { updating: true } | State::Loading(Some(_))
        )
    }

    /// Shows what is known of the channels, and asks for what they uploaded since. Then asks for
    /// the pictures they lack, which don't come with the videos.
    pub fn update_subscriptions(&mut self, cx: &mut Context<Self>) {
        let work = self.work();
        let list = &mut self.subscriptions;
        list.asked = Some(Instant::now());
        if list.is_empty() {
            list.updating = None;
            list.show(Found::default());
            list.state = State::Loading(None);
            // What is known of channels nobody follows isn't kept.
            cx.background_spawn(async move { work.forget() }).detach();
            return;
        }
        list.updating = Some(cx.spawn(async move |app, cx| {
            let start = work.clone();
            let (found, is_known, old) = away(cx, move || start.start()).await;
            let _ = app.update(cx, |app, cx| {
                app.subscriptions.show(found);
                app.subscriptions.state = if is_known {
                    State::Ready {
                        updating: !old.is_empty(),
                    }
                } else {
                    State::Loading(None)
                };
                cx.notify();
            });
            if !old.is_empty() {
                let (all, weak) = (old.len(), app.clone());
                let through = move |done: usize, cx: &mut AsyncApp| {
                    let _ = weak.update(cx, |app, cx| {
                        if let State::Loading(share) = &mut app.subscriptions.state {
                            *share = Some(done as f32 / all as f32);
                            cx.notify();
                        }
                    });
                };
                let came = each(&work, old, Work::ask_videos, through, cx).await;
                let found = {
                    let work = work.clone();
                    away(cx, move || work.end()).await
                };
                let _ = app.update(cx, |app, cx| {
                    app.end_update(found, cx);
                    if came == 0 && app.subscriptions.state != State::Failed {
                        app.say(texts::home_refresh_failed(), cx);
                    }
                });
            }
            let missing = {
                let work = work.clone();
                away(cx, move || work.without_picture()).await
            };
            for some in missing.chunks(PICTURES) {
                if each(&work, some.to_vec(), Work::ask_picture, |_, _| {}, cx).await > 0 {
                    let work = work.clone();
                    let found = away(cx, move || work.end()).await;
                    let _ = app.update(cx, |app, cx| app.end_update(found, cx));
                }
            }
        }));
    }

    fn end_update(&mut self, found: Option<Found>, cx: &mut Context<Self>) {
        self.subscriptions.state = match found {
            Some(found) => {
                self.subscriptions.show(found);
                State::Ready { updating: false }
            }
            None => State::Failed,
        };
        cx.notify();
    }

    /// Drops what is known of the channels. What is shown stays until it is asked for again.
    pub fn forget_newest(&mut self, cx: &mut Context<Self>) {
        let work = self.work();
        cx.background_spawn(async move { work.forget() }).detach();
        self.say(texts::settings_feed_cleared(), cx);
    }

    /// Lets the user pick a file with channels, and adds those to the subscriptions.
    pub fn import_subscriptions(&mut self, cx: &mut Context<Self>) {
        let files = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(texts::subscriptions_import().into()),
        });
        self.subscriptions.importing = Some(cx.spawn(async move |app, cx| {
            let Ok(Ok(Some(files))) = files.await else {
                return;
            };
            if let Some(file) = files.into_iter().next() {
                let _ = app.update(cx, |app, cx| app.read_subscriptions(file, cx));
            }
        }));
    }

    /// Adds the channels in `file` to the subscriptions.
    pub fn read_subscriptions(&mut self, file: PathBuf, cx: &mut Context<Self>) {
        self.subscriptions.import = Import::Reading;
        cx.notify();
        self.subscriptions.importing = Some(cx.spawn(async move |app, cx| {
            let read = away(cx, move || {
                read_subscriptions(std::fs::File::open(&file)?)
                    .inspect_err(|error| log::warn!("couldn't read {}: {error}", file.display()))
            })
            .await;
            let _ = app.update(cx, |app, cx| {
                match read {
                    Ok(channels) => {
                        app.subscriptions.import = Import::None;
                        app.add_subscriptions(channels, cx);
                    }
                    Err(_) => app.subscriptions.import = Import::Failed,
                }
                cx.notify();
            });
        }));
    }

    /// Lets the user pick where to write the channels for another app to read.
    pub fn export_subscriptions(&mut self, cx: &mut Context<Self>) {
        let folder = dirs::document_dir().unwrap_or_default();
        let file = cx.prompt_for_new_path(&folder, Some(FILE));
        let list = write_subscriptions(&self.subscriptions.subscribed);
        self.subscriptions.importing = Some(cx.spawn(async move |app, cx| {
            let Ok(Ok(Some(file))) = file.await else {
                return;
            };
            let written = away(cx, move || {
                std::fs::write(&file, list)
                    .inspect_err(|error| log::warn!("couldn't write {}: {error}", file.display()))
            })
            .await;
            let _ = app.update(cx, |app, cx| {
                app.say(
                    match written {
                        Ok(()) => texts::settings_subscriptions_exported(),
                        Err(_) => texts::settings_subscriptions_export_failed(),
                    },
                    cx,
                );
                cx.notify();
            });
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{app::Tab, sample, theme};
    use core::prelude::v1::test;

    const DAY: i64 = 24 * 60 * 60;

    fn subscribed(ids: &[&str]) -> Arc<[Subscription]> {
        let channel = |id: &&str| Subscription {
            id: (*id).into(),
            name: id.to_uppercase(),
        };
        ids.iter().map(channel).collect()
    }

    fn a_video(id: &str, channel: &str, published: Option<i64>) -> Video {
        Video {
            id: id.into(),
            channel_id: Some(channel.into()),
            published,
            ..Video::default()
        }
    }

    fn ids(list: &[Media]) -> Vec<&str> {
        list.iter().map(Media::id).collect()
    }

    #[test]
    fn what_channels_uploaded_is_shown_newest_first() {
        let now = 1_000 * DAY;
        let known = |videos, shorts, picture: Option<&str>| Known {
            asked: now,
            videos,
            shorts,
            picture: picture.map(|url| Picture {
                url: Some(url.into()),
                asked: now,
            }),
        };
        let channels = Channels::from([
            (
                "a".to_owned(),
                known(
                    vec![
                        a_video("new", "a", Some(now - DAY)),
                        a_video("old", "a", Some(now - 91 * DAY)),
                        a_video("shared", "a", Some(now - 3 * DAY)),
                    ],
                    vec![],
                    Some("picture"),
                ),
            ),
            (
                "b".to_owned(),
                known(
                    vec![
                        a_video("shared", "a", Some(now - 3 * DAY)),
                        a_video("middle", "b", Some(now - 2 * DAY)),
                    ],
                    vec![a_video("short", "b", Some(now))],
                    None,
                ),
            ),
        ]);
        let found = found(&subscribed(&["none", "a", "b"]), &channels, now);
        assert_eq!(ids(&found.videos), ["new", "middle", "shared"]);
        assert_eq!(
            found.videos[0].video().unwrap().avatar.as_deref(),
            Some("picture")
        );
        assert_eq!(ids(&found.shorts), ["short"]);
        let short = found.shorts[0].video().unwrap();
        assert_eq!(
            short.channel.as_deref(),
            Some("B"),
            "the list leaves it out"
        );
        assert_eq!(found.shorts[0].video().unwrap().published, None);
        // Its Short came last. Nothing is known of the first one.
        assert_eq!(ids(&found.channels), ["b", "a", "none"]);
        assert_eq!(found.uploads["a"], now - DAY);
    }

    #[test]
    fn only_channels_that_arent_fresh_are_asked() {
        let now = words::now();
        let known = |asked| Known {
            asked,
            ..Known::default()
        };
        let work = Work {
            subscribed: subscribed(&["fresh", "stale", "unknown", "ahead"]),
            known: Arc::new(Mutex::new(Some(Channels::from([
                ("fresh".to_owned(), known(now - 60)),
                ("stale".to_owned(), known(now - 16 * 60)),
                // As if the clock was wrong before.
                ("ahead".to_owned(), known(now + DAY)),
                ("left".to_owned(), known(now)),
            ])))),
            source: sample::services().source,
            cache: Store::default(),
        };
        let (_, is_known, old) = work.start();
        assert!(is_known);
        assert_eq!(old, ["stale", "unknown", "ahead"]);
        assert!(!work.known().as_ref().unwrap().contains_key("left"));
        assert!(work.ask_videos("stale"));
        assert!(!work.ask_videos("gone"), "it stays as it was");
        assert_eq!(work.start().2, ["unknown", "ahead"]);
    }

    #[gpui_kit::test]
    fn home_asks_again_when_it_comes_back_after_a_while(cx: &mut TestAppContext) {
        let app = open(cx, &["channel-1"]);
        let show = |tab, cx: &mut TestAppContext| {
            app.update(cx, |app, cx| {
                app.go(tab);
                cx.notify();
            });
            cx.run_until_parked();
        };
        show(Tab::Home, cx);
        assert!(app.read_with(cx, |app, _| app.subscriptions.is_shown()));
        let long_ago = Instant::now().checked_sub(Duration::from_secs(FRESH as u64 + 1));
        app.update(cx, |app, _| app.subscriptions.asked = long_ago);
        show(Tab::Home, cx);
        let asked = |cx: &mut TestAppContext| app.read_with(cx, |app, _| app.subscriptions.asked);
        assert_eq!(asked(cx), long_ago, "not while it is shown");
        show(Tab::Settings, cx);
        assert!(!app.read_with(cx, |app, _| app.subscriptions.is_shown()));
        assert_eq!(asked(cx), long_ago);
        show(Tab::Home, cx);
        assert!(asked(cx) > long_ago);
    }

    fn open(cx: &mut TestAppContext, ids: &[&str]) -> Entity<SomeApp> {
        cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit_material::init(cx);
            theme::init(theme::Mode::Dark, cx);
        });
        let (app, cx) =
            cx.add_window_view(|window, cx| SomeApp::new(sample::services(), window, cx));
        app.update(cx, |app, cx| {
            app.add_subscriptions(subscribed(ids).to_vec(), cx);
        });
        cx.run_until_parked();
        app
    }

    #[gpui_kit::test]
    fn it_fails_only_if_no_channel_answers(cx: &mut TestAppContext) {
        let app = open(cx, &["gone-1", "gone-2"]);
        app.update(cx, |app, cx| {
            assert_eq!(app.subscriptions.state, State::Failed);
            // They are followed all the same.
            assert_eq!(app.subscriptions.channels.len(), 2);
            app.add_subscriptions(subscribed(&["channel-1", "gone-1"]).to_vec(), cx);
        });
        cx.run_until_parked();
        app.update(cx, |app, cx| {
            let list = &app.subscriptions;
            assert_eq!(list.state, State::Ready { updating: false });
            assert_eq!((list.len(), list.videos.len()), (3, 1));
            assert_eq!(list.channels[0].picture(), Some(sample::PICTURE));
            app.remove_subscriptions(cx);
        });
        cx.run_until_parked();
        app.read_with(cx, |app, _| {
            assert!(app.subscriptions.is_empty() && app.subscriptions.videos.is_empty());
        });
    }
}
