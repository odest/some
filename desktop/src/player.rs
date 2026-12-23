//! Plays sound and video with mpv, on a thread of its own. Nothing here makes the caller wait.

mod frames;
mod mpv;
mod still;

use std::{
    ffi::c_void,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

use gpui_kit::SharedTexture;
use serde::Deserialize;

use frames::{Frames, Newest, Pixels};
use mpv::{Event, Mpv, Renderer, Value};

use crate::tracks::About;
pub use still::still;

/// How it is with what plays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    /// Nothing is open.
    #[default]
    Idle,
    /// It is being opened, and nothing of it was seen or heard yet.
    Opening,
    /// It plays, or would if it weren't paused.
    Ready,
    /// It has caught up with what was loaded, or looks for the place it was sent to.
    Waiting,
    Ended,
    /// It can't be played, or not any further.
    Failed,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    pub state: State,
    /// In seconds, as everything here
    pub position: f64,
    /// Not known for a while, and never for live streams
    pub length: Option<f64>,
    /// Up to where it is loaded
    pub loaded: f64,
    /// From where on parts are missing because they couldn't be loaded
    pub broken: Option<f64>,
    /// How many bits a second came in while it was loading
    pub rate: Option<f64>,
    /// How many channels of sound it plays, which is none without a sound track or a speaker
    pub channels: u32,
    /// The sound tracks and the subtitles that are in it
    pub tracks: Arc<[Track]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrackKind {
    Audio,
    Sub,
    #[serde(other)]
    Other,
}

/// A sound track or the subtitles in what is open.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Track {
    #[serde(rename = "type")]
    pub kind: TrackKind,
    /// Tells it apart from others of its kind
    pub id: i64,
    #[serde(rename = "selected")]
    pub picked: bool,
    #[serde(rename = "lang")]
    pub language: Option<String>,
    pub title: Option<String>,
    #[serde(rename = "demux-channel-count")]
    pub channels: Option<u32>,
}

impl Track {
    /// What its name is made of.
    pub fn about(&self) -> About {
        About {
            language: self.language.clone(),
            title: self.title.clone(),
            channels: self.channels,
            original: false,
        }
    }
}

/// What to play, and how.
#[derive(Clone, Debug, Default)]
pub struct Media {
    /// A file, the address of an HLS list, or its text
    pub source: String,
    /// Where to start, or `None` for the start, which for a live stream is what happens now
    pub start: Option<f64>,
    pub paused: bool,
    pub speed: f32,
    /// Whether it starts over at its end
    pub repeats: bool,
    /// The text of WebVTT subtitles
    pub subtitles: Option<String>,
}

enum Order {
    Open(Media),
    Close,
    Pause(bool),
    Seek(f64),
    Speed(f32),
    Subtitles(Option<String>),
    Pick(TrackKind, Option<i64>),
    /// How large to draw the video, or `None` while nobody sees it
    Show(Option<Pixels>),
    Fill(bool),
}

/// Wakes the player's thread.
#[derive(Default)]
struct Signal {
    raised: Mutex<bool>,
    changed: Condvar,
}

impl Signal {
    fn raise(&self) {
        *self.raised.lock().unwrap() = true;
        self.changed.notify_one();
    }

    fn wait(&self, time: Duration) {
        let raised = self.raised.lock().unwrap();
        let (mut raised, _) = self
            .changed
            .wait_timeout_while(raised, time, |raised| !*raised)
            .unwrap();
        *raised = false;
    }
}

unsafe extern "C" fn wake(signal: *mut c_void) {
    // SAFETY: the thread gives its `Shared`'s signal, which outlives mpv.
    unsafe { &*signal.cast::<Signal>() }.raise();
}

#[derive(Default)]
struct Shared {
    signal: Signal,
    orders: Mutex<Vec<Order>>,
    status: Mutex<Status>,
    newest: Newest,
    /// How often something was opened or closed, which says whether a frame is of what is open now
    turn: AtomicU64,
    stop: AtomicBool,
}

