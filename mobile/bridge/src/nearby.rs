use std::io;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, UNIX_EPOCH};

use some_core::nearby::{self, End, Failure, Fate, Stage};

use crate::{CoreException, Result, download::opened};

/// This phone among the devices on its network. See `some_core::nearby`.
#[derive(uniffi::Object)]
pub struct Nearby(pub(crate) Arc<nearby::Nearby>);

#[derive(uniffi::Enum)]
pub enum DeviceKind {
    Phone,
    Computer,
    Other,
}

#[derive(uniffi::Record)]
pub struct NearbyDevice {
    pub id: String,
    pub name: String,
    pub model: Option<String>,
    pub kind: DeviceKind,
}

/// A file that another device wants to send. The size is in bytes.
#[derive(uniffi::Record)]
pub struct OfferedFile {
    pub name: String,
    pub size: i64,
}

/// What another device wants to send.
#[derive(uniffi::Record)]
pub struct NearbyOffer {
    pub id: String,
    pub from: NearbyDevice,
    pub files: Vec<OfferedFile>,
    /// Of all of them together
    pub size: i64,
}

/// A text that another device has sent, until it is closed.
#[derive(uniffi::Record)]
pub struct NearbyText {
    pub id: String,
    pub from: NearbyDevice,
    pub text: String,
}

/// Where a transfer stands. All but the first two are how it can end.
#[derive(uniffi::Enum)]
pub enum TransferStage {
    /// The other side is being asked whether it wants the files.
    Asking,
    Moving,
    /// Everything was tried. Some of it may still have failed.
    Done,
    Refused,
    /// The other side has another transfer going on.
    Busy,
    /// The other side asks for a PIN, which can't be given here.
    Locked,
    Unreachable,
    /// The other side was gone in the middle of it.
    Lost,
    StoppedHere,
    StoppedThere,
    /// There is no room left for it here.
    Full,
}

