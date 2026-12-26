//! Keeps the library the same on the devices the user has paired, whenever they are on the same
//! network at the same time.
//!
//! The devices talk through [`crate::nearby`], which says for sure who is who. To be paired both show
//! the same code, which the user compares. After that each one asks the other what has changed, when
//! they meet and after every change.
//!
//! Everything is decided on one thread, which is told what happens and never waits for the network.

mod pairing;
#[cfg(test)]
mod tests;

use std::{
    collections::{HashMap, VecDeque},
    sync::{
        Arc, Condvar, Mutex, MutexGuard, PoisonError,
        mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use tokio::sync::mpsc::UnboundedSender;

use crate::library::{Changes, Library, Page};
use crate::nearby::{Device, Kind, Listener, Nearby, Unheard};

use pairing::Handshake;
pub use pairing::{Pairing, Step};

/// What the words mean. Two devices have to agree on it.
const VERSION: u32 = 1;
/// How long nothing more has to change before the others are told, as while several songs are liked
const SETTLED: Duration = Duration::from_secs(2);
/// How long after a device was found it is asked, by when it has found this one
const MET: Duration = Duration::from_millis(500);
/// How long to wait before a device is asked again that had no time
const LATER: Duration = Duration::from_secs(30);
/// How long the other side may take for its next word
const SILENCE: Duration = Duration::from_secs(30);
/// How long the paired devices are looked for once this one is on the network. One that comes later
/// says so itself.
const SEARCH: Duration = Duration::from_secs(20);
/// Whoever isn't paired doesn't get to say more than this, in bytes.
const SHORT: usize = 4096;

/// Where a paired device stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    /// It isn't on the network, or doesn't sync right now.
    Away,
    Here,
    Syncing,
    /// One of both has a version of Some that the other one doesn't understand: this one, if it is
    /// `here`.
    Old {
        here: bool,
    },
}

/// A device that the library is the same on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paired {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub link: Link,
    /// When everything was last the same, in milliseconds since 1970
    pub synced: Option<i64>,
}

/// Everything there is to show.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub on: bool,
    pub devices: Vec<Paired>,
    /// Whether the user is adding a device
    pub adding: bool,
    /// The devices that can be added
    pub around: Vec<Device>,
    /// The one that is being added, or wants to be
    pub pairing: Option<Pairing>,
}

/// What one device says to another.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "say", rename_all = "kebab-case")]
enum Word {
    /// Let us be paired. `sealed` is the hash of what [`Self::Open`] says later.
    Pair {
        sealed: String,
    },
    /// Something that nobody could know before, for the code
    Nonce {
        nonce: String,
    },
    /// The same from the one who asked. It can't have been picked to suit the other one's.
    Open {
        nonce: String,
    },
    /// The user says that the codes are the same.
    Agree,
    /// The user doesn't want to, or not anymore.
    Leave,
    /// What has changed after the number `after` of `library`? With `back`, this device has something
    /// to tell as well.
    Ask {
        library: Option<String>,
        after: i64,
        back: bool,
    },
    Changes(Page),
    /// We aren't paired.
    Unpaired,
    /// We are, but nothing is synced here right now.
    Off,
}

/// How a word goes. One without a word only says which version there is.
#[derive(Serialize, Deserialize)]
struct Envelope {
    version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    word: Option<serde_json::Value>,
}

enum Event {
    // What the user does
    Look(bool),
    Turn(bool),
    Add(bool),
    Pair(String),
    Agree,
    Unpair(String),
    Sync(String),
    // What happens
    Shown,
    Found(Vec<Device>),
    Heard(Device, String),
    Told(String, Result<(), Unheard>),
    Changed(Changes),
    Close,
}

#[derive(Default)]
struct Shown {
    /// How many times the state has changed
    count: u64,
    state: State,
    closed: bool,
}

#[derive(Default)]
struct Board {
    shown: Mutex<Shown>,
    changed: Condvar,
}

