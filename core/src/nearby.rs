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
pub(crate) mod tests;
mod words;

use std::{net::Ipv4Addr, path::PathBuf, sync::Arc, time::SystemTime};

use tokio::runtime::Runtime;

use engine::Engine;
use identity::Identity;

pub use receiving::{Arriving, Receiving};
pub use sending::Sending;
pub(crate) use words::{Listener, Unheard};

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
    /// Whether it is another Some, rather than LocalSend
    pub runs_some: bool,
}

/// A file that another device wants to send.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offered {
    /// What it will be called here, with `/` between the folders it is in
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

/// A text that another device has sent, until it is [closed](Nearby::close_text) here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Text {
    pub id: String,
    pub from: Device,
    pub text: String,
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The other side is being asked whether it wants the files.
    Asking,
    Moving,
    Ended(End),
}

/// Why a file didn't arrive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// It is gone from this device, or isn't as large as it was when it was offered.
    Unread,
    /// The other side couldn't take it.
    Untaken,
    /// It couldn't be saved here.
    Unsaved,
    /// Not all of it came, or something else than what was sent.
    Damaged,
    /// The transfer ended before it was there.
    Left,
}

/// What has become of a file so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    Waiting,
    Moving,
    Arrived,
    Failed(Failure),
    /// The other side only wants others.
    Unwanted,
}

/// A file of a [`Transfer`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    /// With `/` between the folders it is in
    pub name: Arc<str>,
    pub size: u64,
    pub moved: u64,
    pub fate: Fate,
}

impl Part {
    fn new(name: &str, size: u64) -> Self {
        Self {
            name: name.into(),
            size,
            moved: 0,
            fate: Fate::Waiting,
        }
    }

    /// How far it has come, from 0 to 1.
    pub fn progress(&self) -> f32 {
        match self.fate {
            Fate::Arrived => 1.,
            _ => share(self.moved, self.size),
        }
    }

    /// Whether it is on its way or is going to be.
    fn is_ahead(&self) -> bool {
        matches!(self.fate, Fate::Waiting | Fate::Moving)
    }

    /// How much of the way is behind it. One that failed has nothing more ahead.
    fn covered(&self) -> u64 {
        match self.fate {
            Fate::Unwanted => 0,
            Fate::Waiting | Fate::Moving | Fate::Failed(Failure::Left) => self.moved,
            Fate::Arrived | Fate::Failed(_) => self.size,
        }
    }
}

/// How much `done` is of `all`, from 0 to 1.
fn share(done: u64, all: u64) -> f32 {
    (done as f64 / all.max(1) as f64).min(1.) as f32
}

/// Files on their way to or from another device, or what became of them.
#[derive(Clone, Debug, PartialEq)]
pub struct Transfer {
    pub id: u64,
    pub device: Device,
    /// Whether they go there, rather than come from there
    pub sending: bool,
    pub stage: Stage,
    /// In the order they were offered in, or by their names if they come from there
    pub files: Vec<Part>,
    /// In bytes a second, or 0 while nobody knows
    pub speed: u64,
}

impl Transfer {
    /// Those of the files that the other side wants, as far as that is known.
    fn wanted(&self) -> impl Iterator<Item = &Part> {
        let files = self.files.iter();
        files.filter(|file| file.fate != Fate::Unwanted)
    }

    /// How many files there are to move.
    pub fn count(&self) -> usize {
        self.wanted().count()
    }

    pub fn arrived(&self) -> usize {
        let files = self.files.iter();
        files.filter(|file| file.fate == Fate::Arrived).count()
    }

    /// How many didn't make it.
    pub fn failed(&self) -> usize {
        let files = self.files.iter();
        let failed = files.filter(|file| matches!(file.fate, Fate::Failed(_)));
        failed.count()
    }

    /// How large all of them are together.
    pub fn size(&self) -> u64 {
        let files = self.wanted();
        files.fold(0, |sum, file| sum.saturating_add(file.size))
    }

    /// How much of that has moved.
    pub fn moved(&self) -> u64 {
        self.files.iter().map(|file| file.moved).sum()
    }

    /// How far it has come, from 0 to 1.
    pub fn progress(&self) -> f32 {
        match self.size() {
            0 => share(self.arrived() as u64, self.count() as u64),
            size => share(self.files.iter().map(Part::covered).sum(), size),
        }
    }

    /// The seconds until everything is there, if that can be told.
    pub fn seconds_left(&self) -> Option<u64> {
        let ahead = self.files.iter().filter(|file| file.is_ahead());
        let left: u64 = ahead.map(|file| file.size.saturating_sub(file.moved)).sum();
        (self.stage == Stage::Moving && self.speed > 0).then(|| left.div_ceil(self.speed))
    }

    pub fn has_ended(&self) -> bool {
        matches!(self.stage, Stage::Ended(_))
    }

    /// Whether the other side ever agreed to any of it.
    pub fn has_begun(&self) -> bool {
        let is_untouched = self.files.iter().all(|file| file.fate == Fate::Waiting);
        self.stage == Stage::Moving || !is_untouched
    }
}

/// Everything there is to show.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// Whether others can see this device
    pub visible: bool,
    /// Whether there is no network that other devices could be on
    pub offline: bool,
    /// The addresses of this device, the one that others most likely reach first
    pub addresses: Vec<Ipv4Addr>,
    /// Where it is reached there, or 0 before it was ever visible
    pub port: u16,
    /// The devices that can be sent to, those that were found first at the start
    pub devices: Vec<Device>,
    /// Whether they are looked for because of [`Nearby::refresh`]
    pub refreshing: bool,
    pub offer: Option<Arc<Offer>>,
    /// The texts that came and weren't closed, the first one first
    pub texts: Vec<Arc<Text>>,
    /// Those that go on, and those that have ended and weren't [forgotten](Nearby::forget)
    pub transfers: Vec<Transfer>,
}

/// A file or a text to send.
#[derive(Clone, Debug, Default)]
pub struct Outgoing {
    /// With `/` between the folders it is in, if it is sent as a part of one
    pub name: String,
    /// In bytes. Exactly as much is sent, or it fails.
    pub size: u64,
    pub modified: Option<SystemTime>,
    /// All there is of a text, for which no file is asked. The other side shows one that comes
    /// alone, and saves it as a file otherwise.
    pub text: Option<String>,
}

impl Outgoing {
    /// `text`, called what it begins with where it is saved as a file.
    pub fn text(text: String) -> Self {
        Self {
            name: names::text_file(&text),
            size: text.len() as u64,
            modified: None,
            text: Some(text),
        }
    }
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
    pub(crate) fn on(
        folder: impl Into<PathBuf>,
        me: Me,
        ports: &'static [u16],
    ) -> std::io::Result<Self> {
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
        self.engine
            .looking
            .send_modify(|looks| looks.user = looking);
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

    /// Leaves the text `id`, which was read, out of the state.
    pub fn close_text(&self, id: &str) {
        self.engine
            .board
            .change(|state| state.texts.retain(|text| text.id != id));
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
