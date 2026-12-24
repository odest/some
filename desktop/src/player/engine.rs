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
    filled: bool,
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

    /// Draws the frame that is due, or the last one in a new size, and says whether it did.
    pub fn draw(&mut self, screen: &mut Screen, newest: &Newest) -> Result<bool, String> {
        let Some(renderer) = &self.renderer else {
            return Ok(false);
        };
        let due = renderer.has_frame();
        let asked = screen
            .asked
            .filter(|_| self.tracker.opening == Opening::Done);
        let Some((size, asked)) = asked else {
            if due {
                renderer.skip()?;
                self.missed = true;
                self.filled = true;
            }
            return Ok(false);
        };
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
}
