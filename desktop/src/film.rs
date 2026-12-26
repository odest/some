//! The open video: loading it, playing it, and what the user picks for it.

use std::{
    cell::Cell,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use gpui_base::slider::{SliderEvent, SliderState, SliderValue};
use gpui_kit::{prelude::*, *};
use serde::{Deserialize, Serialize};
use some_core::{
    Error, Store,
    hls::{Quality, Tracks},
    sponsorblock::Skip,
    youtube::{Chapter, Details, Stream, Video},
};

use crate::{
    app::{Player as Open, SomeApp},
    feeds::away,
    language::texts,
    media::{self, Items},
    player::{Media, Player, State, Status, Track, TrackKind},
};

/// What the places videos were left at are kept as.
const POSITIONS: &str = "positions";
/// What the connection's speed is kept as.
const NETWORK: &str = "network";
/// How many places are kept. The ones left longest ago go beyond that.
const MOST_POSITIONS: usize = 200;
/// A video left before this starts from its beginning anyway.
const LEFT_EARLY: f64 = 5.;
/// How many seconds play before the place is kept again, in case the app doesn't end as it should.
const KEEP_AFTER: f64 = 30.;
/// The buttons' step back and forward.
pub const STEP: f64 = 10.;
/// How far behind what happens now still counts as live.
const LIVE_TOLERANCE: f64 = 10.;
/// How often playing goes on by itself after it broke off, each time after a longer wait.
const TRIES: u32 = 6;
/// The connection's speed until it is known, in bits a second: enough for 720p.
const FIRST_RATE: f64 = 5_000_000.;
/// How long a video that is stuck waits before it goes on in a lower quality.
const PATIENCE: Duration = Duration::from_secs(6);
/// How often it may run out of what was loaded before it does the same.
const MOST_STALLS: u32 = 2;
/// How long after a seek running out still belongs to it.
const SEEK_SETTLES: Duration = Duration::from_secs(5);
/// How long the controls stay without the pointer moving.
const CONTROLS_STAY: Duration = Duration::from_secs(3);

/// How long a skip is offered back.
const OFFER: Duration = Duration::from_secs(3);
/// How long the video is held down before it plays faster.
const HOLD: Duration = Duration::from_millis(500);
/// How fast it plays while it is held down.
const HELD_SPEED: f32 = 2.;
/// How long the address of a stream is used. YouTube takes it for six hours.
const ADDRESS_LASTS: Duration = Duration::from_secs(5 * 3600);
/// How many of those are kept.
const MOST_AHEAD: usize = 8;

/// A stream, and when it was asked for.
pub type Asked = (Instant, Rc<Stream>);

/// Where a video is drawn.
#[derive(Clone, Copy, PartialEq)]
pub struct Place {
    /// In the screen's pixels
    pub size: (u32, u32),
    /// Whether it is cut off to fill that
    pub fills: bool,
}

impl Place {
    fn tell(self, player: &Player) {
        player.show(Some(self.size));
        player.fill(self.fills);
    }
}

/// A frame of a video, on the graphics card.
pub type Picture = Arc<SharedTexture>;

/// The speeds to choose from.
pub const SPEEDS: [f32; 7] = [0.25, 0.5, 1., 1.25, 1.5, 2., 3.];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// The address of its stream is being asked for, or it is being asked for again.
    Loading,
    /// It can't be played. The user can try again.
    Failed,
    Ready,
}

/// Where a video was left.
#[derive(Clone, Serialize, Deserialize)]
pub struct Left {
    key: String,
    seconds: f64,
}

pub struct Film {
    pub video: Video,
    pub phase: Phase,
    /// Where it plays from, once YouTube said
    pub stream: Option<Rc<Stream>>,
    /// When it said so
    asked: Instant,
    /// What is around it, once YouTube said
    pub details: Details,
    /// Where it starts, or `None` for its beginning
    start: Option<f64>,
    /// The parts of it that are skipped, once they are known
    pub skips: Vec<Skip>,
    /// The one that was just skipped, while that is offered back
    pub skipped: Option<Skip>,
    /// Those the user wanted back, which play from then on
    undone: Vec<Skip>,
    /// The videos that play after it
    pub rest: Vec<Video>,
    /// Which of the qualities the user picked, or `None` for the one that suits the connection
    pub quality: Option<usize>,
    /// Which of the qualities plays
    playing_quality: usize,
    /// Which of the sound tracks plays
    pub sound: usize,
    /// Which of the subtitles show, if any do
    pub subtitles: Option<usize>,
    /// Their text
    text: Option<String>,
    pub speed: f32,
    /// Whether it starts over at its end, as a Short does
    repeats: bool,
    pub status: Status,
    /// The frame it is at
    pub frame: Option<Picture>,
    /// Where the seek bar is being dragged to, in percent
    pub scrub: Option<f32>,
    /// How far back a live stream goes, and how far behind its newest part it plays, in seconds
    live: Option<(f64, f64)>,
    /// Since when it waits for more to come in
    stuck: Option<Instant>,
    /// How often it ran out of what was loaded since it was opened
    stalls: u32,
    /// When it was sent somewhere last
    sought: Instant,
    /// The place that was kept last
    kept: f64,
    tries: u32,
    /// Where the last try went on from
    tried_at: f64,
    /// How large it was asked to be drawn, in the screen's pixels
    shown: Cell<Option<Place>>,
    /// When the pointer moved over it last
    pointed: Cell<Instant>,
    /// Waits for it to be held down for long enough
    holding: Option<Task<()>>,
    /// Whether it plays faster because it is held down
    held: bool,
    /// Whether the press that ended last held it down
    was_held: bool,
    player: Option<Player>,
    changes: Option<Task<()>>,
    loading: Option<Task<()>>,
    /// Asks for what is around it, or for the Shorts beside it
    describing: Option<Task<()>>,
    captions: Option<Task<()>>,
    /// Asks for what is to be skipped
    marking: Option<Task<()>>,
    /// Takes away the offer to undo a skip
    offering: Option<Task<()>>,
}