impl Board {
    fn lock(&self) -> MutexGuard<'_, Shown> {
        self.shown.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn show(&self, state: State) {
        let mut shown = self.lock();
        if shown.state != state {
            shown.state = state;
            shown.count += 1;
            self.changed.notify_all();
        }
    }
}

/// Hands what happens nearby over to the thread that decides.
struct Ears(Mutex<Sender<Event>>);

impl Ears {
    fn send(&self, event: Event) -> bool {
        let events = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        events.send(event).is_ok()
    }
}

impl Listener for Ears {
    fn shown(&self) {
        self.send(Event::Shown);
    }

    fn found(&self, devices: &[Device]) {
        self.send(Event::Found(devices.to_vec()));
    }

    fn heard(&self, from: Device, text: String) -> bool {
        self.send(Event::Heard(from, text))
    }
}

/// Keeps the library the same on several devices, from when it is made until it is dropped. The app
/// has to put this device on the network, as for sending files, while there is something to do.
pub struct DeviceSync {
    events: Mutex<Sender<Event>>,
    board: Arc<Board>,
}

impl DeviceSync {
    pub fn new(library: Library, nearby: Arc<Nearby>) -> Self {
        let (events, queue) = channel();
        let board = Arc::new(Board::default());
        library.listen({
            let events = Mutex::new(events.clone());
            move |changes| {
                let events = events.lock().unwrap_or_else(PoisonError::into_inner);
                _ = events.send(Event::Changed(changes));
            }
        });
        nearby.listen(Arc::new(Ears(Mutex::new(events.clone()))));
        library.belong_to(nearby.id().as_deref());
        let mut keeper = Keeper {
            seen: library.changes(),
            on: library.syncs(),
            library,
            nearby,
            events: events.clone(),
            board: board.clone(),
            peers: HashMap::new(),
            found: Vec::new(),
            lines: HashMap::new(),
            adding: false,
            handshake: None,
            seeks_until: None,
            looked_at: false,
        };
        keeper.learn();
        keeper.show();
        thread::spawn(move || keeper.run(&queue));
        Self {
            events: Mutex::new(events),
            board,
        }
    }

    fn send(&self, event: Event) {
        let events = self.events.lock().unwrap_or_else(PoisonError::into_inner);
        _ = events.send(event);
    }

    /// What there is to show now, and a number for [`Self::state_after`].
    pub fn state(&self) -> (u64, State) {
        let shown = self.board.lock();
        (shown.count, shown.state.clone())
    }

    /// Waits until there is something else to show than at `seen`. `None` once this is
    /// [closed](Self::close).
    pub fn state_after(&self, seen: u64) -> Option<(u64, State)> {
        let same = |shown: &mut Shown| shown.count == seen && !shown.closed;
        let shown = self.board.changed.wait_while(self.board.lock(), same);
        let shown = shown.unwrap_or_else(PoisonError::into_inner);
        (!shown.closed).then(|| (shown.count, shown.state.clone()))
    }

    /// Whether somebody looks at the paired devices. Only then is it noticed soon that one has gone.
    pub fn look(&self, looking: bool) {
        self.send(Event::Look(looking));
    }

    /// Whether the paired devices get the same. If there are none, one has to be added first.
    pub fn turn(&self, on: bool) {
        self.send(Event::Turn(on));
    }

    /// Begins to look for a device to add, or ends that along with the pairing, whoever has asked.
    pub fn add(&self, adding: bool) {
        self.send(Event::Add(adding));
    }

    /// Asks the device `id`, which is one of those [around](State::around).
    pub fn pair(&self, id: &str) {
        self.send(Event::Pair(id.to_owned()));
    }

    /// Says that both devices show the same code.
    pub fn agree(&self) {
        self.send(Event::Agree);
    }

    /// Has the device `id` go its own way. What is there stays, as it does here.
    pub fn unpair(&self, id: &str) {
        self.send(Event::Unpair(id.to_owned()));
    }

    /// Asks the device `id` for what has changed right now.
    pub fn sync(&self, id: &str) {
        self.send(Event::Sync(id.to_owned()));
    }