/// Plays one thing at a time. Dropping it ends the playback.
pub struct Player {
    shared: Arc<Shared>,
    /// Receives a message when there is a new frame or the status changed.
    pub changes: async_channel::Receiver<()>,
}

impl Player {
    /// A player for video. `adapter` is the name of the graphics card the window is drawn with.
    pub fn video(adapter: String) -> Self {
        Self::start(Some(adapter))
    }

    /// A player that is only heard.
    pub fn sound() -> Self {
        Self::start(None)
    }

    fn start(adapter: Option<String>) -> Self {
        let shared = Arc::new(Shared::default());
        let (tell, changes) = async_channel::bounded(1);
        let thread = std::thread::Builder::new().name("player".into()).spawn({
            let shared = shared.clone();
            move || {
                if let Err(error) = run(&shared, adapter, &tell) {
                    log::error!("the player stopped: {error}");
                    shared.status.lock().unwrap().state = State::Failed;
                    tell.try_send(()).ok();
                }
            }
        });
        if let Err(error) = thread {
            log::error!("the player has no thread: {error}");
            shared.status.lock().unwrap().state = State::Failed;
        }
        Self { shared, changes }
    }

    fn order(&self, order: Order) {
        self.shared.orders.lock().unwrap().push(order);
        self.shared.signal.raise();
    }

    pub fn open(&self, media: Media) {
        *self.shared.status.lock().unwrap() = Status {
            state: State::Opening,
            position: media.start.unwrap_or_default(),
            ..Status::default()
        };
        self.shared.turn.fetch_add(1, Relaxed);
        self.order(Order::Open(media));
    }

    pub fn close(&self) {
        *self.shared.status.lock().unwrap() = Status::default();
        self.shared.turn.fetch_add(1, Relaxed);
        self.order(Order::Close);
    }

    pub fn pause(&self, paused: bool) {
        self.order(Order::Pause(paused));
    }

    pub fn seek(&self, position: f64) {
        let mut status = self.shared.status.lock().unwrap();
        status.position = position;
        if matches!(status.state, State::Ready | State::Ended) {
            status.state = State::Waiting;
        }
        drop(status);
        self.order(Order::Seek(position));
    }

    pub fn speed(&self, speed: f32) {
        self.order(Order::Speed(speed));
    }

    /// Shows these WebVTT subtitles in place of others, or none.
    pub fn subtitles(&self, subtitles: Option<String>) {
        self.order(Order::Subtitles(subtitles));
    }

    /// Plays the sound track or shows the subtitles with this ID, or none.
    pub fn pick(&self, kind: TrackKind, id: Option<i64>) {
        self.order(Order::Pick(kind, id));
    }

    /// How large the video is drawn, in the screen's pixels, or `None` while nobody sees it.
    pub fn show(&self, size: Option<Pixels>) {
        self.order(Order::Show(size));
    }

    /// Whether the video fills what it is drawn in and is cut off at two sides, rather than being
    /// there as a whole. Subtitles stay in sight.
    pub fn fill(&self, fills: bool) {
        self.order(Order::Fill(fills));
    }

    pub fn status(&self) -> Status {
        self.shared.status.lock().unwrap().clone()
    }

    /// The newest frame, if there is one that wasn't taken yet.
    pub fn frame(&self) -> Option<Arc<SharedTexture>> {
        let (turn, frame) = self.shared.newest.lock().unwrap().take()?;
        // One can still arrive after another video was opened.
        (turn == self.shared.turn.load(Relaxed)).then_some(frame)
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        // The thread ends by itself. Waiting for it would hold up the window.
        self.shared.stop.store(true, Relaxed);
        self.shared.signal.raise();
    }
}

const POSITION: u64 = 1;
const LENGTH: u64 = 2;
const STARVED: u64 = 3;
const ENDED: u64 = 4;
const LOADED: u64 = 5;
const RATE: u64 = 6;
const CHANNELS: u64 = 7;
const TRACKS: u64 = 8;
/// The commands sent that are answered with [`Event::Done`] start at this number.
const COMMANDS: u64 = 100;