impl Film {
    pub fn new(video: Video) -> Self {
        Self {
            video,
            phase: Phase::Loading,
            stream: None,
            asked: Instant::now(),
            details: Details::default(),
            start: None,
            skips: Vec::new(),
            skipped: None,
            undone: Vec::new(),
            rest: Vec::new(),
            quality: None,
            playing_quality: 0,
            sound: 0,
            subtitles: None,
            text: None,
            speed: 1.,
            repeats: false,
            status: Status::default(),
            frame: None,
            scrub: None,
            live: None,
            stuck: None,
            stalls: 0,
            sought: Instant::now(),
            kept: 0.,
            tries: 0,
            tried_at: 0.,
            shown: Cell::default(),
            pointed: Cell::new(Instant::now()),
            holding: None,
            held: false,
            was_held: false,
            player: None,
            changes: None,
            loading: None,
            describing: None,
            captions: None,
            marking: None,
            offering: None,
        }
    }

    /// The video, to do something with it.
    pub fn media_items(&self) -> Items {
        Items::new(vec![media::Media::Video(Video {
            live: self.is_live(),
            ..self.video.clone()
        })])
    }

    pub fn is_live(&self) -> bool {
        self.stream
            .as_ref()
            .map_or(self.video.live, |stream| stream.live)
    }

    pub fn tracks(&self) -> Option<&Tracks> {
        self.stream.as_ref().map(|stream| &stream.tracks)
    }

    /// The sound tracks or the subtitles that are in it, for a file.
    pub fn inside(&self, kind: TrackKind) -> impl Iterator<Item = &Track> {
        let tracks = match self.video.file {
            Some(_) => &*self.status.tracks,
            None => &[],
        };
        tracks.iter().filter(move |track| track.kind == kind)
    }

    /// The quality that plays.
    pub fn playing_quality(&self) -> Option<&Quality> {
        self.tracks()?.qualities.get(self.playing_quality)
    }

    /// Whether it plays faster because it is held down.
    pub fn is_held(&self) -> bool {
        self.held
    }

    /// Whether the press that a click ends held it down.
    pub fn was_held(&self) -> bool {
        self.was_held
    }

    /// The first and the last second that can be played.
    pub fn span(&self) -> (f64, f64) {
        if let Some((back, _)) = self.live {
            let end = self.status.length.unwrap_or(back);
            return ((end - back).max(0.), end);
        }
        let known = self.stream.as_ref().and_then(|stream| stream.seconds);
        let known = known.or(self.video.seconds).map(|seconds| seconds as f64);
        (0., self.status.length.or(known).unwrap_or(0.))
    }

    /// Where it is, in percent of what can be played.
    pub fn at(&self) -> f32 {
        self.scrub
            .unwrap_or_else(|| self.percent(self.status.position))
    }

    /// Where `second` is, in percent of what can be played.
    pub fn percent(&self, second: f64) -> f32 {
        let (start, end) = self.span();
        if end <= start {
            return 0.;
        }
        (100. * (second - start) / (end - start)).clamp(0., 100.) as f32
    }

    /// The second `percent` of the way through what can be played.
    fn second(&self, percent: f32) -> f64 {
        let (start, end) = self.span();
        start + (end - start) * f64::from(percent) / 100.
    }

    /// The seconds it is in, or that the seek bar is dragged to, counted from where it can be
    /// played from.
    pub fn time(&self) -> f64 {
        let second = self
            .scrub
            .map_or(self.status.position, |percent| self.second(percent));
        (second - self.span().0).max(0.)
    }

    pub fn length(&self) -> f64 {
        let (start, end) = self.span();
        end - start
    }

    /// Whether a live stream plays what happens now.
    pub fn is_at_edge(&self) -> bool {
        let Some((_, behind)) = self.live else {
            return true;
        };
        self.status.position >= self.span().1 - behind - LIVE_TOLERANCE
    }

    /// Whether it has something to show in place of the picture for it.
    pub fn is_seen(&self) -> bool {
        self.frame.is_some()
    }

    /// Whether the user waits for it.
    pub fn is_waiting(&self) -> bool {
        match self.phase {
            Phase::Loading => true,
            Phase::Failed => false,
            Phase::Ready => matches!(self.status.state, State::Opening | State::Waiting),
        }
    }

    pub fn chapters(&self) -> &[Chapter] {
        &self.details.chapters
    }

    /// The chapter it is in, or that the seek bar is dragged to.
    pub fn chapter(&self) -> usize {
        let time = self.time();
        self.chapters()
            .iter()
            .rposition(|chapter| chapter.start as f64 <= time)
            .unwrap_or(0)
    }

    /// The part to skip, as playing came from `before` to `now`. One that was gone into from
    /// elsewhere plays.
    fn reached(&self, before: f64, now: f64) -> Option<Skip> {
        let mut skips = self.skips.iter();
        let skip = skips.find(|skip| before <= skip.start && skip.start < now)?;
        (!self.undone.contains(skip)).then_some(*skip)
    }

