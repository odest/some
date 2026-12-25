//! Sends files to the devices on the same network and receives theirs, as LocalSend does and with it.
//!
//! LocalSend's own core does the finding and the moving. Nothing outside this module knows of it, so
//! that a new version of it only changes something here.
//!
//! An app has one [`Nearby`]. What is going on is one [`State`], which it waits for and draws. The
//! bytes come and go through files the app opens, on threads it has for waiting.

mod board;
mod engine;
mod identity;
mod names;
mod networks;
mod receiving;
mod sending;
#[cfg(test)]
mod tests;

use std::{path::PathBuf, sync::Arc, time::SystemTime};

use tokio::runtime::Runtime;

use engine::Engine;
use identity::Identity;

pub use receiving::{Arriving, Receiving};
pub use sending::Sending;

/// What a device is, as far as its picture goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Phone,
    Computer,
    /// A browser, a server, or something that doesn't say
    Other,
}

/// How this device shows up on the others.
#[derive(Clone, Debug)]
pub struct Me {
    pub name: String,
    /// Such as "Windows", or who made the phone
    pub model: String,
    pub kind: Kind,
}

/// Another device on the network. Its name and model are what it says, made fit to be shown.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Device {
    /// The hash of its certificate, which nobody else can have
    pub id: String,
    pub name: String,
    pub model: Option<String>,
    pub kind: Kind,
}

/// A file that another device wants to send.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offered {
    /// What it will be called here
    pub name: String,
    pub size: u64,
}

/// What another device wants to send, until it is accepted or refused here or taken back there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub id: String,
    pub from: Device,
    pub files: Vec<Offered>,
}

impl Offer {
    /// How large the files are together.
    pub fn size(&self) -> u64 {
        self.files
            .iter()
            .fold(0, |sum, file| sum.saturating_add(file.size))
    }
}

/// Why nothing moves anymore.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// Everything was tried. Some of it may still have [failed](Transfer::failed).
    Done,
    /// The other side doesn't want it.
    Refused,
    /// The other side has another transfer going on.
    Busy,
    /// The other side asks for a PIN, which can't be given here.
    Locked,
    /// The other side couldn't be reached.
    Unreachable,
    /// The other side was gone in the middle of it.
    Lost,
    /// It was stopped on this device.
    StoppedHere,
    /// It was stopped on the other one.
    StoppedThere,
    /// There is no room left for it here.
    Full,
    /// The other side sent a folder or a text, neither of which is received here. It was refused.
    Unsupported,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The other side is being asked whether it wants the files.
    Asking,
    Moving,
    Ended(End),
}

/// Files on their way to or from another device, or what became of them.
#[derive(Clone, Debug, PartialEq)]
pub struct Transfer {
    pub id: u64,
    pub device: Device,
    /// Whether they go there, rather than come from there
    pub sending: bool,
    pub stage: Stage,
    /// The file that moves, or moved last
    pub name: String,
    /// How many files there are, and how many of them have arrived
    pub files: usize,
    pub arrived: usize,
    /// How many didn't make it
    pub failed: usize,
    /// How large all of them are, and how much has moved
    pub size: u64,
    pub moved: u64,
    /// In bytes a second, or 0 while nobody knows
    pub speed: u64,
}

impl Transfer {
    /// How far it has come, from 0 to 1.
    pub fn progress(&self) -> f32 {
        match self.size {
            0 => self.arrived as f32 / self.files.max(1) as f32,
            size => (self.moved as f64 / size as f64).min(1.) as f32,
        }
    }

    /// The seconds until everything is there, if that can be told.
    pub fn seconds_left(&self) -> Option<u64> {
        let left = self.size.saturating_sub(self.moved);
        (self.stage == Stage::Moving && self.speed > 0).then(|| left.div_ceil(self.speed))
    }

    pub fn has_ended(&self) -> bool {
        matches!(self.stage, Stage::Ended(_))
    }
}

/// Everything there is to show.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// Whether others can see this device
    pub visible: bool,
    /// Whether there is no network that other devices could be on
    pub offline: bool,
    /// The devices that can be sent to, those that were found first at the start
    pub devices: Vec<Device>,
    /// Whether they are looked for because of [`Nearby::refresh`]
    pub refreshing: bool,
    pub offer: Option<Arc<Offer>>,
    /// Those that go on, and those that have ended and weren't [forgotten](Nearby::forget)
    pub transfers: Vec<Transfer>,
}