/// How many of mpv's warnings are written down for each thing it plays. Without a connection it
/// has one for every part.
const MOST_WARNINGS: u32 = 20;

/// How long a new size has to stay before frames are drawn in it, so that dragging the window's
/// edge doesn't make new textures all the time.
const SIZE_RESTS: Duration = Duration::from_millis(80);

/// A video's output, which goes before the mpv it draws.
struct Output {
    renderer: Renderer,
    frames: Frames,
    /// The size asked for last, and when it was
    asked: Option<(Pixels, Instant)>,
    /// Whether frames went by without being drawn
    missed: bool,
    /// Whether there is anything to see: mpv would draw black.
    filled: bool,
}

/// How far opening a file is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Opening {
    /// The command to open it was sent under this number.
    Sent(u64),
    /// mpv has let go of what was open before and is at work on it.
    Started,
    /// Its tracks are known.
    #[default]
    Done,
}

/// What mpv told last.
#[derive(Default)]
struct Tracker {
    /// How often something was opened or closed
    turn: u64,
    /// The number of the last command sent
    sent: u64,
    opening: Opening,
    /// Whether something was seen or heard since it opened
    started: bool,
    /// Where to go once it is open
    wanted: Option<f64>,
    /// The last seek, until mpv took it
    seeking: Option<u64>,
    /// Whether mpv is on its way to where the last seek goes
    travelling: bool,
    failed: bool,
    /// How many warnings came since it opened
    warnings: u32,
    subtitles: Option<String>,
    broken: Option<f64>,
    position: Option<f64>,
    length: Option<f64>,
    loaded: Option<f64>,
    rate: Option<f64>,
    channels: u32,
    tracks: Arc<[Track]>,
    starved: bool,
    ended: bool,
}