    /// The part to skip that `second` is in.
    fn skip_around(&self, second: f64) -> Option<Skip> {
        let mut skips = self.skips.iter();
        let skip = skips.find(|skip| (skip.start..skip.end).contains(&second))?;
        (!self.undone.contains(skip)).then_some(*skip)
    }

    /// Asks for frames for `place`. Called while it is drawn.
    pub fn draw_in(&self, place: Place) {
        let some = place.size.0 > 0 && place.size.1 > 0;
        if some
            && self.shown.replace(Some(place)) != Some(place)
            && let Some(player) = &self.player
        {
            place.tell(player);
        }
    }

    /// Stops drawing frames nobody sees.
    pub fn hide(&self) {
        if self.shown.take().is_some()
            && let Some(player) = &self.player
        {
            player.show(None);
        }
    }

    /// Notes that the pointer moved over it.
    pub fn point(&self) {
        self.pointed.set(Instant::now());
    }

    /// Lets the pointer have rested for as long as the controls stay.
    #[cfg(any(test, feature = "capture"))]
    pub fn rest_pointer(&self) {
        let long_ago = Instant::now().checked_sub(2 * CONTROLS_STAY);
        self.pointed
            .set(long_ago.expect("the computer runs longer"));
    }

    /// Plays `items`, the next part of the playlist that plays, after its others, of which it has
    /// up to `most`. Says whether there is room for more, and more to expect.
    pub fn join(&mut self, items: Vec<media::Media>, most: usize) -> bool {
        let before = self.rest.len();
        let videos = items.into_iter().filter_map(|media| match media {
            media::Media::Video(video) => Some(video),
            _ => None,
        });
        self.rest.extend(videos);
        self.rest.truncate(most);
        self.rest.len() > before && self.rest.len() < most
    }

    /// Whether the pointer has rested for so long that the controls are in the way.
    pub fn is_watched(&self) -> bool {
        self.pointed.get().elapsed() > CONTROLS_STAY
    }

    /// What its place is kept under. Live streams have none to come back to.
    fn key(&self) -> Option<String> {
        if self.is_live() || self.repeats {
            return None;
        }
        Some(match &self.video.file {
            // The same file can be somewhere else next time.
            Some(file) => {
                let name = file.path.file_name()?.to_string_lossy();
                format!("local:{name}:{}", file.size)
            }
            None => format!("youtube:{}", self.video.id),
        })
    }

    /// The best quality for a connection of `rate` bits a second, among those that make sense on
    /// a screen `lines` pixels high.
    fn suitable(&self, rate: f64, lines: u32) -> usize {
        let Some(tracks) = self.tracks() else {
            return 0;
        };
        suitable(tracks, rate, lines)
    }

    /// What the player needs to play it from `start`.
    fn media(&self, start: Option<f64>, paused: bool) -> Option<Media> {
        let source = match (&self.video.file, self.tracks()) {
            (Some(file), _) => file.path.to_string_lossy().into_owned(),
            (None, Some(tracks)) => {
                let quality = tracks.qualities.get(self.playing_quality)?;
                tracks.list(quality, tracks.sounds.get(self.sound))
            }
            (None, None) => return None,
        };
        Some(Media {
            source,
            start,
            paused,
            speed: self.speed,
            repeats: self.repeats,
            subtitles: self.text.clone(),
        })
    }
}

/// The rate a quality needs is what it needs at its worst, so little is left aside.
fn suitable(tracks: &Tracks, rate: f64, lines: u32) -> usize {
    let list = &tracks.qualities;
    // One step sharper than the screen is still seen, unless the screen has that many lines.
    let sharpest = list
        .iter()
        .rposition(|quality| quality.lines() >= lines)
        .unwrap_or(0);
    let first = list
        .iter()
        .position(|quality| quality.lines() <= list[sharpest].lines())
        .unwrap_or(sharpest);
    (first..list.len())
        .find(|index| list[*index].bits as f64 <= rate * 0.9)
        .unwrap_or(list.len().saturating_sub(1))
}

/// For how many seconds a quality of so many `bits` a second loads until it can go on by itself.
fn time_to_load(bits: u64, rate: f64) -> f64 {
    /// What asking for its lists takes
    const ASKING: f64 = 1.5;
    /// Its first part, the one before where it goes on, and the one there, of five seconds each
    const PARTS: f64 = 15.;
    (ASKING + PARTS * bits as f64 / rate).clamp(3., 20.)
}

/// The best quality with at most `lines`, or the lowest there is.
fn at_most(tracks: &Tracks, lines: u32) -> usize {
    let list = &tracks.qualities;
    let best = list.iter().position(|quality| quality.lines() <= lines);
    best.unwrap_or(list.len().saturating_sub(1))
}

/// A slider for the seek bar, which goes from 0 to 100.
pub fn seek_slider(cx: &mut Context<SomeApp>) -> Entity<SliderState> {
    let slider = cx.new(|_| SliderState::new().min(0.).max(100.).step(0.1));
    cx.subscribe(&slider, |app, _, event, cx| {
        let percent = |value: &SliderValue| match value {
            SliderValue::Single(at) | SliderValue::Range(at, _) => *at,
        };
        match event {
            SliderEvent::Change(value) => {
                app.film.scrub = Some(percent(value));
                app.film.point();
                // Without small frames to preview, the video itself follows.
                let previewed = app
                    .film
                    .stream
                    .as_ref()
                    .is_some_and(|stream| stream.storyboard.is_some());
                if app.film.video.file.is_some() && !previewed {
                    app.film.seek(app.film.second(percent(value)));
                }
            }
            SliderEvent::Release(value) => {
                let second = app.film.second(percent(value));
                app.film.scrub = None;
                app.seek(second, cx);
            }
        }
        cx.notify();
    })
    .detach();
    slider
}

