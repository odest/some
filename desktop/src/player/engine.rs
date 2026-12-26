//! One mpv, with what it told and what draws its video.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use super::{
    Opening, Order, Shared, Tracker,
    frames::{Frames, Newest, Pixels},
    mpv::{Mpv, Renderer},
    wake,
};

// The numbers of what mpv is watched for
pub const POSITION: u64 = 1;
pub const LENGTH: u64 = 2;
pub const STARVED: u64 = 3;
pub const ENDED: u64 = 4;
pub const LOADED: u64 = 5;
pub const RATE: u64 = 6;
pub const CHANNELS: u64 = 7;
pub const TRACKS: u64 = 8;
pub const BEGAN: u64 = 9;
pub const IDLE: u64 = 10;
pub const CACHED: u64 = 11;
pub const ASPECT: u64 = 12;
pub const TURN: u64 = 13;

/// How long a new size has to stay before frames are drawn in it, so that dragging the window's
/// edge doesn't make new textures all the time.
const SIZE_RESTS: Duration = Duration::from_millis(80);

/// What videos are drawn on.
pub struct Screen {
    frames: Frames,
    /// The size asked for last, and when it was
    asked: Option<(Pixels, Instant)>,
}

impl Screen {
    /// `adapter` is the name of the graphics card the window is drawn with.
    pub fn new(adapter: &str) -> Result<Self, String> {
        Ok(Self {
            frames: Frames::new(adapter).map_err(|error| error.to_string())?,
            asked: None,
        })
    }

    /// Frames are drawn this large from now on, or not at all.
    pub fn ask(&mut self, size: Option<Pixels>) {
        self.asked = size.map(|size| (size, Instant::now()));
    }
}

pub struct Engine {
    /// Goes before the mpv it draws. There is none for sound.
    renderer: Option<Renderer>,
    pub mpv: Mpv,
    pub tracker: Tracker,
    /// Whether frames went by without being drawn
    missed: bool,
    /// Whether there is anything to see: mpv would draw black.
    pub filled: bool,
}

impl Engine {
    /// Starts mpv with these options. Its video is drawn on `screen`, if there is one.
    pub fn new(
        options: &[(&str, &str)],
        shared: &Arc<Shared>,
        screen: Option<&Screen>,
    ) -> Result<Self, String> {
        let mpv = Mpv::new(options)?;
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
        mpv.watch_number(BEGAN, c"demuxer-start-time")?;
        mpv.watch_flag(IDLE, c"idle-active")?;
        mpv.watch_text(CACHED, c"demuxer-cache-state")?;
        mpv.watch_number(ASPECT, c"video-out-params/aspect")?;
        mpv.watch_number(TURN, c"video-out-params/rotate")?;
        let renderer = match screen {
            Some(screen) => {
                let device = &screen.frames.device;
                // SAFETY: `shared` outlives the renderer.
                Some(unsafe { Renderer::new(&mpv, device, wake, signal) }?)
            }
            None => None,
        };
        Ok(Self {
            renderer,
            mpv,
            tracker: Tracker::default(),
            missed: false,
            filled: false,
        })
    }

    pub fn follow(&mut self, order: Order) -> Result<(), String> {
        if matches!(order, Order::Open(_) | Order::Close) {
            self.filled = false;
            self.missed = false;
        }
        self.tracker.follow(order, &self.mpv)
    }

    /// Takes note of all mpv has told.
    pub fn listen(&mut self) -> Result<(), String> {
        while let Some(event) = self.mpv.event() {
            self.tracker.note(event, &self.mpv)?;
        }
        Ok(())
    }

    /// Lets the frame that is due go by. mpv would wait for it to be drawn.
    pub fn pass(&mut self) -> Result<(), String> {
        if let Some(renderer) = self
            .renderer
            .as_ref()
            .filter(|renderer| renderer.has_frame())
        {
            renderer.skip()?;
            self.missed = true;
            self.filled = true;
        }
        Ok(())
    }

    /// Draws its first frame for nobody, since that one takes long, and lets the others go by.
    pub fn rehearse(&mut self, screen: &mut Screen) -> Result<(), String> {
        let first = !self.filled && screen.frames.size() != (0, 0);
        let Some(renderer) = self.renderer.as_ref().filter(|_| first) else {
            return self.pass();
        };
        if renderer.has_frame() {
            let nobody = Newest::default();
            screen.frames.draw(renderer, self.tracker.turn, &nobody)?;
            self.missed = true;
            self.filled = true;
        }
        Ok(())
    }

    /// Draws the frame that is due, or the last one in a new size, and says whether it did.
    pub fn draw(&mut self, screen: &mut Screen, newest: &Newest) -> Result<bool, String> {
        let asked = screen
            .asked
            .filter(|_| self.tracker.opening == Opening::Done);
        let (Some((size, asked)), Some(renderer)) = (asked, &self.renderer) else {
            return self.pass().map(|()| false);
        };
        let due = renderer.has_frame();
        let frames = &mut screen.frames;
        let resize =
            size != frames.size() && (frames.size() == (0, 0) || asked.elapsed() > SIZE_RESTS);
        if resize {
            frames.resize(size).map_err(|error| error.to_string())?;
        }
        if !due && !((resize || self.missed) && self.filled) {
            return Ok(false);
        }
        self.filled = true;
        self.missed = false;
        frames.draw(renderer, self.tracker.turn, newest)?;
        Ok(true)
    }

    /// Ends it, on a thread of its own: mpv can take a while to let go of a connection.
    pub fn end(self, shared: &Arc<Shared>) {
        let Self { renderer, mpv, .. } = self;
        drop(renderer);
        let shared = shared.clone();
        let ended = std::thread::Builder::new()
            .name("player's end".into())
            .spawn(move || {
                drop(mpv);
                // mpv wakes the player with it until then.
                drop(shared);
            });
        if let Err(error) = ended {
            log::warn!("mpv was ended on the spot: {error}");
        }
    }
}