fn run(
    shared: &Arc<Shared>,
    adapter: Option<String>,
    tell: &async_channel::Sender<()>,
) -> Result<(), String> {
    let fonts = fonts();
    let mut options = vec![
        ("idle", "yes"),
        ("ytdl", "no"),
        ("osd-level", "0"),
        ("load-scripts", "no"),
        ("audio-client-name", "Some"),
        // The last frame stays when it ends, and playing on is a seek away.
        ("keep-open", "yes"),
        ("keep-open-pause", "no"),
        // An HLS list handed over as text doesn't look like something from the network.
        ("cache", "yes"),
        ("cache-secs", "60"),
        ("demuxer-max-bytes", "96MiB"),
        ("demuxer-max-back-bytes", "32MiB"),
        (
            "demuxer-lavf-o",
            "protocol_whitelist=[file,http,https,tcp,tls,crypto,data],seg_max_retry=2",
        ),
        ("network-timeout", "20"),
        ("user-agent", some_core::youtube::YouTube::STREAM_AGENT),
    ];
    if adapter.is_some() {
        options.extend([
            ("vo", "libmpv"),
            ("hwdec", "d3d11va"),
            ("video-timing-offset", "0"),
            ("sub-auto", "no"),
            // As on the phone, only those a file wants shown start by themselves.
            ("subs-match-os-language", "no"),
            // What is picked is only for the video that plays.
            ("reset-on-next-file", "aid,sid"),
            // White on a dark box, as on the phone.
            ("sub-font", "Roboto"),
            ("sub-fonts-dir", &fonts),
            ("sub-font-size", "38"),
            ("sub-margin-y", "58"),
            ("sub-border-style", "background-box"),
            ("sub-back-color", "#99000000"),
            ("sub-outline-size", "0"),
            ("sub-shadow-offset", "4"),
        ]);
    } else {
        options.extend([("vid", "no"), ("audio-display", "no"), ("sid", "no")]);
    }
    let mpv = Mpv::new(&options)?;
    let signal = (&raw const shared.signal).cast_mut().cast();
    // SAFETY: `shared` outlives `mpv`.
    unsafe { mpv.on_events(wake, signal) };
    mpv.watch_number(POSITION, c"time-pos")?;
    mpv.watch_number(LENGTH, c"duration")?;
    mpv.watch_flag(STARVED, c"paused-for-cache")?;
    mpv.watch_flag(ENDED, c"eof-reached")?;
    mpv.watch_number(LOADED, c"demuxer-cache-time")?;
    mpv.watch_number(RATE, c"cache-speed")?;
    mpv.watch_number(CHANNELS, c"audio-out-params/channel-count")?;
    mpv.watch_text(TRACKS, c"track-list")?;
    let mut output = match adapter {
        Some(adapter) => {
            let frames = Frames::new(&adapter).map_err(|error| error.to_string())?;
            // SAFETY: `shared` outlives the renderer.
            let renderer = unsafe { Renderer::new(&mpv, &frames.device, wake, signal) }?;
            Some(Output {
                renderer,
                frames,
                asked: None,
                missed: false,
                filled: false,
            })
        }
        None => None,
    };

    let mut tracker = Tracker::default();
    let mut told = Status::default();
    while !shared.stop.load(Relaxed) {
        shared.signal.wait(Duration::from_millis(200));
        let orders = std::mem::take(&mut *shared.orders.lock().unwrap());
        for order in orders {
            tracker.follow(order, &mpv, output.as_mut())?;
        }
        while let Some(event) = mpv.event() {
            tracker.note(event, &mpv)?;
        }
        {
            let mut status = shared.status.lock().unwrap();
            // An open or a seek that was ordered meanwhile already says where it goes.
            if shared.orders.lock().unwrap().is_empty() {
                tracker.tell(&mut status);
            }
        }
        let drawn = match &mut output {
            Some(output) => output.draw(&tracker, &shared.newest)?,
            None => false,
        };
        let status = shared.status.lock().unwrap().clone();
        let moved = (status.position * 4.).floor() != (told.position * 4.).floor();
        let changed = status.state != told.state
            || status.length != told.length
            || status.tracks != told.tracks;
        if drawn || moved || changed {
            told = status;
            tell.try_send(()).ok();
        }
    }
    Ok(())
}

/// The folder with the font of subtitles. mpv only takes it from a file.
fn fonts() -> String {
    const FONT: &[u8] = include_bytes!("../assets/fonts/Roboto-Regular.ttf");
    let folder = dirs::cache_dir().unwrap_or_else(std::env::temp_dir);
    let folder = folder.join("Some").join("fonts");
    let path = folder.join("Roboto-Regular.ttf");
    let known = std::fs::metadata(&path).is_ok_and(|about| about.len() == FONT.len() as u64);
    if !known {
        let written = std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(&path, FONT));
        if let Err(error) = written {
            log::warn!("subtitles have another font: {error}");
        }
    }
    folder.to_string_lossy().into_owned()
}

/// Says whether what opens next is an HLS list. Without a name FFmpeg doesn't take the text of one
/// for it, and mpv would then play the first address in it: the picture without its sound. Subtitles
/// are opened the same way, so it only holds until the video is open.
fn expect_list(mpv: &Mpv, is_list: bool) -> Result<(), String> {
    let (demuxer, format) = if is_list { ("lavf", "hls") } else { ("", "") };
    mpv.set("demuxer", demuxer)?;
    mpv.set("demuxer-lavf-format", format)
}

impl Tracker {
    /// Forgets all about what was open.
    fn reset(&mut self) {
        *self = Self {
            turn: self.turn + 1,
            sent: self.sent + 1,
            // The speakers can stay open from one to the next, and then mpv says nothing new of them.
            // It doesn't of the tracks either if the next has the same.
            channels: self.channels,
            tracks: self.tracks.clone(),
            ..Self::default()
        };
    }