impl Film {
    fn seek(&self, second: f64) {
        if let Some(player) = &self.player {
            player.seek(second);
        }
    }
}

/// How long to wait before something is played on for the `tries`th time, unless that is too often.
pub fn rest_before(tries: u32) -> Option<Duration> {
    let wait = Duration::from_secs(1 << tries.min(TRIES)).min(Duration::from_secs(20));
    (tries <= TRIES).then_some(wait)
}

impl SomeApp {
    /// Opens `video` in place of the one before and plays it, and `rest` after it.
    pub fn open_film(
        &mut self,
        video: Video,
        rest: Vec<Video>,
        repeats: bool,
        cx: &mut Context<Self>,
    ) {
        self.leave_film();
        let old = std::mem::replace(&mut self.film, Film::new(video));
        // The player stays: it takes a while to start.
        self.film.player = old.player;
        self.film.changes = old.changes;
        self.film.shown = old.shown;
        self.film.rest = rest;
        self.film.repeats = repeats;
        if repeats && old.repeats {
            // It is picked for all the Shorts.
            self.film.speed = old.speed;
        }
        self.film.start = self.film.key().and_then(|key| {
            let mut known = self.positions.iter();
            known.find(|left| left.key == key).map(|left| left.seconds)
        });
        self.film.status.position = self.film.start.unwrap_or_default();
        self.load_film(cx);
        if self.film.video.file.is_none() {
            if !repeats {
                self.describe_film(cx);
            }
            if self.settings.skips && !self.film.video.live {
                self.mark_film(cx);
            }
        }
    }

    /// Stops the video and keeps where it was.
    pub fn leave_film(&mut self) {
        self.keep_position();
        self.film.loading = None;
        self.film.frame = None;
        if let Some(player) = &self.film.player {
            player.close();
        }
    }

    /// Asks for the video's stream and plays it.
    fn load_film(&mut self, cx: &mut Context<Self>) {
        self.film.phase = Phase::Loading;
        if self.film.video.file.is_some() {
            return self.start_film(cx);
        }
        let id = self.film.video.id.clone();
        // One that didn't play is asked for again.
        self.ahead
            .retain(|(asked, _)| asked.elapsed() < ADDRESS_LASTS && self.film.tries == 0);
        if let Some(known) = self.ahead.iter().find(|(_, stream)| stream.id == id) {
            return self.take_stream(known.clone(), cx);
        }
        let source = self.services.source.clone();
        self.film.loading = Some(cx.spawn(async move |app, cx| {
            let answer = away(cx, move || source.stream(&id)).await;
            let _ = app.update(cx, |app, cx| {
                match answer {
                    Ok(stream) => app.take_stream((Instant::now(), Rc::new(stream)), cx),
                    Err(error) => {
                        log::warn!("couldn't get {}: {error}", app.film.video.id);
                        if app.film.tries > 0 || matches!(error, Error::Refused(_)) {
                            app.try_later(cx);
                        } else {
                            app.film.phase = Phase::Failed;
                        }
                    }
                }
                cx.notify();
            });
        }));
    }

    fn take_stream(&mut self, (asked, stream): Asked, cx: &mut Context<Self>) {
        self.learn(&stream);
        let is_first = self.film.stream.is_none();
        if is_first {
            let most = self.settings.quality;
            self.film.quality = most.map(|lines| at_most(&stream.tracks, lines));
        }
        self.film.stream = Some(stream);
        if self.film.is_live() {
            self.film.skips.clear();
        }
        let start = self.film.start.unwrap_or_default();
        if is_first && let Some(skip) = self.film.skip_around(start) {
            self.skip_part(skip, cx);
        }
        self.film.asked = asked;
        self.film.playing_quality = self
            .film
            .quality
            .unwrap_or_else(|| self.film.suitable(self.rate, self.lines));
        self.start_film(cx);
        if self.film.repeats {
            self.look_ahead(cx);
        }
    }

    /// Asks for the streams of the Shorts beside the open one, which then open sooner.
    fn look_ahead(&mut self, cx: &mut Context<Self>) {
        let known = |id: &str| self.ahead.iter().any(|(_, stream)| stream.id == id);
        let beside = [Some(self.short + 1), self.short.checked_sub(1)];
        let ids: Vec<String> = beside
            .into_iter()
            .filter_map(|index| Some(self.shorts.get(index?)?.id().to_owned()))
            .filter(|id| !known(id))
            .collect();
        let source = self.services.source.clone();
        self.film.describing = Some(cx.spawn(async move |app, cx| {
            for id in ids {
                let source = source.clone();
                let Ok(stream) = away(cx, move || source.stream(&id)).await else {
                    continue;
                };
                let kept = app.update(cx, |app, _| {
                    app.ahead.insert(0, (Instant::now(), Rc::new(stream)));
                    app.ahead.truncate(MOST_AHEAD);
                });
                if kept.is_err() {
                    break;
                }
            }
        }));
    }