    /// Ends the waiting of [`Self::state_after`] and everything else.
    pub fn close(&self) {
        self.board.lock().closed = true;
        self.board.changed.notify_all();
        self.send(Event::Close);
    }
}

impl Drop for DeviceSync {
    fn drop(&mut self) {
        self.close();
    }
}

/// Both sides asking each other until neither has anything new
struct Round {
    /// Whether the other side still has something for this one
    pulls: bool,
    /// Whether this one still has something for the other side
    pushes: bool,
    /// When it is over without another word
    until: Instant,
}

/// What is known about a paired device.
#[derive(Default)]
struct Peer {
    name: String,
    kind: Option<Kind>,
    synced: Option<i64>,
    is_here: bool,
    /// Whether it said that it doesn't sync
    is_off: bool,
    /// Whether this version of Some is the older one, if they don't understand each other
    old: Option<bool>,
    round: Option<Round>,
    /// When it is to be asked next
    due: Option<Instant>,
}

/// Whether what was said to a device has to do with pairing, and whether it is the last of what this
/// one has for it
#[derive(Clone, Copy, PartialEq, Eq)]
enum Said {
    Pairing,
    Agreed,
    Asked,
    /// Changes, and whether there are more
    Changes {
        more: bool,
    },
    Other,
}

/// The way to a device, and what is on it.
struct Line {
    texts: UnboundedSender<String>,
    said: VecDeque<Said>,
}

struct Keeper {
    library: Library,
    nearby: Arc<Nearby>,
    events: Sender<Event>,
    board: Arc<Board>,
    seen: Changes,
    on: bool,
    /// The paired devices, by their IDs
    peers: HashMap<String, Peer>,
    /// All devices nearby
    found: Vec<Device>,
    lines: HashMap<String, Line>,
    adding: bool,
    handshake: Option<Handshake>,
    seeks_until: Option<Instant>,
    /// Whether the user looks at the paired devices
    looked_at: bool,
}