    fn follow(
        &mut self,
        order: Order,
        mpv: &Mpv,
        output: Option<&mut Output>,
    ) -> Result<(), String> {
        let word = |on: bool| if on { "yes" } else { "no" };
        match order {
            Order::Open(media) => {
                self.reset();
                let number = COMMANDS + self.sent;
                self.opening = Opening::Sent(number);
                self.subtitles = media.subtitles;
                mpv.set("pause", word(media.paused))?;
                mpv.set("speed", media.speed)?;
                mpv.set("loop-file", if media.repeats { "inf" } else { "no" })?;
                mpv.set(
                    "start",
                    media.start.map_or("none".into(), |at| at.to_string()),
                )?;
                let is_text = media.source.starts_with("#EXTM3U");
                expect_list(mpv, is_text || media.source.contains(".m3u8"))?;
                let source = if is_text {
                    format!("memory://{}", media.source)
                } else {
                    media.source
                };
                mpv.command(number, &["loadfile", &source, "replace"])?;
                if let Some(output) = output {
                    output.filled = false;
                    output.missed = false;
                }
            }
            Order::Close => {
                self.reset();
                mpv.command(0, &["stop"])?;
                if let Some(output) = output {
                    output.filled = false;
                    output.missed = false;
                }
            }
            Order::Pause(paused) => mpv.set("pause", word(paused))?,
            Order::Seek(position) if self.opening == Opening::Done => self.seek(position, mpv)?,
            // mpv takes no seek yet.
            Order::Seek(position) => self.wanted = Some(position),
            Order::Speed(speed) => mpv.set("speed", speed)?,
            Order::Fill(fills) => mpv.set("panscan", u8::from(fills))?,
            Order::Subtitles(subtitles) => {
                self.subtitles = subtitles;
                if self.opening == Opening::Done {
                    self.show_subtitles(mpv)?;
                }
            }
            Order::Pick(kind, id) => {
                let property = if kind == TrackKind::Audio {
                    "aid"
                } else {
                    "sid"
                };
                mpv.set(property, id.map_or("no".into(), |id| id.to_string()))?;
            }
            Order::Show(size) => {
                if let Some(output) = output {
                    output.asked = size.map(|size| (size, Instant::now()));
                }
            }
        }
        Ok(())
    }

    fn seek(&mut self, position: f64, mpv: &Mpv) -> Result<(), String> {
        self.sent += 1;
        self.seeking = Some(COMMANDS + self.sent);
        self.travelling = true;
        mpv.command(
            COMMANDS + self.sent,
            &["seek", &position.to_string(), "absolute+exact"],
        )
    }

    fn show_subtitles(&self, mpv: &Mpv) -> Result<(), String> {
        mpv.command(0, &["sub-remove"])?;
        if let Some(subtitles) = &self.subtitles {
            mpv.command(0, &["sub-add", &format!("memory://{subtitles}"), "select"])?;
        }
        Ok(())
    }