    /// Fills in what the list the video was opened from didn't say.
    fn learn(&mut self, stream: &Stream) {
        let video = &mut self.film.video;
        if video.title.is_empty() {
            video.title = stream.title.clone();
        }
        if video.channel.is_none() {
            video.channel = stream.channel.clone();
        }
        if video.channel_id.is_none() {
            video.channel_id = stream.channel_id.clone();
        }
        video.live = stream.live;
        video.seconds = stream.seconds;
    }

    /// Asks for what is around the video.
    fn describe_film(&mut self, cx: &mut Context<Self>) {
        let source = self.services.source.clone();
        let id = self.film.video.id.clone();
        self.film.describing = Some(cx.spawn(async move |app, cx| {
            let answer = away(cx, move || source.details(&id)).await;
            let _ = app.update(cx, |app, cx| {
                let details = match answer {
                    Ok(details) => details,
                    // The video plays without them.
                    Err(error) => {
                        return log::warn!("couldn't get what is around the video: {error}");
                    }
                };
                let video = &mut app.film.video;
                video.avatar = details.avatar.clone().or(video.avatar.take());
                video.views = details.views.or(video.views);
                video.published = details.published.or(video.published);
                app.film.details = details;
                cx.notify();
            });
        }));
    }

    /// Asks for the parts of the video to skip.
    fn mark_film(&mut self, cx: &mut Context<Self>) {
        let source = self.services.source.clone();
        let id = self.film.video.id.clone();
        self.film.marking = Some(cx.spawn(async move |app, cx| {
            let answer = away(cx, move || source.skips(&id)).await;
            let _ = app.update(cx, |app, cx| {
                match answer {
                    Ok(skips) if !app.film.is_live() => app.film.skips = skips,
                    Ok(_) => {}
                    // The video plays on without skipping.
                    Err(error) => log::warn!("couldn't get what to skip: {error}"),
                }
                // Most likely it starts the video, which plays already.
                let position = app.film.status.position;
                if app.film.phase == Phase::Ready
                    && let Some(skip) = app.film.skip_around(position)
                {
                    app.skip_part(skip, cx);
                }
                cx.notify();
            });
        }));
    }

    /// Goes past `skip`, and offers it back for a moment.
    fn skip_part(&mut self, skip: Skip, cx: &mut Context<Self>) {
        self.seek(skip.end, cx);
        self.film.skipped = Some(skip);
        self.film.offering = Some(cx.spawn(async move |app, cx| {
            cx.background_executor().timer(OFFER).await;
            let _ = app.update(cx, |app, cx| {
                app.film.skipped = None;
                cx.notify();
            });
        }));
    }

    /// Goes back to the start of what was just skipped, which plays from now on.
    pub fn undo_skip(&mut self, cx: &mut Context<Self>) {
        if let Some(skip) = self.film.skipped.take() {
            self.film.undone.push(skip);
            self.seek(skip.start, cx);
        }
    }

    /// Skips what SponsorBlock marks from the next video on, or nothing from now on.
    pub fn set_skips(&mut self, on: bool) {
        self.set(|settings| settings.skips = on);
        if !on {
            self.film.marking = None;
            self.film.skips.clear();
            self.film.skipped = None;
        }
    }

    /// Hands the video to the player.
    fn start_film(&mut self, cx: &mut Context<Self>) {
        let start = self.film.start;
        self.film.phase = Phase::Ready;
        self.film.stuck = None;
        self.film.stalls = 0;
        self.film.sought = Instant::now();
        self.film.status = Status {
            state: State::Opening,
            position: start.unwrap_or_default(),
            ..Status::default()
        };
        let Some(media) = self.film.media(start, !self.playing) else {
            self.film.phase = Phase::Failed;
            return;
        };
        let Some(adapter) = self.adapter.clone() else {
            // Nothing plays in tests and pictures of the design.
            self.film.status.state = State::Ready;
            return;
        };
        if self.film.player.is_none() {
            let player = Player::video(adapter);
            if let Some(place) = self.film.shown.get() {
                place.tell(&player);
            }
            let changes = player.changes.clone();
            let window = self.window;
            self.film.player = Some(player);
            self.film.changes = Some(cx.spawn(async move |app, cx| {
                while changes.recv().await.is_ok() {
                    let updated = cx.update_window(window, |_, window, cx| {
                        app.update(cx, |app, cx| app.follow_film(window, cx))
                    });
                    if !matches!(updated, Ok(Ok(()))) {
                        break;
                    }
                }
            }));
        }
        if let Some(player) = &self.film.player {
            player.open(media);
        }
        cx.notify();
    }

