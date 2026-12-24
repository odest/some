//! What plays, and another version of it that is to take over without a stop.
//!
//! mpv stops for whatever it opens. So the other version is opened in an mpv of its own, paused and
//! a bit ahead, while the one there is plays on. Once that gets there, the other goes on.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use super::{
    LOADS, MOST_REST, Media, Order, Shared, State,
    engine::{Engine, Screen},
};

/// How far ahead it is sent if it comes too late, to where it is loaded already.
const CATCHES_UP_IN: f64 = 1.;
/// How much of what plays stays loaded beyond where the other version takes over.
const SPARE: f64 = 10.;
/// How much of it has to be loaded, so that it doesn't run out at once.
const ENOUGH: f64 = 3.;
/// How long it takes from being told to play until it does.
const STARTS_IN: f64 = 0.015;
/// How long that is waited for.
const STARTS_BY: Duration = Duration::from_millis(600);
/// How long the other version has for loading. A connection too slow for it would never get there.
const PATIENCE: Duration = Duration::from_secs(30);
/// Two versions this close are at the same place.
const NEAR: f64 = 0.1;
/// How far apart the ends of two openings of a live stream can be. They are its last parts.
const LIVE_ENDS: f64 = 30.;
/// How long an mpv has to let go of what it played.
const LEAVES_IN: Duration = Duration::from_secs(5);

/// The other version.
struct Next {
    engine: Engine,
    media: Media,
    since: Instant,
    /// Whether its times are those of what plays
    aligned: bool,
    /// Where it was sent last
    sent: Option<f64>,
    /// How many seconds it has to get ready
    ahead: f64,
    /// When it was told to play, and from where
    started: Option<(Instant, f64)>,
}

pub struct Stage<'a> {
    shared: &'a Arc<Shared>,
    options: Vec<(&'a str, &'a str)>,
    screen: Option<Screen>,
    pub now: Engine,
    next: Option<Next>,
    /// Those that are done, and since when. The picture would stand still until they are gone.
    leaving: Vec<(Engine, Instant)>,
    paused: bool,
    speed: f32,
    fills: bool,
}

impl<'a> Stage<'a> {
    /// `options` are mpv's. Without the name of a graphics card there is only sound.
    pub fn new(
        shared: &'a Arc<Shared>,
        options: Vec<(&'a str, &'a str)>,
        adapter: Option<&str>,
    ) -> Result<Self, String> {
        let screen = match adapter {
            Some(adapter) => Some(Screen::new(adapter)?),
            None => None,
        };
        Ok(Self {
            now: Engine::new(&options, shared, screen.as_ref())?,
            shared,
            options,
            screen,
            next: None,
            leaving: Vec::new(),
            paused: false,
            speed: 1.,
            fills: false,
        })
    }

    pub fn follow(&mut self, order: Order) -> Result<(), String> {
        match &order {
            Order::Switch(media, ahead) => return self.prepare(media.clone(), *ahead),
            Order::Open(media) => {
                self.paused = media.paused;
                self.speed = media.speed;
                self.dismiss()?;
            }
            Order::Close => self.dismiss()?,
            Order::Pause(paused) => self.paused = *paused,
            Order::Speed(speed) => self.speed = *speed,
            Order::Fill(fills) => self.fills = *fills,
            Order::Show(size) => {
                if let Some(screen) = &mut self.screen {
                    screen.ask(*size);
                }
            }
            Order::Seek(_) | Order::Subtitles(_) | Order::Pick(..) => {}
        }
        if let Some(next) = &mut self.next {
            match &order {
                Order::Seek(position) if next.aligned => {
                    if next.started.take().is_some() {
                        next.engine.follow(Order::Pause(true))?;
                    }
                    next.send(*position)?;
                }
                Order::Speed(_) | Order::Fill(_) | Order::Subtitles(_) => {
                    next.engine.follow(order.clone())?;
                }
                _ => {}
            }
        }
        self.now.follow(order)
    }

    /// Opens `media` that many seconds ahead of what plays, or in its place if there is nothing to
    /// play on with.
    fn prepare(&mut self, media: Media, ahead: f64) -> Result<(), String> {
        self.dismiss()?;
        let tracker = &self.now.tracker;
        let Some(here) = tracker.place().filter(|_| tracker.plays()) else {
            return self.replace(media);
        };
        let is_live = media.start.is_none();
        let start = (!is_live).then(|| self.after(here, ahead, &media));
        let mut engine = Engine::new(&self.options, self.shared, self.screen.as_ref())?;
        engine.follow(Order::Fill(self.fills))?;
        engine.follow(Order::Open(Media {
            start,
            paused: true,
            speed: self.speed,
            ..media.clone()
        }))?;
        self.next = Some(Next {
            engine,
            media,
            since: Instant::now(),
            aligned: !is_live,
            sent: start,
            ahead,
            started: None,
        });
        // What plays has enough for now, and leaves the connection to the other.
        self.now.mpv.set("cache-secs", ahead + SPARE)
    }

    /// Where what plays is `seconds` after `here`. While it is paused it stays.
    fn after(&self, here: f64, seconds: f64, media: &Media) -> f64 {
        if self.paused {
            return here;
        }
        let place = here + seconds * f64::from(self.speed);
        match self.now.tracker.length {
            Some(length) if media.repeats && place > length - 1. => 0.,
            Some(length) if media.start.is_some() => place.min(length - 1.).max(here),
            _ => place,
        }
    }

    /// Opens `media` in the place of what plays, where that is.
    fn replace(&mut self, media: Media) -> Result<(), String> {
        let place = self.now.tracker.place();
        let turn = self.now.tracker.turn;
        self.now.follow(Order::Open(Media {
            start: media.start.map(|start| place.unwrap_or(start)),
            paused: self.paused,
            speed: self.speed,
            ..media
        }))?;
        // For the window it is still the same.
        self.now.tracker.turn = turn;
        self.shared.status.lock().unwrap().state = State::Opening;
        Ok(())
    }