/// A file to send.
#[derive(Clone, Debug)]
pub struct Outgoing {
    pub name: String,
    /// In bytes. Exactly as much is sent, or it fails.
    pub size: u64,
    pub modified: Option<SystemTime>,
}

/// This device among the others. It is on the network from [`Self::show`] to [`Self::hide`].
pub struct Nearby {
    engine: Arc<Engine>,
    /// Outlives everything on it. `None` only while this is dropped.
    runtime: Option<Runtime>,
}

impl Nearby {
    /// Nothing reaches the network yet. What others know this device by is kept in `folder`, which
    /// must not be copied to another device: two with the same identity don't see each other.
    pub fn new(folder: impl Into<PathBuf>, me: Me) -> std::io::Result<Self> {
        Self::on(folder, me, engine::PORTS)
    }

    /// As [`Self::new`], on the first of `ports` that is free.
    fn on(folder: impl Into<PathBuf>, me: Me, ports: &'static [u16]) -> std::io::Result<Self> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("nearby")
            .enable_all()
            .build()?;
        let engine = Engine::new(runtime.handle().clone(), folder.into(), me, ports);
        Ok(Self {
            engine: Arc::new(engine),
            runtime: Some(runtime),
        })
    }

    /// What others see this device as.
    pub fn name(&self) -> &str {
        &self.engine.me.name
    }

    /// Whether this device was on the network before. Until then it only gets there when it is
    /// asked for.
    pub fn was_shown(&self) -> bool {
        Identity::kept(&self.engine.folder).is_some()
    }

    /// Makes this device visible to the others, which then may offer it something.
    pub fn show(&self) -> std::io::Result<()> {
        self.engine.runtime.block_on(self.engine.show())
    }

    /// Takes this device off the network, once what is moving has ended. There are no new offers
    /// until it is shown again.
    pub fn hide(&self) {
        self.engine.runtime.block_on(self.engine.hide());
    }

    /// Whether somebody is looking at the devices nearby. Only then are they asked for again and
    /// again, and those that are gone left out.
    pub fn look(&self, looking: bool) {
        self.engine.looking.send_replace(looking);
    }

    /// Looks for others at every address of the network. Without this it is only done while there is
    /// no device yet, so one that doesn't hear the call to all of them could be missed.
    pub fn refresh(&self) {
        self.engine.runtime.block_on(self.engine.refresh());
    }

    /// What there is to show now, and a number for [`Self::state_after`].
    pub fn state(&self) -> (u64, State) {
        self.engine.board.now()
    }

    /// Waits until there is something else to show than at `seen`. `None` once this is
    /// [closed](Self::close).
    pub fn state_after(&self, seen: u64) -> Option<(u64, State)> {
        self.engine.board.after(seen)
    }

    /// Offers `files` to the device `id`, and `None` if it isn't there anymore. They are asked for
    /// one by one through what this gives.
    pub fn send(&self, id: &str, files: Vec<Outgoing>) -> Option<Sending> {
        self.engine
            .runtime
            .block_on(self.engine.clone().offer_to(id, files))
    }

    /// Takes the files of the offer `id`, and `None` if it was taken back meanwhile.
    pub fn accept(&self, id: &str) -> Option<Receiving> {
        self.engine.clone().accept(id)
    }

    pub fn refuse(&self, id: &str) {
        self.engine.refuse(id);
    }

    /// Stops the transfer `id` and tells the other side.
    pub fn stop(&self, id: u64) {
        self.engine.end(id, End::StoppedHere);
    }

    /// Leaves the transfer `id`, which has ended, out of the state.
    pub fn forget(&self, id: u64) {
        self.engine.board.change(|state| {
            let forgotten = |transfer: &Transfer| transfer.id == id && transfer.has_ended();
            state.transfers.retain(|transfer| !forgotten(transfer));
        });
    }

    /// Ends the waiting of [`Self::state_after`].
    pub fn close(&self) {
        self.engine.board.close();
    }
}

impl Drop for Nearby {
    fn drop(&mut self) {
        self.close();
        if let Some(runtime) = self.runtime.take() {
            // Whatever is on its way ends with it.
            runtime.shutdown_background();
        }
    }
}