    /// Takes over what the player has to show and tell.
    fn follow_film(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(player) = &self.film.player else {
            return;
        };
        let status = player.status();
        if let Some(frame) = player.frame() {
            self.film.frame = Some(frame);
        }
        if status.state == State::Idle {
            return;
        }
        let before = std::mem::replace(&mut self.film.status, status);
        let film = &mut self.film;
        let status = &film.status;
        if status.state == State::Opening {
            // It is opened anew, and a live stream then counts differently.
            film.live = None;
        }

        // While enough is loaded, or all there is, the connection rests, which says nothing of its
        // speed.
        let whole = status.length.is_some_and(|end| status.loaded > end - 15.);
        // It also starts out slow each time, which only counts once the video waits for it.
        let least = if film.stuck.is_some() {
            0.
        } else {
            self.rate / 10.
        };
        if let Some(rate) = status.rate.filter(|rate| *rate > least)
            && status.rate != before.rate
            && !whole
            && status.loaded - status.position < 50.
            && film.video.file.is_none()
        {
            self.rate += (rate - self.rate) * 0.2;
        }
        if film.live.is_none()
            && film.stream.as_ref().is_some_and(|stream| stream.live)
            && status.state == State::Ready
            && let Some(length) = status.length
        {
            film.live = Some((length, length - status.position));
        }
        if status.state == State::Ready && status.position > film.tried_at + 10. {
            film.tries = 0;
        }
        let waits = status.state == State::Waiting && self.playing;
        if waits && before.state == State::Ready && film.sought.elapsed() > SEEK_SETTLES {
            film.stalls += 1;
        }
        film.stuck = waits.then(|| film.stuck.unwrap_or_else(Instant::now));

        let broken = status.broken.is_some_and(|at| status.position >= at - 1.);
        let state = status.state;
        if state == State::Failed || broken {
            self.mend_film(cx);
        } else if state == State::Ended && before.state != State::Ended {
            self.end_film(cx);
        } else {
            self.adapt_film(cx);
        }

        let position = self.film.status.position;
        if state == State::Ready
            && let Some(skip) = self.film.reached(before.position, position)
        {
            self.skip_part(skip, cx);
        }
        if (self.film.status.position - self.film.kept).abs() > KEEP_AFTER {
            self.keep_position();
        }
        if self.film.scrub.is_none() {
            let at = self.film.at();
            self.video_position
                .update(cx, |slider, cx| slider.set_value(at, window, cx));
        }
        cx.notify();
    }

    /// Goes on in another quality where the connection turned out slower or faster.
    fn adapt_film(&mut self, cx: &mut Context<Self>) {
        let film = &self.film;
        if film.quality.is_some() || film.stream.is_none() {
            return;
        }
        let Some(tracks) = film.tracks() else {
            return;
        };
        let lines = |index: usize| tracks.qualities[index].lines();
        let now = film.playing_quality;
        let stuck = film.stuck.is_some_and(|since| since.elapsed() > PATIENCE)
            || film.stalls >= MOST_STALLS;
        let next = if stuck && now + 1 < tracks.qualities.len() {
            film.suitable(self.rate, self.lines).max(now + 1)
        } else if lines(now) < 720
            && film.status.state == State::Ready
            && film.status.loaded - film.status.position > 20.
        {
            // What was loaded is loaded again, which only a blurred picture is worth.
            let better = film.suitable(self.rate * 0.7, self.lines);
            if lines(better) > lines(now) {
                better
            } else {
                now
            }
        } else {
            now
        };
        if next != now {
            log::info!(
                "going on in {} at {:.1} Mbit/s",
                tracks.qualities[next].name(),
                self.rate / 1_000_000.
            );
            self.switch_film(next, cx);
        }
    }

    /// Goes on in the quality at `index`. The one before plays until that has loaded.
    fn switch_film(&mut self, index: usize, cx: &mut Context<Self>) {
        let film = &mut self.film;
        film.playing_quality = index;
        // A live stream has its own way of counting each time it is opened.
        let start = (!film.is_live()).then_some(film.status.position);
        let quality = film.playing_quality();
        let ahead = quality.map(|quality| time_to_load(quality.bits, self.rate));
        let media = film.media(start, !self.playing);
        let (Some(player), Some(media), Some(ahead), Phase::Ready) =
            (&film.player, media, ahead, film.phase)
        else {
            return self.reopen_film(cx);
        };
        player.switch(media, ahead);
        film.stuck = None;
        film.stalls = 0;
        cx.notify();
    }

    /// Plays on from where it is with what is picked now.
    fn reopen_film(&mut self, cx: &mut Context<Self>) {
        // A live stream has its own way of counting each time it is opened.
        self.film.start = (!self.film.is_live()).then_some(self.film.status.position);
        self.film.live = None;
        self.start_film(cx);
    }

    /// Plays on after it broke off, once some time has passed.
    fn mend_film(&mut self, cx: &mut Context<Self>) {
        if self.film.phase == Phase::Loading {
            return;
        }
        let film = &mut self.film;
        film.tried_at = film.status.position;
        film.start = (!film.is_live()).then_some(film.status.position);
        // It would go on asking for parts, and say where it was rather than where it goes.
        if let Some(player) = &film.player {
            player.close();
        }
        self.try_later(cx);
    }

    /// Loads the video again after a while, unless that was tried too often.
    fn try_later(&mut self, cx: &mut Context<Self>) {
        let film = &mut self.film;
        let Some(wait) = rest_before(film.tries + 1).filter(|_| self.playing) else {
            film.phase = Phase::Failed;
            return;
        };
        film.phase = Phase::Loading;
        film.tries += 1;
        log::info!("playing on from {:?} in {wait:?}", film.start);
        film.live = None;
        film.loading = Some(cx.spawn(async move |app, cx| {
            cx.background_executor().timer(wait).await;
            let _ = app.update(cx, |app, cx| app.load_film(cx));
        }));
    }

    /// Tries again what didn't play.
    pub fn retry_film(&mut self, cx: &mut Context<Self>) {
        let position = self.film.status.position;
        self.film.start = Some(position).filter(|at| *at > 0. && !self.film.is_live());
        self.film.tries = 0;
        self.film.live = None;
        // A player that couldn't start gets another chance.
        self.film.player = None;
        self.film.changes = None;
        self.playing = true;
        self.load_film(cx);
        cx.notify();
    }

