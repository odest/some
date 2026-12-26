//! Runs LocalSend's core: the server others reach this device at, the search for them, and what both
//! say about the transfers that go on.

use std::{
    collections::{HashMap, HashSet},
    io,
    path::PathBuf,
    pin::Pin,
    sync::{
        Arc, Mutex, MutexGuard, OnceLock, PoisonError,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use localsend::{
    discovery::{
        self, DeviceChannel, DiscoveredDevice, DiscoveryConfig, DiscoveryEvent, DiscoveryHandle,
        HttpChannel, Outbound, StatefulDevice,
    },
    http::{
        client::{ClientError, LsHttpClientV2},
        dto_v2::RegisterDtoV2,
        server::{
            self, PeerIp, ServerConfigV2, ServerHandle,
            v2::{PrepareUploadDecisionV2, ServerEventV2, SessionEndReasonV2},
            web::WebConfig,
        },
        state::ClientInfo,
    },
    model::{
        discovery::{DeviceType, PROTOCOL_VERSION_V2, ProtocolType},
        transfer::FileDto,
    },
    multicast::{
        DEFAULT_MULTICAST_GROUP, DEFAULT_MULTICAST_GROUP_V6, DEFAULT_PORT, MulticastDevice,
    },
    util::interface::InterfaceFilter,
};
use tokio::{
    runtime::Handle,
    sync::{Notify, mpsc, oneshot, watch},
    task::JoinSet,
    time::{sleep, timeout},
};
use tokio_util::sync::CancellationToken;

use super::{
    Arriving, Device, End, Failure, Fate, Kind, Me, Offer, Offered, Part, Receiving, Stage, Text,
    Transfer,
    board::{Board, Meter},
    identity::Identity,
    names,
    networks::Networks,
    words::{self, Listener},
};

/// Where others reach this device: where LocalSend is looked for, one of those after it if that is
/// taken, as by LocalSend itself, or any other.
pub const PORTS: &[u16] = &[
    DEFAULT_PORT,
    DEFAULT_PORT + 1,
    DEFAULT_PORT + 2,
    DEFAULT_PORT + 3,
    DEFAULT_PORT + 4,
    0,
];
/// How long a device has to say that it is there. LocalSend gives it half of that, which not every
/// phone manages.
const PATIENCE: Duration = Duration::from_secs(1);
/// How long to wait for answers to an announcement before every address is asked
const GRACE: Duration = Duration::from_secs(1);
/// How often the devices are asked for while somebody looks at them, and whether this device is on
/// another network
const EVERY: Duration = Duration::from_secs(5);
/// How long the server stays for the answers it still has to give
const LAST_WORDS: Duration = Duration::from_secs(2);

/// How a device that runs Some says so, after its model. LocalSend shows that.
const SOME: &str = " · Some";

/// Who looks at the devices nearby.
#[derive(Clone, Copy, Default)]
pub struct Looks {
    /// The user
    pub user: bool,
    /// What looks for other devices that run Some
    pub seeks: bool,
}

/// Something that starts itself again, whose kind the compiler couldn't work out by itself.
type Again = Pin<Box<dyn Future<Output = ()> + Send>>;

/// The server others reach this device at.
struct Server {
    handle: ServerHandle,
    stop: oneshot::Sender<()>,
}

/// The search for others on the networks this device was on when it began.
struct Finder {
    discovery: DiscoveryHandle,
    networks: Networks,
    /// Has every address asked, whoever was found already
    refresh: Notify,
    stop: Mutex<Option<oneshot::Sender<()>>>,
    stopped: CancellationToken,
}

#[derive(Default)]
struct Presence {
    /// Whether this device is to be on the network
    wanted: bool,
    server: Option<Server>,
    finder: Option<Arc<Finder>>,
}

/// An offer that waits for the user.
struct Asked {
    offer: Arc<Offer>,
    /// What the other side calls each file of it
    ids: Vec<String>,
    remote: Remote,
    answer: oneshot::Sender<PrepareUploadDecisionV2>,
}

/// Where the other side of a transfer is, and what it calls the transfer.
#[derive(Clone)]
pub struct Remote {
    pub session: String,
    pub id: String,
    pub channel: HttpChannel,
    /// Everywhere it is known to be. What it says can come from any of these.
    pub hosts: Vec<String>,
}

/// A transfer that hasn't ended.
pub struct Moving {
    pub id: u64,
    sending: bool,
    /// Says that it has ended
    pub ended: CancellationToken,
    /// Known once the other side has agreed
    pub remote: OnceLock<Remote>,
    meter: Mutex<Meter>,
    /// How many files move right now
    pub busy: AtomicUsize,
    /// Whether a file broke off while it came
    pub cut: AtomicBool,
    /// Where what arrives goes
    arriving: Option<mpsc::UnboundedSender<Arriving>>,
    /// The places of what comes in the transfer, by what the other side calls each file
    pub places: HashMap<String, usize>,
}

impl Moving {
    pub fn sending(id: u64) -> Arc<Self> {
        Arc::new(Self {
            id,
            sending: true,
            ended: CancellationToken::new(),
            remote: OnceLock::new(),
            meter: Mutex::default(),
            busy: AtomicUsize::new(0),
            cut: AtomicBool::new(false),
            arriving: None,
            places: HashMap::new(),
        })
    }
}

pub struct Engine {
    pub runtime: Handle,
    pub folder: PathBuf,
    pub me: Me,
    ports: &'static [u16],
    pub board: Board,
    pub looking: watch::Sender<Looks>,
    pub listener: OnceLock<Arc<dyn Listener>>,
    identity: OnceLock<Identity>,
    presence: tokio::sync::Mutex<Presence>,
    asked: Mutex<Option<Asked>>,
    moving: Mutex<HashMap<u64, Arc<Moving>>>,
    /// When a transfer last ended
    ended: Mutex<Option<Instant>>,
    last_id: AtomicU64,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What `device_type` is as a picture.
fn kind(device_type: Option<&DeviceType>) -> Kind {
    match device_type {
        Some(DeviceType::Mobile) => Kind::Phone,
        Some(DeviceType::Desktop) => Kind::Computer,
        _ => Kind::Other,
    }
}

/// A device as it is shown.
fn device(id: &str, name: &str, model: Option<&str>, device_type: Option<&DeviceType>) -> Device {
    let without = model.and_then(|model| model.strip_suffix(SOME));
    let runs_some = without.is_some();
    let model = without.or(model).and_then(names::said);
    Device {
        id: id.to_owned(),
        name: names::said(name)
            .or_else(|| model.clone())
            .unwrap_or_else(|| "LocalSend".to_owned()),
        model,
        kind: kind(device_type),
        runs_some,
    }
}

/// Whether the last request on one of its addresses was answered.
fn is_reachable(device: &StatefulDevice) -> bool {
    let mut channels = device.channels.values();
    channels.any(|channel| matches!(channel.outbound, Outbound::Reachable(_)))
}

/// The text that `files` is, if it is one to be shown rather than files to be saved.
fn text_of(files: &HashMap<String, FileDto>) -> Option<&String> {
    let mut all = files.values();
    let (Some(file), None) = (all.next(), all.next()) else {
        return None;
    };
    let is_text = file.file_type.starts_with("text");
    file.preview.as_ref().filter(|_| is_text)
}

impl Engine {
    pub fn new(runtime: Handle, folder: PathBuf, me: Me, ports: &'static [u16]) -> Self {
        Self {
            runtime,
            folder,
            me,
            ports,
            board: Board::default(),
            looking: watch::Sender::default(),
            listener: OnceLock::new(),
            identity: OnceLock::new(),
            presence: tokio::sync::Mutex::default(),
            asked: Mutex::default(),
            moving: Mutex::default(),
            ended: Mutex::default(),
            last_id: AtomicU64::new(0),
        }
    }

    /// Tests are only among themselves, not on the network this computer is on.
    fn is_alone(&self) -> bool {
        self.ports != PORTS
    }

    fn device_type(&self) -> DeviceType {
        match self.me.kind {
            Kind::Phone => DeviceType::Mobile,
            Kind::Computer => DeviceType::Desktop,
            Kind::Other => DeviceType::Headless,
        }
    }

    /// What this device tells others about itself, being reached at `port`.
    pub fn about(&self, port: u16) -> RegisterDtoV2 {
        RegisterDtoV2 {
            alias: self.me.name.clone(),
            version: PROTOCOL_VERSION_V2.to_owned(),
            device_model: Some(format!("{}{SOME}", self.me.model)),
            device_type: Some(self.device_type()),
            fingerprint: self.id().to_owned(),
            port,
            protocol: ProtocolType::Https,
            download: false,
        }
    }

    /// What others know this device by. Empty before it was shown.
    fn id(&self) -> &str {
        self.identity.get().map_or("", |identity| &identity.id)
    }

    /// A client that only talks to the device `id`, or to any if there is none.
    pub fn client(
        &self,
        id: Option<&str>,
        patience: Option<Duration>,
    ) -> Result<LsHttpClientV2, ClientError> {
        let (key, certificate) = self.identity.get().map(Identity::pair).unwrap_or_default();
        LsHttpClientV2::try_new(key, certificate, id.map(str::to_owned), patience)
    }

    // On the network and off it

    pub async fn show(self: &Arc<Self>) -> io::Result<()> {
        let mut presence = self.presence.lock().await;
        if self.identity.get().is_none() {
            let folder = self.folder.clone();
            let made = self.runtime.spawn_blocking(move || Identity::of(&folder));
            _ = self.identity.set(made.await.map_err(io::Error::other)??);
        }
        if presence.server.is_none() {
            presence.server = Some(self.serve().await?);
        }
        presence.wanted = true;
        if presence.finder.is_none() {
            let port = presence.server.as_ref().map(|server| server.handle.port());
            presence.finder = Some(self.find(port.unwrap_or_default()).await);
        }
        self.board.change(|state| state.visible = true);
        Ok(())
    }

    pub async fn hide(self: &Arc<Self>) {
        let mut presence = self.presence.lock().await;
        presence.wanted = false;
        self.lose(&mut presence).await;
        self.board.change(|state| state.visible = false);
        if let Some(asked) = self.taken_offer(None) {
            _ = asked.answer.send(PrepareUploadDecisionV2::Decline);
        }
        drop(presence);
        self.settle().await;
    }

    /// Stops the server if this device is hidden and nothing moves anymore.
    async fn settle(&self) {
        let ended = *lock(&self.ended);
        if let Some(ended) = ended {
            // The last file still has to be answered for.
            sleep(LAST_WORDS.saturating_sub(ended.elapsed())).await;
        }
        let mut presence = self.presence.lock().await;
        if presence.wanted || !lock(&self.moving).is_empty() {
            return;
        }
        if let Some(server) = presence.server.take() {
            _ = server.stop.send(());
            server.handle.wait_stopped().await;
        }
    }

    /// Starts the server on the first port that is free.
    async fn serve(self: &Arc<Self>) -> io::Result<Server> {
        let info = self.about(0);
        let info = ClientInfo {
            alias: info.alias,
            version: info.version,
            device_model: info.device_model,
            device_type: info.device_type,
            token: info.fingerprint,
        };
        let mut failed = None;
        for port in self.ports {
            let (event_tx, events) = mpsc::channel(64);
            let (stop, stopped) = oneshot::channel();
            let v2 = ServerConfigV2 {
                pin: None,
                // What arrives is checked here, where it can still be left out.
                verify_checksums: false,
                event_tx,
            };
            let tls = self.identity.get().map(Identity::for_server);
            let (info, web) = (info.clone(), WebConfig::default());
            match server::start_with_port(*port, tls, info, None, Some(v2), web, stopped).await {
                Ok(handle) => {
                    log::info!("others reach this device at port {}", handle.port());
                    tokio::spawn(self.clone().listen(events));
                    return Ok(Server { handle, stop });
                }
                Err(error) => {
                    log::info!("port {port} can't be used: {error}");
                    failed = Some(error);
                }
            }
        }
        Err(io::Error::other(
            failed.map_or_else(String::new, |error| error.to_string()),
        ))
    }

    /// Starts to look for others, and answers those who look, all of whom are told that this device
    /// is at `port`.
    async fn find(self: &Arc<Self>, port: u16) -> Arc<Finder> {
        let networks = tokio::task::spawn_blocking(Networks::now).await;
        let networks = networks.unwrap_or_default();
        let (event_tx, mut events) = mpsc::channel(64);
        let (stop, stop_rx) = oneshot::channel();
        let about = self.about(port);
        let discovery = discovery::start(
            DiscoveryConfig {
                group: DEFAULT_MULTICAST_GROUP,
                group_v6: Some(DEFAULT_MULTICAST_GROUP_V6),
                port: DEFAULT_PORT,
                interface_filter: if self.is_alone() {
                    InterfaceFilter {
                        whitelist: Some(Vec::new()),
                        blacklist: None,
                    }
                } else {
                    networks.filter()
                },
                device: MulticastDevice {
                    alias: about.alias,
                    version: about.version,
                    device_model: about.device_model,
                    device_type: about.device_type,
                    fingerprint: about.fingerprint,
                    port,
                    protocol: about.protocol,
                    download: false,
                },
                identity: self
                    .identity
                    .get()
                    .expect("made before anything is found")
                    .for_discovery(),
                timeout: PATIENCE,
                event_tx: Some(event_tx),
            },
            stop_rx,
        )
        .await;
        if let Some(error) = discovery.multicast_error() {
            log::info!("others can't be called: {error:#}");
        }
        let addresses = networks.likely_first();
        self.board.change(|state| {
            state.offline = addresses.is_empty();
            state.addresses = addresses;
            state.port = port;
        });

        let finder = Arc::new(Finder {
            discovery,
            networks,
            refresh: Notify::new(),
            stop: Mutex::new(Some(stop)),
            stopped: CancellationToken::new(),
        });
        tokio::spawn({
            let (engine, finder) = (self.clone(), finder.clone());
            async move {
                while let Some(event) = tokio::select! {
                    () = finder.stopped.cancelled() => None,
                    event = events.recv() => event,
                } {
                    match event {
                        DiscoveryEvent::MulticastFailed => {
                            tokio::spawn(engine.clone().find_again(finder.clone()));
                        }
                        _ => engine.list(&finder),
                    }
                }
            }
        });
        tokio::spawn({
            let (engine, finder) = (self.clone(), finder.clone());
            async move {
                let stopped = finder.stopped.clone();
                tokio::select! {
                    () = stopped.cancelled() => {}
                    () = engine.search(finder) => {}
                }
            }
        });
        if let Some(listener) = self.listener.get() {
            listener.shown();
        }
        finder
    }

    /// Ends the search for others, who then don't see this device anymore either.
    async fn lose(&self, presence: &mut Presence) {
        let Some(finder) = presence.finder.take() else {
            return;
        };
        finder.stopped.cancel();
        if let Some(stop) = lock(&finder.stop).take() {
            _ = stop.send(());
        }
        finder.discovery.wait_stopped().await;
        self.board.change(|state| state.refreshing = false);
        self.show_devices(Vec::new());
    }

    /// Starts the search again, on the networks there are now, unless `old` isn't what searches
    /// anymore.
    fn find_again(self: Arc<Self>, old: Arc<Finder>) -> Again {
        Box::pin(async move {
            let mut presence = self.presence.lock().await;
            let current = presence.finder.as_ref();
            if !current.is_some_and(|current| Arc::ptr_eq(current, &old)) {
                return;
            }
            self.lose(&mut presence).await;
            if let Some(port) = presence.server.as_ref().map(|server| server.handle.port()) {
                presence.finder = Some(self.find(port).await);
            }
        })
    }

    /// Starts the server again, which the system has stopped.
    fn serve_again(self: Arc<Self>) -> Again {
        Box::pin(async move {
            let mut presence = self.presence.lock().await;
            if let Some(server) = presence.server.take() {
                server.handle.wait_stopped().await;
            }
            self.lose(&mut presence).await;
            if !presence.wanted && lock(&self.moving).is_empty() {
                return;
            }
            match self.serve().await {
                Ok(server) => {
                    if presence.wanted {
                        presence.finder = Some(self.find(server.handle.port()).await);
                    }
                    presence.server = Some(server);
                }
                Err(error) => {
                    log::warn!("this device can't be reached anymore: {error}");
                    self.board.change(|state| state.visible = false);
                }
            }
        })
    }

    // The others

    /// Shows those that can be sent to.
    fn list(&self, finder: &Finder) {
        if finder.stopped.is_cancelled() {
            return;
        }
        let devices = finder.discovery.devices();
        let devices = devices.iter().filter(|device| is_reachable(device));
        let devices = devices
            .map(|StatefulDevice { device: about, .. }| {
                let model = about.device_model.as_deref();
                let device_type = about.device_type.as_ref();
                device(&about.fingerprint, &about.alias, model, device_type)
            })
            .collect();
        self.show_devices(devices);
    }

    /// Shows those that can be sent to as they are by now.
    pub async fn list_anew(&self) {
        let finder = self.presence.lock().await.finder.clone();
        if let Some(finder) = finder {
            self.list(&finder);
        }
    }

    fn show_devices(&self, devices: Vec<Device>) {
        if let Some(listener) = self.listener.get() {
            listener.found(&devices);
        }
        self.board.change(|state| state.devices = devices);
    }

    /// Has the others looked for at every address.
    pub async fn refresh(&self) {
        let presence = self.presence.lock().await;
        if let Some(finder) = &presence.finder {
            self.board.change(|state| state.refreshing = true);
            finder.refresh.notify_one();
        }
    }

    /// Calls the others and looks whether they are still there, for as long as somebody wants to
    /// know, and begins again on another network.
    async fn search(self: Arc<Self>, finder: Arc<Finder>) {
        let mut looking = self.looking.subscribe();
        // Those who look now see this device at once.
        finder.discovery.announce().await;
        let mut missed = HashSet::new();
        // Whether every address is asked in any case
        let mut everywhere = false;
        loop {
            let looks = *looking.borrow_and_update();
            let looks = looks.user || looks.seeks;
            let mut again = false;
            if everywhere || looks {
                again = self.look_around(&finder, &mut missed, everywhere).await;
            }
            if everywhere && !again {
                self.board.change(|state| state.refreshing = false);
            }
            everywhere = again
                || tokio::select! {
                    () = sleep(EVERY) => false,
                    _ = looking.changed() => false,
                    () = finder.refresh.notified() => true,
                };
            let networks = tokio::task::spawn_blocking(Networks::now).await;
            if networks.is_ok_and(|networks| networks != finder.networks) {
                log::info!("this device is on another network");
                tokio::spawn(self.clone().find_again(finder.clone()));
                return;
            }
        }
    }

    /// Calls the others, looks whether those that were found are still there, and asks every address
    /// if there is nobody or it is to be done `everywhere`. Says whether that was broken off to begin
    /// once more.
    async fn look_around(
        &self,
        finder: &Arc<Finder>,
        missed: &mut HashSet<String>,
        everywhere: bool,
    ) -> bool {
        let ask = async {
            self.check(finder, missed).await;
            sleep(GRACE).await;
            let is_enough = finder.discovery.devices().iter().any(is_reachable) && !everywhere;
            if self.is_alone() || is_enough {
                return false;
            }
            // Not every network lets a call through to everyone on it.
            let mut asked = JoinSet::new();
            for address in finder.networks.to_ask() {
                let finder = finder.clone();
                asked.spawn(async move {
                    let (port, protocol) = (DEFAULT_PORT, ProtocolType::Https);
                    let found = finder.discovery.scan_subnet(address, port, protocol).await;
                    if let Err(error) = found {
                        log::warn!("couldn't ask a network: {error}");
                    }
                });
            }
            loop {
                tokio::select! {
                    done = asked.join_next() => if done.is_none() {
                        return false;
                    },
                    // Somebody who came after their address was asked would be missed.
                    () = finder.refresh.notified() => {
                        asked.shutdown().await;
                        return true;
                    }
                }
            }
        };
        tokio::join!(finder.discovery.announce(), ask).1
    }

    /// Asks those that were there whether they still are. One that doesn't answer, rather than
    /// refusing to, is given a second chance: its name is then in `missed`.
    async fn check(&self, finder: &Arc<Finder>, missed: &mut HashSet<String>) {
        let mut asked = JoinSet::new();
        for device in finder.discovery.devices() {
            let channel = device.get_best_channel().and_then(DeviceChannel::http);
            let Some(channel) = channel.filter(|_| is_reachable(&device)).cloned() else {
                continue;
            };
            let (finder, id) = (finder.clone(), device.device.fingerprint.clone());
            asked.spawn(async move {
                let HttpChannel {
                    host,
                    port,
                    protocol,
                } = &channel;
                let answer = finder.discovery.discover(host, *port, *protocol).await;
                (id, channel, answer.err())
            });
        }
        while let Some(answer) = asked.join_next().await {
            let Ok((id, channel, error)) = answer else {
                continue;
            };
            match error {
                Some(error) if error.is_unreachable() => {
                    let is_slow =
                        matches!(&error, ClientError::Reqwest(error) if error.is_timeout());
                    if is_slow && missed.insert(id.clone()) {
                        continue;
                    }
                    let channel = DeviceChannel::Http(channel);
                    let reason = Err(error.to_string());
                    finder.discovery.report_outbound(&id, channel, reason);
                }
                _ => {
                    missed.remove(&id);
                }
            }
        }
        self.list(finder);
    }

    /// The device `id` and everywhere it was seen, what works best first.
    pub async fn found(&self, id: &str) -> Option<(Device, Vec<HttpChannel>)> {
        let finder = self.presence.lock().await.finder.clone()?;
        let found = finder.discovery.device_by_fingerprint(id)?;
        let channels = found.get_ranked_channels().into_iter();
        let channels = channels.filter_map(DeviceChannel::http).cloned().collect();
        let about = &found.device;
        let model = about.device_model.as_deref();
        let device = device(id, &about.alias, model, about.device_type.as_ref());
        Some((device, channels))
    }

    /// Notes whether the device `id` could be reached through `channel`.
    pub async fn tried(&self, id: &str, channel: &HttpChannel, result: Result<(), String>) {
        let finder = self.presence.lock().await.finder.clone();
        if let Some(finder) = finder {
            let channel = DeviceChannel::Http(channel.clone());
            finder.discovery.report_outbound(id, channel, result);
        }
    }

    /// The port others reach this device at.
    pub async fn port(&self) -> u16 {
        let presence = self.presence.lock().await;
        let server = presence.server.as_ref();
        server.map_or(DEFAULT_PORT, |server| server.handle.port())
    }

    /// Whether the other side of a transfer is still there.
    pub async fn answers(&self, remote: &Remote) -> bool {
        let HttpChannel {
            host,
            port,
            protocol,
        } = &remote.channel;
        let Ok(client) = self.client(remote.pinned(), Some(3 * PATIENCE)) else {
            return false;
        };
        let about = self.about(self.port().await);
        let answer = client.register(*protocol, host, *port, about).await;
        !answer.is_err_and(|error| error.is_unreachable())
    }

    /// Finds the device at `port` of this computer.
    #[cfg(test)]
    pub async fn meet(&self, port: u16) {
        let finder = self.presence.lock().await.finder.clone().unwrap();
        let met = finder
            .discovery
            .discover("127.0.0.1", port, ProtocolType::Https);
        met.await.unwrap().unwrap();
        self.list(&finder);
    }

    /// Leaves the network without a word, as an app that is closed does.
    #[cfg(test)]
    pub async fn vanish(&self) {
        let mut presence = self.presence.lock().await;
        let server = presence.server.take().unwrap();
        _ = server.stop.send(());
        server.handle.wait_stopped().await;
    }

    // What the others ask for

    async fn listen(self: Arc<Self>, mut events: mpsc::Receiver<ServerEventV2>) {
        while let Some(event) = events.recv().await {
            match event {
                ServerEventV2::Register { ip, info } => self.registered(ip, info).await,
                ServerEventV2::PrepareUpload {
                    session_id,
                    ip,
                    info,
                    sender_fingerprint,
                    files,
                    decision_tx,
                } => {
                    let Some(id) = sender_fingerprint else {
                        _ = decision_tx.send(PrepareUploadDecisionV2::Decline);
                        continue;
                    };
                    if files.values().any(|file| words::word_of(file).is_some())
                        && info.fingerprint == id
                    {
                        // It is to be answered, also if it wasn't found here yet.
                        self.known(ip, &info).await;
                    }
                    let remote = Remote {
                        session: session_id,
                        id,
                        channel: HttpChannel {
                            host: ip.to_string(),
                            port: info.port,
                            protocol: info.protocol,
                        },
                        hosts: vec![ip.to_string()],
                    };
                    self.offered(remote, &info, files, decision_tx);
                }
                ServerEventV2::PrepareUploadAborted { session_id } => {
                    self.taken_offer(Some(&session_id));
                }
                ServerEventV2::FileUpload {
                    session_id,
                    file,
                    target_tx,
                    ..
                } => {
                    let moving = self.moving_as(&session_id, false);
                    // Letting go of the target refuses the file.
                    if let Some((moving, queue)) =
                        moving.and_then(|moving| Some((moving.clone(), moving.arriving.clone()?)))
                    {
                        _ = queue.send(Arriving::new(self.clone(), moving, file, target_tx));
                    }
                }
                ServerEventV2::SessionEnd { session_id, reason } => {
                    if let Some(moving) = self.moving_as(&session_id, false) {
                        match reason {
                            SessionEndReasonV2::Finished => {
                                tokio::spawn(self.clone().finish(moving));
                            }
                            SessionEndReasonV2::Cancelled => {
                                self.end(moving.id, End::StoppedThere);
                            }
                        }
                    }
                }
                ServerEventV2::CancelReceived { ip, session_id } => {
                    // Also of what comes: a file that breaks off as the last one ends the session
                    // before its sender says why.
                    let moving = self.moving_as(&session_id, true);
                    let moving = moving.or_else(|| self.moving_as(&session_id, false));
                    let is_theirs = |moving: &Arc<Moving>| {
                        let remote = moving.remote.get();
                        remote.is_some_and(|remote| remote.hosts.contains(&ip.to_string()))
                    };
                    if let Some(moving) = moving.filter(is_theirs) {
                        self.end(moving.id, End::StoppedThere);
                    }
                }
                ServerEventV2::ListenerFailed { error } => {
                    log::warn!("the system has stopped the server: {error}");
                    tokio::spawn(self.clone().serve_again());
                }
            }
        }
    }

    /// The transfer that both sides call `session`, if it goes on.
    fn moving_as(&self, session: &str, sending: bool) -> Option<Arc<Moving>> {
        let moving = lock(&self.moving);
        let is_it = |moving: &&Arc<Moving>| {
            let remote = moving.remote.get();
            moving.sending == sending && remote.is_some_and(|remote| remote.session == session)
        };
        moving.values().find(is_it).cloned()
    }

    /// Notes where a device is that has a word for this one, unless that is known.
    async fn known(&self, ip: PeerIp, info: &RegisterDtoV2) {
        if self.found(&info.fingerprint).await.is_none() {
            self.registered(ip, info.clone()).await;
        }
    }

    /// Another device says that it is there.
    async fn registered(&self, ip: PeerIp, info: RegisterDtoV2) {
        if info.fingerprint == self.id() {
            return;
        }
        let finder = self.presence.lock().await.finder.clone();
        let Some(finder) = finder else {
            return;
        };
        let (id, host) = (info.fingerprint, ip.to_string());
        let (port, protocol) = (info.port, info.protocol);
        let channel = DeviceChannel::Http(HttpChannel {
            host: host.clone(),
            port,
            protocol,
        });
        let device = DiscoveredDevice {
            alias: info.alias,
            version: info.version,
            device_model: info.device_model,
            device_type: info.device_type,
            fingerprint: id.clone(),
            channel: channel.clone(),
            download: info.download,
        };
        finder.discovery.observe_inbound(device).await;
        // LocalSend's core tries one that it couldn't reach again only once it hears it by multicast,
        // which not every network lets through.
        let known = finder.discovery.device_by_fingerprint(&id);
        let was_gone = known
            .and_then(|known| known.channels.get(&channel).cloned())
            .is_some_and(|channel| matches!(channel.outbound, Outbound::Failed(_)));
        if was_gone {
            tokio::spawn(async move {
                let answer = finder.discovery.discover(&host, port, protocol).await;
                if let Err(error) = answer {
                    log::info!("a device that called can't be reached: {error}");
                }
            });
        }
    }

    fn offered(
        self: &Arc<Self>,
        remote: Remote,
        info: &RegisterDtoV2,
        files: HashMap<String, FileDto>,
        answer: oneshot::Sender<PrepareUploadDecisionV2>,
    ) {
        if !self.board.read(|state| state.visible) {
            _ = answer.send(PrepareUploadDecisionV2::Decline);
            return;
        }
        let model = info.device_model.as_deref();
        let from = device(&remote.id, &info.alias, model, info.device_type.as_ref());
        if let Some(word) = files.values().find_map(words::word_of) {
            let listener = self.listener.get();
            let is_heard = listener.is_some_and(|listener| listener.heard(from, word.clone()));
            _ = answer.send(match is_heard {
                true => PrepareUploadDecisionV2::Accept(HashSet::new()),
                false => PrepareUploadDecisionV2::Decline,
            });
            return;
        }
        if let Some(text) = text_of(&files) {
            let text = Text {
                id: remote.session,
                from,
                text: text.clone(),
            };
            _ = answer.send(match self.shown_text(text) {
                // All of it is here already, so there is no file to ask for.
                true => PrepareUploadDecisionV2::Accept(HashSet::new()),
                false => PrepareUploadDecisionV2::Decline,
            });
            return;
        }
        let mut offered: Vec<(String, Offered)> = files
            .into_iter()
            .map(|(id, file)| {
                let name = names::file_path(&file.file_name);
                let size = file.size;
                (id, Offered { name, size })
            })
            .collect();
        offered.sort_by_cached_key(|(_, file)| file.name.to_lowercase());
        let (ids, offered) = offered.into_iter().unzip();
        let offer = Offer {
            id: remote.session.clone(),
            from,
            files: offered,
        };
        let offer = Arc::new(offer);
        *lock(&self.asked) = Some(Asked {
            offer: offer.clone(),
            ids,
            remote,
            answer,
        });
        self.board.change(|state| state.offer = Some(offer));
    }

    /// Shows `text`, unless there are too many already that nobody has closed.
    fn shown_text(&self, text: Text) -> bool {
        const MOST: usize = 20;
        self.board.change(|state| {
            let has_room = state.texts.len() < MOST;
            if has_room {
                state.texts.push(Arc::new(text));
            }
            has_room
        })
    }

    pub fn new_id(&self) -> u64 {
        self.last_id.fetch_add(1, Ordering::Relaxed) + 1
    }

    fn incoming(&self, offer: &Offer) -> Transfer {
        Transfer {
            id: self.new_id(),
            device: offer.from.clone(),
            sending: false,
            stage: Stage::Moving,
            files: offer
                .files
                .iter()
                .map(|file| Part::new(&file.name, file.size))
                .collect(),
            speed: 0,
        }
    }

    /// Takes the offer `id`, or whichever there is, which isn't shown anymore then.
    fn taken_offer(&self, id: Option<&str>) -> Option<Asked> {
        let mut asked = lock(&self.asked);
        let is_it = |asked: &mut Asked| id.is_none_or(|id| asked.offer.id == id);
        let taken = asked.take_if(is_it)?;
        self.board.change(|state| state.offer = None);
        Some(taken)
    }

    pub fn refuse(&self, id: &str) {
        if let Some(asked) = self.taken_offer(Some(id)) {
            _ = asked.answer.send(PrepareUploadDecisionV2::Decline);
        }
    }

    pub fn accept(self: Arc<Self>, id: &str) -> Option<Receiving> {
        let asked = self.taken_offer(Some(id))?;
        let transfer = self.incoming(&asked.offer);
        let (arriving, queue) = mpsc::unbounded_channel();
        let all = asked.ids.iter().cloned().collect();
        let places = asked.ids.into_iter().enumerate();
        let places = places.map(|(index, id)| (id, index)).collect();
        let moving = Arc::new(Moving {
            id: transfer.id,
            sending: false,
            ended: CancellationToken::new(),
            remote: OnceLock::from(asked.remote),
            meter: Mutex::default(),
            busy: AtomicUsize::new(0),
            cut: AtomicBool::new(false),
            arriving: Some(arriving),
            places,
        });
        self.begin(moving.clone(), transfer);
        if asked
            .answer
            .send(PrepareUploadDecisionV2::Accept(all))
            .is_err()
        {
            // It was taken back at this very moment.
            self.end(moving.id, End::StoppedThere);
        }
        Some(Receiving::new(self, moving, queue))
    }

    // Transfers

    /// Has `moving` stopped and told about like any other that hasn't ended.
    pub fn go_on(&self, moving: Arc<Moving>) {
        lock(&self.moving).insert(moving.id, moving);
    }

    pub fn begin(&self, moving: Arc<Moving>, transfer: Transfer) {
        self.go_on(moving);
        self.board
            .change(|state| state.transfers.insert(0, transfer));
    }

    /// Counts `bytes` more of the file at `index` of `moving`.
    pub fn moved(&self, moving: &Moving, index: usize, bytes: u64) {
        let meter = &mut lock(&moving.meter);
        self.board.moved(moving.id, index, bytes, meter);
    }

    /// Ends the transfer `id`, unless it has ended before, and tells the other side if it can't
    /// know.
    pub fn end(self: &Arc<Self>, id: u64, end: End) {
        let Some(moving) = lock(&self.moving).remove(&id) else {
            return;
        };
        moving.ended.cancel();
        *lock(&self.ended) = Some(Instant::now());
        self.board.transfer(id, |transfer| {
            if transfer.has_begun() {
                for file in transfer.files.iter_mut().filter(|file| file.is_ahead()) {
                    file.fate = Fate::Failed(Failure::Left);
                }
            }
            transfer.stage = Stage::Ended(end);
            transfer.speed = 0;
        });
        let engine = self.clone();
        self.runtime.spawn(async move {
            if matches!(end, End::StoppedHere | End::Full | End::Lost) {
                engine.tell(&moving).await;
            }
            engine.settle().await;
        });
    }

    /// Ends `moving`, of whose files no more come.
    async fn finish(self: Arc<Self>, moving: Arc<Moving>) {
        /// How long a sender that has stopped may take to say so
        const EXPLAINED: Duration = Duration::from_secs(1);
        let why = async {
            // What broke off as the last one is still being given up.
            while moving.busy.load(Ordering::Relaxed) > 0 {
                sleep(Duration::from_millis(10)).await;
            }
            if !moving.cut.load(Ordering::Relaxed) {
                return End::Done;
            }
            sleep(EXPLAINED).await;
            match moving.remote.get() {
                Some(remote) if !self.answers(remote).await => End::Lost,
                // It couldn't read that file.
                _ => End::Done,
            }
        };
        tokio::select! {
            () = moving.ended.cancelled() => {}
            end = why => self.end(moving.id, end),
        }
    }

    /// Tells the other side of `moving` that it has been stopped here.
    async fn tell(&self, moving: &Moving) {
        let Some(remote) = moving.remote.get() else {
            return;
        };
        if !moving.sending {
            let presence = self.presence.lock().await;
            if let Some(server) = &presence.server {
                server.handle.cancel_v2_session(&remote.session).await;
            }
        }
        let HttpChannel {
            host,
            port,
            protocol,
        } = &remote.channel;
        let told = match self.client(remote.pinned(), Some(3 * PATIENCE)) {
            Ok(client) => {
                let told = client.cancel(*protocol, host, *port, &remote.session);
                timeout(5 * PATIENCE, told).await.unwrap_or(Ok(()))
            }
            Err(error) => Err(error),
        };
        if let Err(error) = told {
            log::info!("the other side doesn't know that it was stopped: {error}");
        }
    }
}

impl Remote {
    /// What its certificate has to be. Without encryption there is none.
    pub fn pinned(&self) -> Option<&str> {
        pinned(&self.id, self.channel.protocol)
    }
}

/// What the certificate of the device `id` has to be through `protocol`.
pub fn pinned(id: &str, protocol: ProtocolType) -> Option<&str> {
    (protocol == ProtocolType::Https).then_some(id)
}