    /// Takes note of what there is to know, and lets the other version take over once it is its
    /// turn. Says how long nothing else is to do.
    pub fn go_on(&mut self) -> Result<Duration, String> {
        self.now.listen()?;
        for (engine, _) in &mut self.leaving {
            engine.listen()?;
            engine.pass()?;
        }
        let gone = |(engine, since): &mut (Engine, Instant)| {
            engine.tracker.idle || since.elapsed() > LEAVES_IN
        };
        for (engine, _) in self.leaving.extract_if(.., gone) {
            engine.end(self.shared);
        }

        let Some(next) = &mut self.next else {
            return Ok(MOST_REST);
        };
        next.engine.listen()?;
        match &mut self.screen {
            Some(screen) => next.engine.rehearse(screen)?,
            None => next.engine.pass()?,
        }
        let late = next.since.elapsed() > PATIENCE && next.started.is_none();
        if next.engine.tracker.failed || late || !next.align(&self.now) {
            // In the place of what plays it can stop, or say what is wrong.
            let media = next.media.clone();
            self.dismiss()?;
            self.replace(media)?;
            return Ok(MOST_REST);
        }
        let (now, other) = (&self.now.tracker, &next.engine.tracker);
        if let Some((since, from)) = next.started {
            if other.place() > Some(from) || since.elapsed() > STARTS_BY {
                self.take_over()?;
            }
            return Ok(MOST_REST);
        }
        // Its sound alone may have opened.
        let seen = self.screen.is_none() || next.engine.filled;
        let ready = seen && other.plays();
        let (Some(there), Some(here)) = (other.place().filter(|_| ready), now.place()) else {
            return Ok(MOST_REST);
        };
        if now.ended {
            // There is nothing to go on with until the user goes elsewhere.
            return Ok(MOST_REST);
        }

        let speed = f64::from(self.speed);
        let runs = now.plays() && !self.paused;
        // It is told a few times a second only.
        let since = now.told.filter(|_| runs).map(|told| told.elapsed());
        let here = here + since.map_or(0., |since| since.as_secs_f64().min(NEAR)) * speed;
        let mut ahead = (there - here) / speed;
        if let Some(length) = now.length.filter(|_| next.media.repeats)
            && there < here - length / 2.
        {
            ahead += length / speed;
        }
        let loaded = other.loaded.unwrap_or_default() + other.shift;
        let end = other.length.map(|length| length + other.shift);
        let enough =
            |from: f64| loaded - from >= ENOUGH * speed || end.is_some_and(|end| loaded > end - 1.);

        if !runs {
            if ahead.abs() < NEAR || next.sent == Some(here) {
                self.take_over()?;
            } else {
                next.send(here)?;
            }
            return Ok(MOST_REST);
        }
        if ahead > next.ahead + SPARE {
            // A live stream opens at its end, wherever what plays is.
            next.send(here + next.ahead * speed)?;
        } else if ahead > STARTS_IN {
            let rest = Duration::from_secs_f64(ahead - STARTS_IN);
            return Ok(rest.min(MOST_REST));
        } else if ahead > -NEAR && enough(there) {
            next.started = Some((Instant::now(), there));
            next.engine.follow(Order::Pause(false))?;
        } else {
            let to = here + CATCHES_UP_IN * speed;
            // Further on mpv would load it all again.
            if enough(to) && other.reach.is_some_and(|reach| to < reach + other.shift) {
                next.send(to)?;
            }
        }
        Ok(MOST_REST)
    }

    /// Goes on with the other version.
    fn take_over(&mut self) -> Result<(), String> {
        let Some(mut next) = self.next.take() else {
            return Ok(());
        };
        next.engine.follow(Order::Pause(self.paused))?;
        // For the window it is still the same.
        next.engine.tracker.turn = self.now.tracker.turn;
        let before = std::mem::replace(&mut self.now, next.engine);
        self.leave(before)
    }

    /// Gives up the other version.
    fn dismiss(&mut self) -> Result<(), String> {
        let Some(next) = self.next.take() else {
            return Ok(());
        };
        self.leave(next.engine)?;
        self.now.mpv.set("cache-secs", LOADS)
    }

    fn leave(&mut self, engine: Engine) -> Result<(), String> {
        // It is still heard until it has stopped.
        engine.mpv.set("pause", "yes")?;
        engine.mpv.command(0, &["stop"])?;
        self.leaving.push((engine, Instant::now()));
        Ok(())
    }

    /// Draws the frame that is due, and says whether there was one.
    pub fn draw(&mut self) -> Result<bool, String> {
        match &mut self.screen {
            Some(screen) => self.now.draw(screen, &self.shared.newest),
            None => Ok(false),
        }
    }
}

impl Next {
    fn send(&mut self, position: f64) -> Result<(), String> {
        self.sent = Some(position);
        self.engine.follow(Order::Seek(position))
    }

    /// Has it count as `now` does, once a live stream says when it began. Says whether that works.
    fn align(&mut self, now: &Engine) -> bool {
        let (now, other) = (&now.tracker, &mut self.engine.tracker);
        if self.aligned || !other.plays() {
            return true;
        }
        let (Some(ours), Some(theirs)) = (now.began, other.began) else {
            return false;
        };
        other.shift = theirs - ours + now.shift;
        self.aligned = true;
        let end = |length: Option<f64>, shift: f64| length.map(|length| length + shift);
        let ends = end(now.length, now.shift).zip(end(other.length, other.shift));
        ends.is_some_and(|(ours, theirs)| (ours - theirs).abs() < LIVE_ENDS)
    }
}