    fn end_film(&mut self, cx: &mut Context<Self>) {
        self.keep_position();
        if self.film.rest.is_empty() {
            self.playing = false;
        } else {
            let mut rest = std::mem::take(&mut self.film.rest);
            let next = rest.remove(0);
            self.open_film(next, rest, false, cx);
        }
    }

    /// Whether the video, rather than a song, is what plays.
    pub fn has_film(&self) -> bool {
        matches!(self.player, Some(Open::Video | Open::Shorts))
    }

    /// Plays or pauses the open video.
    pub fn play_film(&mut self, playing: bool, cx: &mut Context<Self>) {
        if self.film.phase == Phase::Failed && playing {
            return self.retry_film(cx);
        }
        let expired = self.film.video.file.is_none() && self.film.asked.elapsed() > ADDRESS_LASTS;
        if playing && expired && self.film.phase == Phase::Ready {
            self.film.start = (!self.film.is_live()).then_some(self.film.status.position);
            self.film.live = None;
            return self.load_film(cx);
        }
        if playing && self.film.status.state == State::Ended {
            self.seek(0., cx);
        }
        if let Some(player) = &self.film.player {
            player.pause(!playing);
        }
        if !playing {
            self.keep_position();
        }
    }

    /// Goes to `second` of the video.
    pub fn seek(&mut self, second: f64, cx: &mut Context<Self>) {
        let (start, end) = self.film.span();
        let second = if end > start {
            second.clamp(start, end)
        } else {
            // Its length isn't known yet.
            second.max(0.)
        };
        self.film.status.position = second;
        self.film.sought = Instant::now();
        if self.film.phase == Phase::Loading {
            // Nothing is open yet that could go there.
            self.film.start = Some(second);
            return cx.notify();
        }
        if self.film.status.state == State::Ended {
            self.film.status.state = State::Waiting;
        }
        self.film.seek(second);
        cx.notify();
    }

    /// Plays the video faster once it was held down for a moment.
    pub fn hold_film(&mut self, cx: &mut Context<Self>) {
        self.film.was_held = false;
        if !self.playing || self.film.is_live() || self.film.status.state != State::Ready {
            return;
        }
        self.film.holding = Some(cx.spawn(async move |app, cx| {
            cx.background_executor().timer(HOLD).await;
            let _ = app.update(cx, |app, cx| {
                app.film.held = true;
                app.film.was_held = true;
                if let Some(player) = &app.film.player {
                    player.speed(HELD_SPEED);
                }
                cx.notify();
            });
        }));
    }

    pub fn let_go_of_film(&mut self) {
        self.film.holding = None;
        if std::mem::take(&mut self.film.held)
            && let Some(player) = &self.film.player
        {
            player.speed(self.film.speed);
        }
    }

    /// Goes `seconds` forward, or back.
    pub fn step(&mut self, seconds: f64, cx: &mut Context<Self>) {
        self.film.point();
        self.seek(self.film.status.position + seconds, cx);
    }

    /// Goes to what happens now in a live stream.
    pub fn go_live(&mut self, cx: &mut Context<Self>) {
        if let Some((_, behind)) = self.film.live {
            self.seek(self.film.span().1 - behind, cx);
        }
    }

    pub fn pick_speed(&mut self, speed: f32) {
        self.film.speed = speed;
        if let Some(player) = &self.film.player {
            player.speed(speed);
        }
    }

    /// Plays in the quality `picked`, or in the one that suits the connection.
    pub fn pick_quality(&mut self, picked: Option<usize>, cx: &mut Context<Self>) {
        self.film.quality = picked;
        let next = picked.unwrap_or_else(|| self.film.suitable(self.rate, self.lines));
        if next != self.film.playing_quality {
            self.switch_film(next, cx);
        }
    }

    pub fn pick_sound(&mut self, picked: usize, cx: &mut Context<Self>) {
        if self.film.sound != picked {
            self.film.sound = picked;
            self.reopen_film(cx);
        }
    }

    /// Plays the sound track or shows the subtitles in the file that are at `picked`, or none.
    pub fn pick_inside(&mut self, kind: TrackKind, picked: Option<usize>) {
        let track = picked.and_then(|index| self.film.inside(kind).nth(index));
        if let Some(player) = &self.film.player {
            player.pick(kind, track.map(|track| track.id));
        }
    }

    /// Shows the subtitles `picked`, or none.
    pub fn pick_subtitles(&mut self, picked: Option<usize>, cx: &mut Context<Self>) {
        self.film.subtitles = picked;
        self.film.text = None;
        self.film.captions = None;
        let track = picked.and_then(|index| self.film.tracks()?.subtitles.get(index).cloned());
        let Some(track) = track else {
            if let Some(player) = &self.film.player {
                player.subtitles(None);
            }
            return;
        };
        let source = self.services.source.clone();
        self.film.captions = Some(cx.spawn(async move |app, cx| {
            let answer = away(cx, move || source.subtitles(&track)).await;
            let _ = app.update(cx, |app, cx| {
                match answer {
                    Ok(text) => {
                        app.film.text = Some(text.clone());
                        if let Some(player) = &app.film.player {
                            player.subtitles(Some(text));
                        }
                    }
                    Err(error) => {
                        log::warn!("couldn't get the subtitles: {error}");
                        app.film.subtitles = None;
                        app.say(texts::player_subtitles_error(), cx);
                    }
                }
                cx.notify();
            });
        }));
    }