impl Keeper {
    fn run(&mut self, events: &Receiver<Event>) {
        loop {
            let event = match self.next() {
                Some(next) => {
                    match events.recv_timeout(next.saturating_duration_since(Instant::now())) {
                        Ok(event) => Some(event),
                        Err(RecvTimeoutError::Timeout) => None,
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
                None => match events.recv() {
                    Ok(event) => Some(event),
                    Err(_) => return,
                },
            };
            match event {
                Some(Event::Close) => return self.nearby.seek(false),
                Some(event) => self.happened(event),
                None => {}
            }
            self.pass(Instant::now());
            self.show();
        }
    }

    /// When there is something to do though nothing happens.
    fn next(&self) -> Option<Instant> {
        let peers = self.peers.values();
        let peers = peers.flat_map(|peer| match &peer.round {
            Some(round) => Some(round.until),
            None => peer.due.filter(|_| self.on && peer.is_ready()),
        });
        let handshake = self.handshake.as_ref().and_then(Handshake::until);
        peers.chain(handshake).chain(self.seeks_until).min()
    }

    /// Does what is due at `now`.
    fn pass(&mut self, now: Instant) {
        for peer in self.peers.values_mut() {
            if peer.round.as_ref().is_some_and(|round| round.until <= now) {
                log::info!("a device has stopped to answer");
                peer.round = None;
            }
        }
        let is_due = |peer: &Peer| {
            peer.round.is_none() && peer.is_ready() && peer.due.is_some_and(|due| due <= now)
        };
        if self.on {
            let due = self.peers.iter().filter(|(_, peer)| is_due(peer));
            let due: Vec<String> = due.map(|(id, _)| id.clone()).collect();
            due.iter().for_each(|id| self.ask(id));
        }
        if self
            .handshake
            .as_ref()
            .and_then(Handshake::until)
            .is_some_and(|until| until <= now)
        {
            self.pairing_failed(true);
        }
        if self.seeks_until.is_some_and(|until| until <= now) {
            self.seeks_until = None;
        }
        let is_missed = self.on && self.peers.values().any(|peer| !peer.is_here);
        let seeks = is_missed && self.seeks_until.is_some();
        let is_looked_at = self.on && self.looked_at;
        self.nearby.seek(self.adding || seeks || is_looked_at);
    }

    fn show(&self) {
        let paired = self.library.paired().into_iter().map(|paired| {
            let peer = self.peers.get(&paired.id);
            let link = peer.map_or(Link::Away, |peer| peer.link(self.on));
            Paired {
                id: paired.id,
                name: paired.name,
                kind: paired.kind,
                link,
                synced: peer.and_then(|peer| peer.synced),
            }
        });
        let around = self.found.iter().filter(|device| self.can_be_added(device));
        self.board.show(State {
            on: self.on,
            devices: paired.collect(),
            adding: self.adding,
            around: around.filter(|_| self.adding).cloned().collect(),
            pairing: self.handshake.as_ref().and_then(Handshake::shown),
        });
    }

    fn can_be_added(&self, device: &Device) -> bool {
        device.runs_some && !self.peers.contains_key(&device.id)
    }

    /// Reads which devices are paired.
    fn learn(&mut self) {
        let mut before = std::mem::take(&mut self.peers);
        for paired in self.library.paired() {
            let is_here = self.found.iter().any(|device| device.id == paired.id);
            let mut peer = before.remove(&paired.id).unwrap_or_default();
            (peer.name, peer.kind, peer.synced) = (paired.name, Some(paired.kind), paired.synced);
            if is_here && !peer.is_here {
                peer.due = Some(Instant::now());
            }
            peer.is_here = is_here;
            self.peers.insert(paired.id, peer);
        }
    }

    fn happened(&mut self, event: Event) {
        match event {
            Event::Turn(on) if on && self.peers.is_empty() => self.adding = true,
            Event::Turn(on) => self.turn(on),
            Event::Look(looking) => self.looked_at = looking,
            Event::Add(adding) => {
                self.adding = adding;
                if !adding {
                    self.leave();
                }
            }
            Event::Pair(id) => self.begin_pairing(&id),
            Event::Agree => self.agree(),
            Event::Unpair(id) => {
                self.say(&id, &Word::Unpaired, Said::Other);
                self.forget(&id);
            }
            Event::Sync(id) => {
                if let Some(peer) = self.peers.get_mut(&id).filter(|peer| peer.is_here) {
                    (peer.is_off, peer.old) = (false, None);
                    peer.due = Some(Instant::now());
                }
            }
            Event::Shown => {
                self.library.belong_to(self.nearby.id().as_deref());
                self.learn();
                self.seeks_until = Some(Instant::now() + SEARCH);
            }
            Event::Found(devices) => self.found(devices),
            Event::Heard(from, text) => self.heard(from, &text),
            Event::Told(id, answer) => self.told(&id, answer),
            Event::Changed(changes) => {
                let is_own = (changes.here, changes.left) != (self.seen.here, self.seen.left);
                self.seen = changes;
                if is_own {
                    self.tell_all(None);
                }
            }
            Event::Close => {}
        }
    }

    fn turn(&mut self, on: bool) {
        self.on = on;
        self.library.set_syncs(on);
        let peers: Vec<String> = self.peers.keys().cloned().collect();
        for id in peers {
            let peer = self.peers.get_mut(&id).expect("one of them");
            peer.round = None;
            peer.due = on.then(Instant::now);
            if !on && peer.is_here {
                self.say(&id, &Word::Off, Said::Other);
            }
        }
        if on {
            self.seeks_until = Some(Instant::now() + SEARCH);
        }
    }

    /// Has every device but `other` asked soon.
    fn tell_all(&mut self, other: Option<&str>) {
        for (id, peer) in &mut self.peers {
            if Some(id.as_str()) != other {
                peer.due = Some(Instant::now() + SETTLED);
            }
        }
    }

    fn found(&mut self, devices: Vec<Device>) {
        self.found = devices;
        for (id, peer) in &mut self.peers {
            let device = self.found.iter().find(|device| device.id == *id);
            if let Some(device) = device
                && !peer.is_here
            {
                peer.due = Some(Instant::now() + MET);
                (peer.is_off, peer.old) = (false, None);
                if device.name != peer.name {
                    self.library.call(id, &device.name);
                    peer.name.clone_from(&device.name);
                }
            }
            peer.is_here = device.is_some();
            if !peer.is_here {
                peer.round = None;
            }
        }
    }

    /// Goes on without the device `id`.
    fn forget(&mut self, id: &str) {
        self.library.unpair(id);
        self.learn();
        if self.peers.is_empty() && self.on {
            self.turn(false);
        }
    }

    // Words

    fn say(&mut self, id: &str, word: &Word, said: Said) {
        let word = serde_json::to_value(word).expect("a word can be written");
        self.send(id, Some(word), said);
    }

    fn send(&mut self, id: &str, word: Option<serde_json::Value>, said: Said) {
        let version = VERSION;
        let text = serde_json::to_string(&Envelope { version, word });
        let text = text.expect("a word can be written");
        let line = self.lines.entry(id.to_owned()).or_insert_with(|| {
            let (events, to) = (self.events.clone(), id.to_owned());
            let told = move |answer| _ = events.send(Event::Told(to.clone(), answer));
            Line {
                texts: self.nearby.line(id, told),
                said: VecDeque::new(),
            }
        });
        line.said.push_back(said);
        _ = line.texts.send(text);
    }

    fn told(&mut self, id: &str, answer: Result<(), Unheard>) {
        let line = self.lines.get_mut(id);
        let said = line.and_then(|line| line.said.pop_front());
        let Some(said) = said else {
            return;
        };
        match (said, answer) {
            (Said::Agreed, Ok(())) => self.agreement_heard(id),
            (Said::Pairing | Said::Agreed, Err(_)) => {
                if self.pairs_with(id) {
                    self.pairing_failed(false);
                }
            }
            (Said::Changes { more: false }, Ok(())) => {
                if let Some(round) = self.round(id) {
                    round.pushes = false;
                }
                self.finish(id);
            }
            (Said::Asked | Said::Changes { .. }, Err(why)) => {
                if let Some(peer) = self.peers.get_mut(id) {
                    peer.round = None;
                    peer.is_off = why == Unheard::Unwanted;
                    if why == Unheard::Busy {
                        peer.due = Some(Instant::now() + LATER);
                    }
                }
            }
            _ => {}
        }
    }

    fn heard(&mut self, from: Device, text: &str) {
        let is_paired = self.peers.contains_key(&from.id);
        if !is_paired && text.len() > SHORT {
            return;
        }
        let Ok(envelope) = serde_json::from_str::<Envelope>(text) else {
            return log::warn!("a device says something that can't be read");
        };
        if envelope.version != VERSION {
            return self.differs(&from, envelope);
        }
        let word = envelope.word.map(serde_json::from_value).transpose();
        let word = match word {
            Ok(Some(word)) => word,
            // Only its version, which is this one's again
            Ok(None) => return,
            Err(error) => return log::warn!("a device says something unknown: {error}"),
        };
        if let Some(peer) = self.peers.get_mut(&from.id) {
            peer.is_here = true;
            peer.old = None;
            peer.is_off = matches!(word, Word::Off);
        }
        match word {
            Word::Pair { sealed } => self.asked_to_pair(from, sealed),
            Word::Nonce { nonce } => self.nonce_came(&from.id, &nonce),
            Word::Open { nonce } => self.opened(&from.id, &nonce),
            Word::Agree => self.agreed_there(&from.id),
            Word::Leave => self.left_there(&from.id),
            Word::Ask {
                library,
                after,
                back,
            } => self.asked(&from.id, library.as_deref(), after, back),
            Word::Changes(page) => self.changes_came(&from.id, &page),
            Word::Unpaired => {
                if is_paired {
                    self.forget(&from.id);
                }
            }
            Word::Off => {
                if let Some(peer) = self.peers.get_mut(&from.id) {
                    peer.round = None;
                }
            }
        }
    }

    /// The device `from` has another version of Some.
    fn differs(&mut self, from: &Device, envelope: Envelope) {
        let here = envelope.version > VERSION;
        if let Some(peer) = self.peers.get_mut(&from.id) {
            peer.old = Some(here);
            peer.round = None;
        }
        if self.pairs_with(&from.id) {
            self.pairing_is_old(here);
        }
        if envelope.word.is_some() {
            self.send(&from.id, None, Said::Other);
        }
    }

    // Changes

    fn round(&mut self, id: &str) -> Option<&mut Round> {
        self.peers.get_mut(id)?.round.as_mut()
    }

    /// Begins to ask the device `id`, which then asks this one.
    fn ask(&mut self, id: &str) {
        if let Some(peer) = self.peers.get_mut(id) {
            peer.due = None;
            peer.round = Some(Round {
                pulls: true,
                pushes: true,
                until: Instant::now() + SILENCE,
            });
            self.ask_further(id, true);
        }
    }

    fn ask_further(&mut self, id: &str, back: bool) {
        let (library, after) = self.library.seen(id);
        let word = Word::Ask {
            library,
            after,
            back,
        };
        self.say(id, &word, Said::Asked);
    }

    /// The device `id` wants to know what has changed.
    fn asked(&mut self, id: &str, library: Option<&str>, after: i64, back: bool) {
        // It can know that both have agreed before this one does.
        if !self.peers.contains_key(id) && self.pairs_with(id) {
            self.agreement_heard(id);
        }
        let Some(peer) = self.peers.get_mut(id) else {
            return self.say(id, &Word::Unpaired, Said::Other);
        };
        if !self.on {
            return self.say(id, &Word::Off, Said::Other);
        }
        let is_new = peer.round.is_none();
        let round = peer.round.get_or_insert(Round {
            pulls: false,
            pushes: true,
            until: Instant::now(),
        });
        round.until = Instant::now() + SILENCE;
        round.pushes = true;
        let asks = back && is_new;
        round.pulls |= asks;
        if asks {
            peer.due = None;
        }
        if let Some(page) = self.library.changes_for(id, library, after) {
            let more = page.more;
            self.say(id, &Word::Changes(page), Said::Changes { more });
        }
        if asks {
            self.ask_further(id, false);
        }
    }

    fn changes_came(&mut self, id: &str, page: &Page) {
        if !self.on || !self.peers.contains_key(id) {
            return;
        }
        let merged = self.library.merge(id, page);
        if merged.changed {
            self.tell_all(Some(id));
        }
        if let Some(peer) = self.peers.get_mut(id) {
            if merged.behind {
                peer.due = Some(Instant::now() + SETTLED);
            }
            if let Some(round) = &mut peer.round {
                round.until = Instant::now() + SILENCE;
                round.pulls &= page.more;
            }
        }
        if page.more {
            self.ask_further(id, false);
        }
        self.finish(id);
    }

    /// Ends the round with the device `id` if neither side has more to say.
    fn finish(&mut self, id: &str) {
        let is_over = self
            .round(id)
            .is_some_and(|round| !round.pulls && !round.pushes);
        if is_over && let Some(peer) = self.peers.get_mut(id) {
            peer.round = None;
            peer.synced = Some(self.library.synced(id));
        }
    }
}

impl Peer {
    /// Whether there is any use in asking it.
    fn is_ready(&self) -> bool {
        self.is_here && !self.is_off && self.old.is_none()
    }

    fn link(&self, on: bool) -> Link {
        match self.old {
            _ if !on || !self.is_here || self.is_off => Link::Away,
            Some(here) => Link::Old { here },
            None if self.round.is_some() => Link::Syncing,
            None => Link::Here,
        }
    }
}