    fn note(&mut self, event: Event, mpv: &Mpv) -> Result<(), String> {
        let number = |value| match value {
            Value::Number(number) => Some(number),
            _ => None,
        };
        match event {
            Event::Property(POSITION, value) => self.position = number(value),
            Event::Property(LENGTH, value) => self.length = number(value),
            Event::Property(LOADED, value) => self.loaded = number(value),
            Event::Property(RATE, value) => {
                // Nothing comes in once enough is loaded, which says nothing of the connection.
                if let Some(bytes) = number(value).filter(|bytes| *bytes > 0.) {
                    self.rate = Some(bytes * 8.);
                }
            }
            Event::Property(CHANNELS, value) => {
                self.channels = number(value).unwrap_or_default() as u32;
            }
            Event::Property(STARVED, value) => self.starved = value == Value::Flag(true),
            Event::Property(ENDED, value) => self.ended = value == Value::Flag(true),
            Event::Property(TRACKS, Value::Text(list)) => {
                let list: Vec<Track> = serde_json::from_str(&list)
                    .inspect_err(|error| log::warn!("mpv's tracks can't be read: {error}"))
                    .unwrap_or_default();
                let list = list
                    .into_iter()
                    .filter(|track| track.kind != TrackKind::Other);
                self.tracks = list.collect();
            }
            Event::Property(..) => {}
            Event::Done(number) => {
                if self.opening == Opening::Sent(number) {
                    self.opening = Opening::Started;
                }
                if self.seeking == Some(number) {
                    self.seeking = None;
                }
            }
            Event::Loaded if self.opening == Opening::Started => {
                self.opening = Opening::Done;
                expect_list(mpv, false)?;
                if self.subtitles.is_some() {
                    self.show_subtitles(mpv)?;
                }
                if let Some(position) = self.wanted.take() {
                    self.seek(position, mpv)?;
                }
            }
            Event::Restarted if self.opening == Opening::Done && self.seeking.is_none() => {
                self.started = true;
                self.travelling = false;
            }
            Event::Loaded | Event::Restarted | Event::Ended => {}
            Event::Failed(error) if !matches!(self.opening, Opening::Sent(_)) => {
                log::warn!("couldn't play: {error}");
                self.failed = true;
            }
            Event::Failed(_) => {}
            Event::Warning { from, text } => {
                self.warnings += 1;
                if self.warnings <= MOST_WARNINGS {
                    // Addresses say where the user is.
                    let text = text.split("http").next().unwrap_or_default();
                    log::warn!("mpv/{from}: {text}");
                }
                if text.contains("failed too many times, skipping")
                    && !matches!(self.opening, Opening::Sent(_))
                {
                    let at = self.loaded.or(self.position).unwrap_or_default();
                    self.broken.get_or_insert(at);
                }
            }
        }
        Ok(())
    }

    /// Tells `status` how it is now.
    fn tell(&self, status: &mut Status) {
        if status.state == State::Idle {
            return;
        }
        if self.failed {
            status.state = State::Failed;
            return;
        }
        status.broken = self.broken;
        status.rate = self.rate;
        status.channels = self.channels;
        if self.opening != Opening::Done {
            return;
        }
        status.length = self.length;
        status.tracks = self.tracks.clone();
        status.loaded = self.loaded.unwrap_or_default();
        // Where it is, is told a moment after it starts, which matters for a live stream.
        if !self.started || (self.position.is_none() && !self.ended) {
            return;
        }
        if let Some(position) = self.position.filter(|_| !self.travelling) {
            status.position = position;
        }
        status.state = if self.travelling || self.starved {
            State::Waiting
        } else if self.ended {
            State::Ended
        } else {
            State::Ready
        };
    }
}

