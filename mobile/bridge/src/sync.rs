use some_core::sync::{self, Link, Step};

use crate::library::UserLibrary;
use crate::nearby::{DeviceKind, Nearby, NearbyDevice};

/// Keeps the library the same on the user's devices. See `some_core::sync`.
#[derive(uniffi::Object)]
pub struct DeviceSync(sync::DeviceSync);

/// Where a paired device stands.
#[derive(uniffi::Enum)]
pub enum DeviceLink {
    /// It isn't on the network, or doesn't sync right now.
    Away,
    Here,
    Syncing,
    /// This phone's Some is too old for the other one.
    OldHere,
    /// The other device's Some is too old for this one.
    OldThere,
}

/// A device that the library is the same on.
#[derive(uniffi::Record)]
pub struct PairedDevice {
    pub id: String,
    pub name: String,
    pub kind: DeviceKind,
    pub link: DeviceLink,
    /// When everything was last the same, in milliseconds since 1970
    pub synced: Option<i64>,
}

/// How far a pairing is.
#[derive(uniffi::Enum)]
pub enum PairingStep {
    /// The other device is being asked.
    Asking,
    /// The user is to say whether both devices show this code, which is in two halves.
    Compare { code: String },
    /// The user has done so here, but not yet there.
    Waiting,
    /// The other device doesn't answer, or the user has declined there.
    Failed,
    /// This phone's Some is too old for the other one.
    OldHere,
    /// The other device's Some is too old for this one.
    OldThere,
}

/// A device that is being added, or wants to be.
#[derive(uniffi::Record)]
pub struct DevicePairing {
    pub device: NearbyDevice,
    /// Whether it has asked, rather than this phone
    pub asked_there: bool,
    pub step: PairingStep,
}

/// Everything there is to show.
#[derive(uniffi::Record)]
pub struct SyncState {
    /// For [`DeviceSync::state_after`]
    pub count: i64,
    pub on: bool,
    pub devices: Vec<PairedDevice>,
    /// Whether the user is adding a device
    pub adding: bool,
    /// The devices that can be added
    pub around: Vec<NearbyDevice>,
    pub pairing: Option<DevicePairing>,
}

impl From<sync::Paired> for PairedDevice {
    fn from(device: sync::Paired) -> Self {
        Self {
            id: device.id,
            name: device.name,
            kind: device.kind.into(),
            link: match device.link {
                Link::Away => DeviceLink::Away,
                Link::Here => DeviceLink::Here,
                Link::Syncing => DeviceLink::Syncing,
                Link::Old { here: true } => DeviceLink::OldHere,
                Link::Old { here: false } => DeviceLink::OldThere,
            },
            synced: device.synced,
        }
    }
}

impl From<sync::Pairing> for DevicePairing {
    fn from(pairing: sync::Pairing) -> Self {
        Self {
            device: pairing.device.into(),
            asked_there: pairing.asked_there,
            step: match pairing.step {
                Step::Asking => PairingStep::Asking,
                Step::Compare(code) => PairingStep::Compare { code },
                Step::Waiting => PairingStep::Waiting,
                Step::Failed => PairingStep::Failed,
                Step::Old { here: true } => PairingStep::OldHere,
                Step::Old { here: false } => PairingStep::OldThere,
            },
        }
    }
}

impl From<(u64, sync::State)> for SyncState {
    fn from((count, state): (u64, sync::State)) -> Self {
        Self {
            count: i64::try_from(count).unwrap_or(i64::MAX),
            on: state.on,
            devices: state.devices.into_iter().map(Into::into).collect(),
            adding: state.adding,
            around: state.around.into_iter().map(Into::into).collect(),
            pairing: state.pairing.map(Into::into),
        }
    }
}

#[uniffi::export]
impl DeviceSync {
    /// Keeps `library` the same on the devices that `nearby` reaches, of which there can only be one.
    #[uniffi::constructor]
    pub fn new(library: &UserLibrary, nearby: &Nearby) -> Self {
        Self(sync::DeviceSync::new(library.0.clone(), nearby.0.clone()))
    }

    /// What there is to show now.
    pub fn state(&self) -> SyncState {
        self.0.state().into()
    }

    /// Waits until there is something else to show than at `seen`. Null once this is closed.
    pub fn state_after(&self, seen: i64) -> Option<SyncState> {
        self.0.state_after(seen as u64).map(Into::into)
    }

    /// Whether somebody looks at the paired devices. Only then is it noticed soon that one has gone.
    pub fn look(&self, looking: bool) {
        self.0.look(looking);
    }

    /// Whether the paired devices get the same. If there are none, one has to be added first.
    pub fn turn(&self, on: bool) {
        self.0.turn(on);
    }

    /// Begins to look for a device to add, or ends that along with the pairing, whoever has asked.
    pub fn add(&self, adding: bool) {
        self.0.add(adding);
    }

    /// Asks the device `id`, which is one of those around.
    pub fn pair(&self, id: &str) {
        self.0.pair(id);
    }

    /// Says that both devices show the same code.
    pub fn agree(&self) {
        self.0.agree();
    }

    /// Has the device `id` go its own way. What is there stays, as it does here.
    pub fn unpair(&self, id: &str) {
        self.0.unpair(id);
    }

    /// Asks the device `id` for what has changed right now.
    pub fn sync(&self, id: &str) {
        self.0.sync(id);
    }
}