/// What has become of a file so far. All after the first three are why it didn't arrive.
#[derive(uniffi::Enum)]
pub enum FileFate {
    Waiting,
    Moving,
    Arrived,
    /// The other side only wants others.
    Unwanted,
    /// It is gone from this phone, or isn't as large as it was when it was offered.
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

/// A file of a transfer. The size is in bytes.
#[derive(uniffi::Record)]
pub struct TransferFile {
    pub name: String,
    pub size: i64,
    /// From 0 to 1
    pub progress: f32,
    pub fate: FileFate,
}

/// Files on their way to or from another device, or what became of them.
#[derive(uniffi::Record)]
pub struct Transfer {
    pub id: i64,
    pub device: NearbyDevice,
    /// Whether they go there, rather than come from there
    pub sending: bool,
    pub stage: TransferStage,
    /// Whether the other side ever agreed to any of it
    pub has_begun: bool,
    pub files: Vec<TransferFile>,
    /// How many of them there are to move
    pub count: i32,
    pub arrived: i32,
    pub failed: i32,
    /// In bytes, of all of them
    pub size: i64,
    pub moved: i64,
    /// From 0 to 1
    pub progress: f32,
    /// In bytes a second, or 0 while nobody knows
    pub speed: i64,
    pub seconds_left: Option<i64>,
}

/// Everything there is to show.
#[derive(uniffi::Record)]
pub struct NearbyState {
    /// For [`Nearby::state_after`]
    pub count: i64,
    /// Whether others can see this phone
    pub visible: bool,
    /// Whether there is no network that other devices could be on
    pub offline: bool,
    /// The addresses of this phone, the one that others most likely reach first
    pub addresses: Vec<String>,
    /// Where it is reached there, or 0 before it was ever visible
    pub port: i32,
    pub devices: Vec<NearbyDevice>,
    /// Whether they are looked for because of [`Nearby::refresh`]
    pub refreshing: bool,
    pub offer: Option<NearbyOffer>,
    /// Those that weren't closed, the first one first
    pub texts: Vec<NearbyText>,
    /// The newest first
    pub transfers: Vec<Transfer>,
}

/// A file or a text to send.
#[derive(uniffi::Record)]
pub struct OutgoingFile {
    /// With `/` between the folders it is in, if it is sent as a part of one
    pub name: String,
    /// In bytes. Exactly as much is sent, or it fails.
    pub size: i64,
    /// In milliseconds since 1970
    pub modified: Option<i64>,
    /// All there is of a text, which is named and measured by itself
    pub text: Option<String>,
}

/// More than Kotlin can count doesn't exist.
fn long(number: u64) -> i64 {
    i64::try_from(number).unwrap_or(i64::MAX)
}

fn int(number: usize) -> i32 {
    i32::try_from(number).unwrap_or(i32::MAX)
}

impl From<nearby::Kind> for DeviceKind {
    fn from(kind: nearby::Kind) -> Self {
        match kind {
            nearby::Kind::Phone => Self::Phone,
            nearby::Kind::Computer => Self::Computer,
            nearby::Kind::Other => Self::Other,
        }
    }
}

impl From<nearby::Device> for NearbyDevice {
    fn from(device: nearby::Device) -> Self {
        Self {
            id: device.id,
            name: device.name,
            model: device.model,
            kind: device.kind.into(),
        }
    }
}

impl From<&nearby::Offer> for NearbyOffer {
    fn from(offer: &nearby::Offer) -> Self {
        let files = offer.files.iter().map(|file| OfferedFile {
            name: file.name.clone(),
            size: long(file.size),
        });
        Self {
            id: offer.id.clone(),
            from: offer.from.clone().into(),
            files: files.collect(),
            size: long(offer.size()),
        }
    }
}

impl From<&nearby::Text> for NearbyText {
    fn from(text: &nearby::Text) -> Self {
        Self {
            id: text.id.clone(),
            from: text.from.clone().into(),
            text: text.text.clone(),
        }
    }
}

impl From<OutgoingFile> for nearby::Outgoing {
    fn from(file: OutgoingFile) -> Self {
        if let Some(text) = file.text {
            return Self::text(text);
        }
        let since = |at: i64| Some(Duration::from_millis(at.try_into().ok()?));
        let modified = file.modified.and_then(since);
        Self {
            name: file.name,
            size: file.size.max(0) as u64,
            modified: modified.and_then(|since| UNIX_EPOCH.checked_add(since)),
            text: None,
        }
    }
}

impl From<Stage> for TransferStage {
    fn from(stage: Stage) -> Self {
        match stage {
            Stage::Asking => Self::Asking,
            Stage::Moving => Self::Moving,
            Stage::Ended(end) => match end {
                End::Done => Self::Done,
                End::Refused => Self::Refused,
                End::Busy => Self::Busy,
                End::Locked => Self::Locked,
                End::Unreachable => Self::Unreachable,
                End::Lost => Self::Lost,
                End::StoppedHere => Self::StoppedHere,
                End::StoppedThere => Self::StoppedThere,
                End::Full => Self::Full,
            },
        }
    }
}

impl From<Fate> for FileFate {
    fn from(fate: Fate) -> Self {
        match fate {
            Fate::Waiting => Self::Waiting,
            Fate::Moving => Self::Moving,
            Fate::Arrived => Self::Arrived,
            Fate::Unwanted => Self::Unwanted,
            Fate::Failed(failure) => match failure {
                Failure::Unread => Self::Unread,
                Failure::Untaken => Self::Untaken,
                Failure::Unsaved => Self::Unsaved,
                Failure::Damaged => Self::Damaged,
                Failure::Left => Self::Left,
            },
        }
    }
}

impl From<&nearby::Part> for TransferFile {
    fn from(file: &nearby::Part) -> Self {
        Self {
            name: file.name.to_string(),
            size: long(file.size),
            progress: file.progress(),
            fate: file.fate.into(),
        }
    }
}

impl From<nearby::Transfer> for Transfer {
    fn from(transfer: nearby::Transfer) -> Self {
        Self {
            id: long(transfer.id),
            sending: transfer.sending,
            stage: transfer.stage.into(),
            has_begun: transfer.has_begun(),
            files: transfer.files.iter().map(Into::into).collect(),
            count: int(transfer.count()),
            arrived: int(transfer.arrived()),
            failed: int(transfer.failed()),
            size: long(transfer.size()),
            moved: long(transfer.moved()),
            progress: transfer.progress(),
            speed: long(transfer.speed),
            seconds_left: transfer.seconds_left().map(long),
            device: transfer.device.into(),
        }
    }
}

impl From<(u64, nearby::State)> for NearbyState {
    fn from((count, state): (u64, nearby::State)) -> Self {
        Self {
            count: long(count),
            visible: state.visible,
            offline: state.offline,
            addresses: state.addresses.iter().map(ToString::to_string).collect(),
            port: state.port.into(),
            devices: state.devices.into_iter().map(Into::into).collect(),
            refreshing: state.refreshing,
            offer: state.offer.as_deref().map(Into::into),
            texts: state.texts.iter().map(|text| (&**text).into()).collect(),
            transfers: state.transfers.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<io::Error> for CoreException {
    fn from(error: io::Error) -> Self {
        Self::Unreadable {
            reason: error.to_string(),
        }
    }
}

#[uniffi::export]
impl Nearby {
    /// `name` is what others see, and `model` who made the phone. What they know it by is kept in
    /// `folder`, which mustn't be backed up. Nothing reaches the network yet.
    #[uniffi::constructor]
    pub fn new(folder: &str, name: String, model: String) -> Result<Self> {
        let me = nearby::Me {
            name,
            model,
            kind: nearby::Kind::Phone,
        };
        Ok(Self(nearby::Nearby::new(folder, me)?.into()))
    }

    /// Whether the phone was on the network before.
    pub fn was_shown(&self) -> bool {
        self.0.was_shown()
    }

    /// Makes the phone visible to others, which then may offer it something.
    pub fn show(&self) -> Result<()> {
        Ok(self.0.show()?)
    }

    /// Takes the phone off the network, once what is moving has ended.
    pub fn hide(&self) {
        self.0.hide();
    }

    /// Whether somebody is looking at the devices nearby. Only then are they asked for again and
    /// again.
    pub fn look(&self, looking: bool) {
        self.0.look(looking);
    }

    /// Looks for others at every address of the network, also if some were found already.
    pub fn refresh(&self) {
        self.0.refresh();
    }

    /// What there is to show now.
    pub fn state(&self) -> NearbyState {
        self.0.state().into()
    }

    /// Waits until there is something else to show than at `seen`. Null once this is closed.
    pub fn state_after(&self, seen: i64) -> Option<NearbyState> {
        self.0.state_after(seen as u64).map(Into::into)
    }

    /// Offers `files` to the device `id`, and null if it isn't there anymore.
    pub fn send(&self, id: &str, files: Vec<OutgoingFile>) -> Option<Arc<Sending>> {
        let files = files.into_iter().map(Into::into);
        let sending = self.0.send(id, files.collect())?;
        Some(Arc::new(Sending(sending)))
    }

    /// Takes the files of the offer `id`, and null if it was taken back meanwhile.
    pub fn accept(&self, id: &str) -> Option<Arc<Receiving>> {
        Some(Arc::new(Receiving(self.0.accept(id)?)))
    }

    pub fn refuse(&self, id: &str) {
        self.0.refuse(id);
    }

    /// Leaves the text `id`, which was read, out of the state.
    pub fn close_text(&self, id: &str) {
        self.0.close_text(id);
    }

    /// Stops the transfer `id` and tells the other side. One that has ended stays as it is.
    pub fn stop(&self, id: i64) {
        self.0.stop(id as u64);
    }

    /// Leaves the transfer `id`, which has ended, out of the state.
    pub fn forget(&self, id: i64) {
        self.0.forget(id as u64);
    }

    /// Ends the waiting of [`Self::state_after`]. Not called `close`, which Kotlin's side has.
    pub fn finish(&self) {
        self.0.close();
    }
}

/// Files that were offered to another device.
#[derive(uniffi::Object)]
pub struct Sending(nearby::Sending);

#[uniffi::export]
impl Sending {
    /// The transfer this is.
    pub fn id(&self) -> i64 {
        long(self.0.id())
    }

    /// Offers the file at `index`, which didn't arrive, once more after the transfer has ended. That
    /// goes on with it through what this gives, unless it can't.
    pub fn again(&self, index: i32) -> Option<Arc<Self>> {
        let sending = self.0.again(index as usize)?;
        Some(Arc::new(Self(sending)))
    }

    /// Waits for the other side to say which of the files it wants, by their places in what was
    /// offered. Each has to be [sent](Self::send) then.
    pub fn answer(&self) -> Vec<i32> {
        self.0.answer().into_iter().map(int).collect()
    }

    /// Sends the one at `index`, read from what is open as `descriptor`, and closes that. It is null
    /// for a text, and if the file can't be opened. Says whether there is any use in sending the next one.
    pub fn send(&self, index: i32, descriptor: Option<i32>) -> bool {
        let gone = || io::Error::from(io::ErrorKind::NotFound);
        let file = descriptor.ok_or_else(gone);
        let file = file.and_then(|descriptor| opened(descriptor).map_err(io::Error::other));
        self.0.send(index as usize, file)
    }
}

/// The files of an offer that was accepted.
#[derive(uniffi::Object)]
pub struct Receiving(nearby::Receiving);

#[uniffi::export]
impl Receiving {
    /// The transfer this is.
    pub fn id(&self) -> i64 {
        long(self.0.id())
    }

    /// Waits for the next file, and gives null once the transfer has ended. There can be several on
    /// their way at the same time.
    pub fn next(&self) -> Option<Arc<Arriving>> {
        let arriving = self.0.next()?;
        Some(Arc::new(Arriving {
            arriving,
            failure: Mutex::default(),
        }))
    }
}

/// A file that has begun to come. It is written, and then ended.
#[derive(uniffi::Object)]
pub struct Arriving {
    arriving: nearby::Arriving,
    /// Why it couldn't be written
    failure: Mutex<Option<io::Error>>,
}

#[uniffi::export]
impl Arriving {
    /// Its place in the files of the transfer.
    pub fn index(&self) -> i32 {
        int(self.arriving.index())
    }

    /// What it can be called here, with `/` between the folders it is in, if it is a part of one.
    pub fn name(&self) -> String {
        self.arriving.name().to_owned()
    }

    pub fn size(&self) -> i64 {
        long(self.arriving.size())
    }

    /// Writes all of it into the empty file that is open as `descriptor`, and closes that.
    pub fn write(&self, descriptor: i32) -> Result<()> {
        let written = self.arriving.write(opened(descriptor)?);
        written.map_err(|error| {
            let reason = error.to_string();
            let mut failure = self.failure.lock().unwrap_or_else(PoisonError::into_inner);
            *failure = Some(error);
            CoreException::Unreadable { reason }
        })
    }

    /// Tells the other side whether the file is where it belongs now.
    pub fn end(&self, saved: bool) {
        let mut failure = self.failure.lock().unwrap_or_else(PoisonError::into_inner);
        let failure = failure.take();
        self.arriving.end(match saved {
            true => Ok(()),
            false => Err(failure.unwrap_or_else(|| io::Error::other("it wasn't saved"))),
        });
    }
}