impl Output {
    /// Draws the frame that is due, or the last one in a new size, and says whether it did.
    fn draw(&mut self, tracker: &Tracker, newest: &Newest) -> Result<bool, String> {
        let due = self.renderer.has_frame();
        let Some((size, asked)) = self.asked.filter(|_| tracker.opening == Opening::Done) else {
            if due {
                self.renderer.skip()?;
                self.missed = true;
                self.filled = true;
            }
            return Ok(false);
        };
        let resize = size != self.frames.size()
            && (self.frames.size() == (0, 0) || asked.elapsed() > SIZE_RESTS);
        if resize {
            self.frames
                .resize(size)
                .map_err(|error| error.to_string())?;
        }
        if !due && !((resize || self.missed) && self.filled) {
            return Ok(false);
        }
        self.filled = true;
        self.missed = false;
        self.frames.draw(&self.renderer, tracker.turn, newest)?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;
    use some_core::{
        Http,
        youtube::{Stream, YouTube},
    };

    /// Plays without a window, on any graphics card.
    struct Trial {
        player: Player,
        since: Instant,
        frames: usize,
    }

    impl Trial {
        fn new() -> Self {
            let player = Player::video(frames::any_adapter());
            player.show(Some((1280, 720)));
            Self {
                player,
                since: Instant::now(),
                frames: 0,
            }
        }

        /// Plays on until `done`, and says how long that took.
        fn until(&mut self, what: &str, done: impl Fn(&Status) -> bool) -> f64 {
            let start = Instant::now();
            loop {
                let status = self.player.status();
                self.frames += self.player.frame().is_some() as usize;
                if done(&status) {
                    let time = start.elapsed().as_secs_f64();
                    println!(
                        "{:6.2} s: {what} after {time:.2} s, {} frames, {status:?}",
                        self.since.elapsed().as_secs_f64(),
                        self.frames
                    );
                    return time;
                }
                assert!(start.elapsed().as_secs() < 30, "{what}: {status:?}");
                std::thread::sleep(Duration::from_millis(4));
            }
        }

        fn play_for(&mut self, seconds: f64) {
            let end = self.player.status().position + seconds;
            self.until("played on", |status| {
                status.position >= end || status.state == State::Ended
            });
        }

        /// Goes to `position` and sees that it plays on from there.
        fn go_to(&mut self, position: f64) {
            self.player.seek(position);
            self.until(&format!("went to {position}"), |status| {
                status.state == State::Ready
            });
            let at = self.player.status().position;
            assert!((at - position).abs() < 1.5, "went to {at}");
            self.play_for(1.5);
            assert!(self.player.status().channels > 0, "there is no sound");
        }
    }

    fn stream(id: &str) -> Stream {
        YouTube::new(Http::default(), "US").stream(id).unwrap()
    }

    #[test]
    #[ignore = "needs libmpv, and a video at SOME_VIDEO"]
    fn a_file_plays_from_anywhere() {
        let mut trial = Trial::new();
        trial.player.open(Media {
            source: std::env::var("SOME_VIDEO").expect("a video's path"),
            speed: 1.,
            ..Media::default()
        });
        trial.until("opened", |status| status.state == State::Ready);
        trial.play_for(1.5);
        let length = trial.player.status().length.expect("a length");
        trial.go_to((length / 2.).floor());
        trial.player.show(Some((640, 360)));
        trial.player.pause(true);
        std::thread::sleep(Duration::from_millis(500));
        let size = trial
            .player
            .frame()
            .expect("the frame in its new size")
            .size();
        assert_eq!((size.width.0, size.height.0), (640, 360));
        trial.player.pause(false);
        trial.go_to((length - 3.).floor());
        trial.until("ended", |status| status.state == State::Ended);
        trial.go_to(0.);
        assert!(trial.frames > 100, "only {} frames", trial.frames);
    }

    #[test]
    #[ignore = "needs libmpv, asks YouTube"]
    fn a_youtube_video_plays_from_anywhere() {
        let stream = stream("aqz-KE-bpKQ");
        let quality = stream.tracks.at_most(720).unwrap();
        let mut trial = Trial::new();
        trial.player.open(Media {
            source: stream.tracks.list(quality, None),
            speed: 1.,
            ..Media::default()
        });
        trial.until("opened", |status| status.state == State::Ready);
        trial.play_for(6.);
        trial.go_to(317.);
        trial.play_for(4.);
        trial.go_to(630.);
        trial.until("ended", |status| status.state == State::Ended);
        trial.go_to(100.);
        assert_eq!(trial.player.status().broken, None);
    }

    #[test]
    #[ignore = "needs libmpv, asks YouTube"]
    fn a_live_stream_plays_and_goes_back() {
        // None is live forever.
        let id = std::env::var("SOME_LIVE").unwrap_or_else(|_| {
            let live = YouTube::new(Http::default(), "US").live().unwrap();
            live.items[0].id().to_owned()
        });
        println!("{id}");
        let stream = stream(&id);
        assert!(stream.live);
        let quality = stream.tracks.at_most(480).unwrap();
        let mut trial = Trial::new();
        trial.player.open(Media {
            source: stream.tracks.list(quality, None),
            speed: 1.,
            ..Media::default()
        });
        trial.until("opened", |status| status.state == State::Ready);
        let now = trial.player.status().position;
        trial.play_for(6.);
        trial.go_to((now - 600.).max(0.));
        trial.go_to(now);
        trial.play_for(10.);
    }
}