    /// Keeps where the video is, to play on from there when it is opened again. One played to its
    /// very end starts over.
    pub fn keep_position(&mut self) {
        let status = &self.film.status;
        // Not one that never played.
        if self.film.player.is_none() || matches!(status.state, State::Idle | State::Opening) {
            return;
        }
        self.services.store.write(NETWORK, &self.rate);
        let Some(key) = self.film.key() else {
            return;
        };
        self.positions.retain(|left| left.key != key);
        if status.state != State::Ended && status.position >= LEFT_EARLY {
            let seconds = status.position;
            self.positions.insert(0, Left { key, seconds });
        }
        self.positions.truncate(MOST_POSITIONS);
        self.services.store.write(POSITIONS, &self.positions);
        self.film.kept = status.position;
    }
}

/// The places videos were left at, and the connection's speed in bits a second, as they were last
/// time.
pub fn known(store: &Store) -> (Vec<Left>, f64) {
    let rate: f64 = store.read(NETWORK);
    let rate = if rate > 100_000. { rate } else { FIRST_RATE };
    (store.read(POSITIONS), rate)
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    const LIST: &str = include_str!("../../core/tests/data/master.m3u8");

    #[test]
    fn the_quality_suits_the_connection_and_the_screen() {
        let tracks = Tracks::read(LIST);
        let name = |rate: f64, lines| tracks.qualities[suitable(&tracks, rate, lines)].name();
        assert_eq!(name(100e6, 1080), "1080p60");
        assert_eq!(name(100e6, 2160), "2160p60");
        // Sharper than a screen between two qualities, rather than blurred on it.
        assert_eq!(name(100e6, 900), "1080p60");
        assert_eq!(name(5e6, 1080), "720p60");
        let lowest = tracks.qualities.last().unwrap().name();
        assert_eq!(name(1., 1080), lowest);
        let name = |lines| tracks.qualities[at_most(&tracks, lines)].name();
        assert_eq!(name(720), "720p60");
        assert_eq!(name(1), lowest);
    }

    #[test]
    fn a_quality_gets_the_time_the_connection_needs() {
        assert_eq!(time_to_load(300_000, 100e6), 3.);
        assert_eq!(time_to_load(3_000_000, 5e6), 10.5);
        assert_eq!(time_to_load(14_000_000, 1e6), 20.);
    }

    #[test]
    fn a_live_stream_moves_on_while_it_plays() {
        let mut film = Film::new(Video {
            live: true,
            ..crate::sample::a_video(0)
        });
        film.live = Some((3600., 15.));
        film.status.length = Some(3700.);
        film.status.position = 3685.;
        assert_eq!(film.span(), (100., 3700.));
        assert!(film.is_at_edge());
        assert_eq!(film.time(), 3585.);
        film.status.position = 1900.;
        assert!(!film.is_at_edge());
        assert_eq!(film.at(), 50.);
        film.scrub = Some(25.);
        assert_eq!((film.at(), film.time()), (25., 900.));
    }

    #[test]
    fn only_a_part_that_playing_reaches_is_skipped() {
        let part = |start, end| Skip {
            start,
            end,
            kind: some_core::sponsorblock::Kind::Sponsor,
        };
        let mut film = Film::new(crate::sample::a_video(0));
        film.skips = vec![part(0., 5.), part(60., 95.)];
        assert_eq!(film.reached(59.9, 60.1), Some(part(60., 95.)));
        assert_eq!(film.reached(0., 0.1), Some(part(0., 5.)));
        // Gone to from elsewhere, and back past it.
        assert_eq!(film.reached(70., 70.1), None);
        assert_eq!(film.reached(100., 30.), None);
        assert_eq!(film.skip_around(70.), Some(part(60., 95.)));
        assert_eq!(film.skip_around(95.), None);
        film.undone.push(part(60., 95.));
        assert_eq!(film.reached(59.9, 60.1), None);
        assert_eq!(film.skip_around(70.), None);
    }

    #[gpui_kit::test]
    fn a_skip_can_be_undone(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit_material::init(cx);
        });
        let (app, cx) =
            cx.add_window_view(|window, cx| SomeApp::new(crate::sample::services(), window, cx));
        let left = |app: &mut SomeApp, seconds| {
            app.positions.insert(
                0,
                Left {
                    key: format!("youtube:{}", crate::sample::a_video(1).id),
                    seconds,
                },
            );
        };
        // It was left in the middle of a part from 60 to 95.
        app.update(cx, |app, cx| {
            left(app, 70.);
            app.play_video(crate::sample::a_video(1), cx);
        });
        cx.run_until_parked();
        app.update(cx, |app, cx| {
            assert_eq!(app.film.status.position, 95.);
            assert!(app.film.skipped.is_some());
            app.undo_skip(cx);
            assert_eq!(app.film.status.position, 60.);
            assert!(app.film.skipped.is_none());
            app.play_video(crate::sample::a_video(1), cx);
        });
        cx.run_until_parked();
        assert!(app.read_with(cx, |app, _| app.film.skipped.is_some()));
        cx.executor().advance_clock(OFFER);
        cx.run_until_parked();
        app.update(cx, |app, cx| {
            assert!(app.film.skipped.is_none());
            app.set_skips(false);
            assert!(app.film.skips.is_empty());
            left(app, 70.);
            app.play_video(crate::sample::a_video(1), cx);
        });
        cx.run_until_parked();
        app.read_with(cx, |app, _| {
            assert_eq!(app.film.status.position, 70.);
        });
    }
}
