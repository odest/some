//! Files that go to the devices on the same network, and those that come from them.

use std::{
    collections::{HashMap, HashSet},
    fs::{DirEntry, File},
    io, mem,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
};

use gpui_kit::*;
use some_core::{
    Saving,
    nearby::{Arriving, Device, End, Offer, Outgoing, Receiving, Sending, Stage, State, Transfer},
    place_file,
};

use crate::{
    app::{Dialog, Page, Section, SomeApp, Tab},
    downloads::{PartFile, folder_of_parts},
    feeds::away,
    language::texts,
    local::{self, Form, form},
    media::Media,
    shell, system, words,
};

/// Something that was picked to be sent.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Picked {
    /// What the other side calls it, with `/` between the folders it is in
    pub name: String,
    pub size: u64,
    pub what: What,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum What {
    File(PathBuf),
    /// A picture that was copied. The file it is in is there for as long as this is.
    Copied(Arc<PartFile>),
    Text(SharedString),
}

impl Picked {
    pub fn text(text: impl Into<SharedString>) -> Self {
        let text = text.into();
        let Outgoing { name, size, .. } = Outgoing::text(text.to_string());
        Self {
            name,
            size,
            what: What::Text(text),
        }
    }

    /// What a copied picture is, unless it can't be put into a file.
    fn copied(image: &Image) -> io::Result<Self> {
        let ending = match image.format() {
            ImageFormat::Jpeg => "jpg",
            ImageFormat::Webp => "webp",
            ImageFormat::Gif => "gif",
            ImageFormat::Bmp => "bmp",
            ImageFormat::Tiff => "tiff",
            _ => "png",
        };
        let file = PartFile::ending_in(ending)?;
        std::fs::write(file.path(), image.bytes())?;
        Ok(Self {
            name: format!("{}.{ending}", texts::transfer_copied_picture()),
            size: image.bytes().len() as u64,
            what: What::Copied(Arc::new(file)),
        })
    }

    /// Where it is, unless it is a text.
    pub fn path(&self) -> Option<&Path> {
        match &self.what {
            What::File(path) => Some(path),
            What::Copied(file) => Some(file.path()),
            What::Text(_) => None,
        }
    }

    /// What it is called in a list: a text by how it begins.
    pub fn title(&self) -> SharedString {
        const SHOWN: usize = 40;
        let What::Text(text) = &self.what else {
            let name = self.name.rsplit('/').next();
            return name.unwrap_or_default().to_owned().into();
        };
        let line = text.trim().lines().next().unwrap_or_default();
        let begins: String = line.chars().take(SHOWN).collect();
        let is_all = begins.len() == text.trim().len();
        format!("“{begins}{}”", if is_all { "" } else { "…" }).into()
    }

    /// As it is now, which can be other than when it was picked. One that is gone fails later.
    fn outgoing(&self) -> Outgoing {
        if let What::Text(text) = &self.what {
            return Outgoing::text(text.to_string());
        }
        let about = self.path().and_then(|path| path.metadata().ok());
        Outgoing {
            name: self.name.clone(),
            size: about.as_ref().map_or(0, |about| about.len()),
            modified: about.and_then(|about| about.modified().ok()),
            text: None,
        }
    }

    /// What is in it. Nobody asks for that of a text.
    fn open(&self) -> io::Result<File> {
        let path = self.path().ok_or(io::ErrorKind::Unsupported)?;
        File::open(path)
    }
}

/// Where a file that came is now.
#[derive(Clone, Debug, PartialEq)]
pub struct Saved {
    pub path: PathBuf,
    /// Where the library shows it, if it does
    pub section: Option<Section>,
}

/// By the transfers they came with, and their places in these.
type AllSaved = Arc<Mutex<HashMap<(u64, usize), Saved>>>;

/// What a transfer sends.
#[derive(Clone)]
struct Sent {
    files: Arc<Vec<Picked>>,
    sending: Arc<Sending>,
}

#[derive(Default)]
pub struct Transfers {
    pub state: State,
    /// What the others see this computer as
    pub name: SharedString,
    /// How new the state is
    seen: u64,
    /// What is to be sent
    pub files: Arc<Vec<Picked>>,
    /// The device that was pressed without any files, while some are picked for it
    pub waiting: Option<Device>,
    /// Whether files are being offered right now
    beginning: bool,
    /// By the transfers
    sent: HashMap<u64, Sent>,
    /// Whether this computer couldn't be put on the network
    pub failed: bool,
    /// What was offered last, if that was taken back before the user answered
    pub taken_back: Option<Arc<Offer>>,
    /// How much room there is for what is offered, in bytes
    pub room: Option<u64>,
    saved: AllSaved,
    /// Whether somebody looks at the devices
    looking: bool,
    /// Tells what changes, once this computer was on the network
    watching: Option<Task<()>>,
    picking: Option<Task<()>>,
}

impl Transfers {
    pub fn transfer(&self, id: u64) -> Option<&Transfer> {
        self.state.transfers.iter().find(|it| it.id == id)
    }

    /// What goes on with the device `id`.
    pub fn with(&self, id: &str) -> Option<&Transfer> {
        self.running().find(|transfer| transfer.device.id == id)
    }

    fn running(&self) -> impl Iterator<Item = &Transfer> {
        let transfers = self.state.transfers.iter();
        transfers.filter(|transfer| !transfer.has_ended())
    }

    /// The devices that can be sent to, and those that are gone but whose transfer still goes on.
    pub fn devices(&self) -> Vec<Device> {
        let mut devices = self.state.devices.clone();
        for transfer in self.running() {
            if !devices.iter().any(|device| device.id == transfer.device.id) {
                devices.push(transfer.device.clone());
            }
        }
        devices
    }

    /// What was picked as the file at `index` of the transfer `id`, if it was sent from here.
    pub fn sent(&self, id: u64, index: usize) -> Option<&Picked> {
        self.sent.get(&id)?.files.get(index)
    }

    /// How large the picked files are together.
    pub fn size(&self) -> u64 {
        self.files.iter().map(|file| file.size).sum()
    }

    /// Where the file at `index` of the transfer `id` is, if it came.
    pub fn saved(&self, id: u64, index: usize) -> Option<Saved> {
        lock(&self.saved).get(&(id, index)).cloned()
    }

    #[cfg(feature = "capture")]
    pub fn save(&mut self, id: u64, index: usize, saved: Saved) {
        lock(&self.saved).insert((id, index), saved);
    }
}

fn lock(saved: &AllSaved) -> MutexGuard<'_, HashMap<(u64, usize), Saved>> {
    saved.lock().unwrap_or_else(PoisonError::into_inner)
}

/// How `transfer` goes or went, and whether that isn't as it should be.
pub fn status(transfer: &Transfer) -> (String, bool) {
    let (arrived, files) = (transfer.arrived() as u64, transfer.count() as u64);
    let end = match transfer.stage {
        Stage::Asking => return (texts::transfer_waiting().into(), false),
        Stage::Moving => {
            let mut said = Vec::new();
            if files > 1 {
                said.push(texts::transfer_progress(arrived, files));
            }
            said.push(format!(
                "{} / {}",
                words::size(transfer.moved()),
                words::size(transfer.size())
            ));
            let left = transfer.seconds_left().map(words::length);
            said.extend(left.map(texts::transfer_left));
            return (said.join(" · "), false);
        }
        Stage::Ended(end) => end,
    };
    let said = match end {
        End::Done if transfer.failed() > 0 && transfer.sending => {
            return (texts::transfer_partly_sent(arrived, files), true);
        }
        End::Done if transfer.failed() > 0 => {
            return (texts::transfer_partly_received(arrived, files), true);
        }
        End::Done if transfer.sending => return (texts::transfer_sent(arrived), false),
        End::Done => return (texts::transfer_received(arrived), false),
        End::StoppedHere => return (texts::transfer_stopped().into(), false),
        End::Refused => texts::transfer_declined(),
        End::Busy => texts::transfer_busy(),
        End::Locked => texts::transfer_locked(),
        End::Unreachable => texts::transfer_unreachable(),
        End::Lost => texts::transfer_lost(),
        End::StoppedThere => texts::transfer_stopped_there(),
        End::Full => texts::storage_full(),
    };
    (said.into(), true)
}

/// The files at `paths`, and all that are in the folders there.
fn look_at(paths: &[PathBuf]) -> Vec<Picked> {
    let mut found = Vec::new();
    for path in paths {
        if let Some(name) = path.file_name() {
            look_into(path, name.to_string_lossy().into(), &mut found);
        }
    }
    found
}

/// Puts the file at `path`, whose name is `name`, or those in the folder there into `found`.
fn look_into(path: &Path, name: String, found: &mut Vec<Picked>) {
    let Ok(about) = path.metadata() else {
        return;
    };
    if !about.is_dir() {
        return found.push(Picked {
            name,
            size: about.len(),
            what: What::File(path.to_owned()),
        });
    }
    let Ok(inside) = path.read_dir() else {
        return;
    };
    // A link could lead back to where it is.
    let is_link = |entry: &DirEntry| entry.file_type().is_ok_and(|it| it.is_symlink());
    let mut inside: Vec<_> = inside.flatten().filter(|entry| !is_link(entry)).collect();
    inside.sort_by_key(DirEntry::file_name);
    for entry in inside {
        let name = format!("{name}/{}", entry.file_name().to_string_lossy());
        look_into(&entry.path(), name, found);
    }
}

impl Sent {
    /// Waits for the other side to say what it wants, and sends that.
    fn send(&self) {
        for index in self.sending.answer() {
            if !self.sending.send(index, self.files[index].open()) {
                break;
            }
        }
    }
}

/// What there is to send of what was `copied`.
fn look_through(copied: Vec<ClipboardEntry>) -> Vec<Picked> {
    let (mut paths, mut picture, mut text) = (Vec::new(), None, None);
    for entry in copied {
        match entry {
            ClipboardEntry::ExternalPaths(files) => paths.extend_from_slice(files.paths()),
            ClipboardEntry::Image(image) => picture = Some(image),
            ClipboardEntry::String(string) => text = Some(string.into_text()),
        }
    }
    if !paths.is_empty() {
        return look_at(&paths);
    }
    // A picture often comes with a text that only says where it is from.
    let picture = picture.and_then(|picture| {
        let picked = Picked::copied(&picture);
        picked
            .inspect_err(|error| log::warn!("couldn't keep a copied picture: {error}"))
            .ok()
    });
    let text = text.filter(|text| !text.trim().is_empty());
    picture
        .or_else(|| text.map(Picked::text))
        .into_iter()
        .collect()
}

/// Where a file with this `name` goes, and where the library shows it then.
fn destination(name: &str) -> (Option<PathBuf>, Option<Section>) {
    let form = form(Path::new(name)).filter(|_| !name.contains('/'));
    match form {
        Some(Form::Song) => (shell::save_folder(Saving::Sound), Some(Section::Music)),
        Some(Form::Video) => (shell::save_folder(Saving::Video), Some(Section::Video)),
        _ => (dirs::download_dir(), None),
    }
}

/// The folders that came with one transfer, by what they are called there. Each is put in a new one,
/// so that nothing gets mixed up with what is in a folder of that name already.
#[derive(Default)]
struct Folders(Mutex<HashMap<String, PathBuf>>);

impl Folders {
    /// Where the folder `name` is, which is made in `within` when its first file comes.
    fn of(&self, name: &str, within: &Path) -> io::Result<PathBuf> {
        let mut made = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(folder) = made.get(name) {
            return Ok(folder.clone());
        }
        std::fs::create_dir_all(within)?;
        let mut number = 1;
        let folder = loop {
            let folder = within.join(match number {
                1 => name.to_owned(),
                _ => format!("{name} ({number})"),
            });
            match std::fs::create_dir(&folder) {
                Ok(()) => break folder,
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => number += 1,
                Err(error) => return Err(error),
            }
        };
        made.insert(name.to_owned(), folder.clone());
        Ok(folder)
    }

    /// Puts the file `part` where one goes that came as `name`: a folder stays together among the
    /// downloads, whatever is in it.
    fn place(&self, part: &Path, name: &str) -> io::Result<Saved> {
        let nowhere = || io::Error::other("there is no folder for it");
        let Some((folder, within)) = name.split_once('/') else {
            let (folder, section) = destination(name);
            let path = place_file(part, &folder.ok_or_else(nowhere)?, name)?;
            return Ok(Saved { path, section });
        };
        let folder = self.of(folder, &dirs::download_dir().ok_or_else(nowhere)?)?;
        let (folder, name) = match within.rsplit_once('/') {
            Some((inner, name)) => (folder.join(inner), name),
            None => (folder, within),
        };
        Ok(Saved {
            path: place_file(part, &folder, name)?,
            section: None,
        })
    }
}

/// Saves what comes with `receiving` until it has ended, and gives `saved` each file that is there with
/// its place among them.
fn receive(receiving: &Receiving, saved: impl Fn(usize, Saved) + Sync) {
    let folders = Folders::default();
    thread::scope(|scope| {
        while let Some(arriving) = receiving.next() {
            let (saved, folders) = (&saved, &folders);
            scope.spawn(move || {
                let result = save(&arriving, folders);
                arriving.end(result.map(|file| saved(arriving.index(), file)));
            });
        }
    });
}

fn save(arriving: &Arriving, folders: &Folders) -> io::Result<Saved> {
    // It isn't seen where it goes before all of it is there.
    let part = PartFile::new()?;
    arriving.write(File::create(part.path())?)?;
    folders.place(part.path(), arriving.name())
}

/// The least room there is on the way of files with these `names`.
fn room_for(names: &[String]) -> Option<u64> {
    let mut folders: Vec<_> = names
        .iter()
        .filter_map(|name| destination(name).0)
        .collect();
    folders.push(folder_of_parts());
    folders.sort();
    folders.dedup();
    let room = folders
        .iter()
        .filter_map(|folder| system::free_space(folder));
    room.min()
}

impl SomeApp {
    /// Puts this computer on the network if it was there before. The first time waits until the
    /// user opens the tool: the firewall asks about it then, and not everybody wants to be seen.
    pub fn rejoin_nearby(&mut self, cx: &mut Context<Self>) {
        if let Some(nearby) = &self.services.nearby
            && nearby.was_shown()
        {
            self.join_nearby(cx);
        }
    }

    /// Puts this computer on the network, where it stays as long as the app is open.
    pub fn join_nearby(&mut self, cx: &mut Context<Self>) {
        let Some(nearby) = self.services.nearby.clone() else {
            return;
        };
        self.transfers.name = nearby.name().to_owned().into();
        self.watch_nearby(cx);
        self.transfers.failed = false;
        if self.transfers.state.visible {
            return;
        }
        cx.spawn(async move |app, cx| {
            let shown = away(cx, move || nearby.show()).await;
            let _ = app.update(cx, |app, cx| {
                if let Err(error) = shown {
                    log::error!("others can't see this computer: {error}");
                    app.transfers.failed = true;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Follows what goes on nearby, from now on.
    fn watch_nearby(&mut self, cx: &mut Context<Self>) {
        let Some(nearby) = self.services.nearby.clone() else {
            return;
        };
        if self.transfers.watching.is_some() {
            return;
        }
        self.transfers.watching = Some(cx.spawn(async move |app, cx| {
            let mut now = nearby.state();
            loop {
                let seen = now.0;
                let updated = app.update(cx, |app, cx| app.catch_up(now, cx));
                if updated.is_err() {
                    return;
                }
                let nearby = nearby.clone();
                let Some(next) = away(cx, move || nearby.state_after(seen)).await else {
                    return;
                };
                now = next;
            }
        }));
    }

    /// Shows the `state` there was at `seen`, unless a newer one is known.
    fn catch_up(&mut self, (seen, state): (u64, State), cx: &mut Context<Self>) {
        if seen >= self.transfers.seen {
            self.transfers.seen = seen;
            self.nearby_is(state, cx);
        }
    }

    /// Whether the devices are on screen.
    fn shows_devices(&self) -> bool {
        !self.player_open && self.pages.last() == Some(&Page::Transfer)
    }

    /// Whether the transfer `id` is on screen.
    fn shows(&self, id: u64) -> bool {
        !self.player_open && self.pages.last() == Some(&Page::Moving(id))
    }

    /// Has the devices looked for only while they are on screen, and leaves out what ended once there
    /// is no way to it any more. Called once in every frame.
    pub fn look_nearby(&mut self) {
        let looking = self.shows_devices();
        if mem::replace(&mut self.transfers.looking, looking) != looking
            && let Some(nearby) = &self.services.nearby
        {
            nearby.look(looking);
        }
        let ended = self.transfers.state.transfers.iter();
        let ended = ended.filter(|transfer| transfer.has_ended());
        let left: Vec<u64> = ended
            .map(|transfer| transfer.id)
            .filter(|id| !self.has_page(&Page::Moving(*id)) && !self.message_leads_to(*id))
            .collect();
        for id in left {
            self.forget_transfer(id);
        }
    }

    /// Whether the devices are on screen and can be looked for anew.
    pub fn can_refresh_devices(&self) -> bool {
        let state = &self.transfers.state;
        self.shows_devices() && state.visible && !state.refreshing
    }

    /// Looks for devices at every address, also if some are there already.
    pub fn refresh_devices(&self, cx: &mut Context<Self>) {
        if let Some(nearby) = self.services.nearby.clone() {
            cx.spawn(async move |_, cx| away(cx, move || nearby.refresh()).await)
                .detach();
        }
    }

    /// Shows what goes on nearby, and says what the user would otherwise miss.
    pub fn nearby_is(&mut self, state: State, cx: &mut Context<Self>) {
        let before = mem::replace(&mut self.transfers.state, state);
        let state = &self.transfers.state;
        let ended_now = |transfer: &&Transfer| {
            let mut before = before.transfers.iter();
            let was = before.find(|before| before.id == transfer.id);
            transfer.has_ended() && !was.is_some_and(Transfer::has_ended)
        };
        let ended: Vec<Transfer> = state.transfers.iter().filter(ended_now).cloned().collect();
        let is_new = |id: &str| before.offer.as_ref().is_none_or(|offer| offer.id != id);
        let offer = state.offer.clone().filter(|offer| is_new(&offer.id));
        if state.offer.is_some() {
            self.transfers.taken_back = None;
        } else if before.offer.is_some() {
            // An answer of the user's takes it away at once.
            self.transfers.taken_back = before.offer.clone();
        }
        if offer.is_some() || state.texts.len() > before.texts.len() {
            let window = self.window;
            cx.defer(move |cx| {
                let _ = window.update(cx, |_, window, _| {
                    if !window.is_window_active() {
                        system::call_attention(window);
                    }
                });
            });
        }

        for transfer in ended {
            let id = transfer.id;
            let in_library = |index| {
                let saved = self.transfers.saved(id, index);
                saved.is_some_and(|saved| saved.section.is_some())
            };
            if self.device.is_known() && (0..transfer.count()).any(in_library) {
                self.look_through_device(cx);
            }
            if !self.shows(id) && transfer.stage != Stage::Ended(End::StoppedHere) {
                let (said, _) = status(&transfer);
                let message = format!("{}: {said}", transfer.device.name);
                self.say_of_transfer(message, id, cx);
            }
        }
        // What was asked about is over.
        if let Some(Dialog::StopTransfer(id)) = self.dialog
            && self.transfers.transfer(id).is_none_or(Transfer::has_ended)
        {
            self.dialog = None;
        }
        if let Some(offer) = offer {
            self.transfers.room = None;
            let names: Vec<String> = offer.files.iter().map(|file| file.name.clone()).collect();
            cx.spawn(async move |app, cx| {
                let room = away(cx, move || room_for(&names)).await;
                let _ = app.update(cx, |app, cx| {
                    app.transfers.room = room;
                    cx.notify();
                });
            })
            .detach();
        }
        cx.notify();
    }

    /// Opens the page that files are sent from, over its tab.
    pub fn open_transfers(&mut self, cx: &mut Context<Self>) {
        self.go_to_root(Tab::Tools);
        self.open(Page::Transfer);
        self.join_nearby(cx);
    }

    /// Opens the transfer `id` over that page.
    pub fn open_transfer(&mut self, id: u64, cx: &mut Context<Self>) {
        self.open_transfers(cx);
        if self.transfers.transfer(id).is_some() {
            self.open(Page::Moving(id));
        }
    }

    /// Whether what is on screen takes files to send.
    pub fn picks_files(&self) -> bool {
        let page = self.pages.last();
        !self.player_open && matches!(page, Some(Page::Transfer | Page::PickedFiles))
    }

    /// Lets the user pick files to send, or `folders` with all that is in them.
    pub fn pick_files(&mut self, folders: bool, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: !folders,
            directories: folders,
            multiple: true,
            prompt: Some(texts::transfer_choose().into()),
        });
        self.add_found(cx, texts::transfer_no_files(), async move |cx| {
            let Ok(Ok(Some(paths))) = paths.await else {
                return None;
            };
            Some(away(cx, move || look_at(&paths)).await)
        });
    }

    /// Picks what was copied last: files, a picture, or a text.
    pub fn paste(&mut self, cx: &mut Context<Self>) {
        let copied = cx.read_from_clipboard();
        let copied = copied.into_iter().flat_map(ClipboardItem::into_entries);
        let copied: Vec<_> = copied.collect();
        self.add_found(cx, texts::transfer_nothing_copied(), async move |cx| {
            Some(away(cx, move || look_through(copied)).await)
        });
    }

    /// Adds what `find` gives to what is to be sent, or says that there was `nothing`. If a device waits
    /// for it, it is sent there right away.
    fn add_found(
        &mut self,
        cx: &mut Context<Self>,
        nothing: &'static str,
        find: impl AsyncFnOnce(&AsyncApp) -> Option<Vec<Picked>> + 'static,
    ) {
        let device = self.transfers.waiting.take();
        if self.dialog == Some(Dialog::AddFiles) {
            self.dialog = None;
        }
        self.transfers.picking = Some(cx.spawn(async move |app, cx| {
            let Some(files) = find(cx).await else {
                return;
            };
            let _ = app.update(cx, |app, cx| {
                match (files.is_empty(), device) {
                    (true, _) => app.say(nothing, cx),
                    (false, None) => app.add_files(files),
                    (false, Some(device)) => {
                        app.add_files(files);
                        app.send_picked(&device, cx);
                    }
                }
                cx.notify();
            });
        }));
    }

    /// Adds the files that were dropped on the page to what is to be sent.
    pub fn drop_files(&mut self, paths: &ExternalPaths, cx: &mut Context<Self>) {
        let paths = paths.paths().to_vec();
        self.add_found(cx, texts::transfer_no_files(), async move |cx| {
            Some(away(cx, move || look_at(&paths)).await)
        });
    }

    /// Sends the files that were dropped on `device` there, and leaves the picked ones as they are.
    pub fn drop_on(&mut self, device: &Device, paths: &ExternalPaths, cx: &mut Context<Self>) {
        let (paths, device) = (paths.paths().to_vec(), device.clone());
        cx.spawn(async move |app, cx| {
            let files = away(cx, move || look_at(&paths)).await;
            let _ = app.update(cx, |app, cx| match files.is_empty() {
                true => app.say(texts::transfer_no_files(), cx),
                false => app.send_files(&device, files.into(), cx),
            });
        })
        .detach();
    }

    /// Adds `files` to what is to be sent, each once.
    pub fn add_files(&mut self, files: Vec<Picked>) {
        let picked = Arc::make_mut(&mut self.transfers.files);
        let mut known: HashSet<PathBuf> = picked
            .iter()
            .filter_map(|file| file.path().map(Path::to_owned))
            .collect();
        let is_new = |file: &Picked| file.path().is_none_or(|it| known.insert(it.to_owned()));
        picked.extend(files.into_iter().filter(is_new));
    }

    /// Leaves what is at `index` out, or all of it. Without anything there is nothing to look
    /// through either.
    pub fn remove_file(&mut self, index: Option<usize>) {
        let picked = Arc::make_mut(&mut self.transfers.files);
        match index {
            Some(index) if index < picked.len() => _ = picked.remove(index),
            Some(_) => {}
            None => picked.clear(),
        }
        if picked.is_empty() && self.pages.last() == Some(&Page::PickedFiles) {
            self.back();
        }
    }

    /// Lets a text be written that is to be sent, or the one at `index` be changed.
    pub fn write_text(
        &mut self,
        index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let written = index.and_then(|index| self.transfers.files.get(index));
        let written = written.and_then(|file| match &file.what {
            What::Text(text) => Some(text.clone()),
            _ => None,
        });
        self.text_input.update(cx, |input, cx| {
            input.set_value(written.unwrap_or_default(), window, cx)
        });
        self.ask(Dialog::WriteText(index));
        self.type_in(self.text_input.focus_handle(cx));
    }

    /// Picks the text that is written, or puts it in place of the one it was. If a device waits for it,
    /// it is sent there right away.
    pub fn finish_text(&mut self, cx: &mut Context<Self>) {
        let text = self.text_input.read(cx).value();
        let Some(Dialog::WriteText(index)) = self.dialog.filter(|_| !text.trim().is_empty()) else {
            return;
        };
        self.dialog = None;
        let written = Picked::text(text);
        let picked = Arc::make_mut(&mut self.transfers.files);
        match index.and_then(|index| picked.get_mut(index)) {
            Some(file) => *file = written,
            None => picked.push(written),
        }
        if let Some(device) = self.transfers.waiting.take() {
            self.send_picked(&device, cx);
        }
    }

    /// Offers what is picked to `device`, or asks for something first. It stays, for another device to
    /// get it too.
    pub fn send_picked(&mut self, device: &Device, cx: &mut Context<Self>) {
        if self.transfers.files.is_empty() {
            self.transfers.waiting = Some(device.clone());
            return self.ask(Dialog::AddFiles);
        }
        self.send_files(device, self.transfers.files.clone(), cx);
    }

    /// Offers `files` to `device`, and shows how that goes.
    fn send_files(&mut self, device: &Device, files: Arc<Vec<Picked>>, cx: &mut Context<Self>) {
        let Some(nearby) = self.services.nearby.clone() else {
            return;
        };
        if mem::replace(&mut self.transfers.beginning, true) {
            return;
        }
        let (id, name, offered) = (device.id.clone(), device.name.clone(), files.clone());
        cx.spawn(async move |app, cx| {
            let begun = away(cx, move || {
                let outgoing = offered.iter().map(Picked::outgoing);
                let sending = nearby.send(&id, outgoing.collect())?;
                Some((Arc::new(sending), nearby.state()))
            });
            let begun = begun.await;
            let _ = app.update(cx, |app, cx| {
                app.transfers.beginning = false;
                let Some((sending, now)) = begun else {
                    app.say(format!("{name}: {}", texts::transfer_unreachable()), cx);
                    return cx.notify();
                };
                let id = sending.id();
                app.catch_up(now, cx);
                app.go_on(Sent { files, sending });
                if app.picks_files() {
                    app.open(Page::Moving(id));
                }
            });
        })
        .detach();
    }

    fn go_on(&mut self, sent: Sent) {
        self.transfers.sent.insert(sent.sending.id(), sent.clone());
        blocking::unblock(move || sent.send()).detach();
    }

    /// Offers the file at `index` of the transfer `id` once more, which didn't arrive.
    pub fn send_again(&mut self, id: u64, index: usize, cx: &mut Context<Self>) {
        let Some(Sent { files, sending }) = self.transfers.sent.get(&id).cloned() else {
            return;
        };
        cx.spawn(async move |app, cx| {
            let Some(sending) = away(cx, move || sending.again(index)).await else {
                return;
            };
            let sending = Arc::new(sending);
            let _ = app.update(cx, |app, _| {
                // It can have been left meanwhile.
                if app.transfers.sent.contains_key(&id) {
                    app.go_on(Sent { files, sending });
                }
            });
        })
        .detach();
    }

    /// Takes the files that are offered, if they still are.
    pub fn accept_offer(&mut self, cx: &mut Context<Self>) {
        let Some(offer) = self.transfers.state.offer.take() else {
            return;
        };
        let Some(nearby) = self.services.nearby.clone() else {
            return;
        };
        let receiving = nearby.accept(&offer.id);
        self.catch_up(nearby.state(), cx);
        let Some(receiving) = receiving else {
            return;
        };
        let (id, saved) = (receiving.id(), self.transfers.saved.clone());
        let receiving = blocking::unblock(move || {
            receive(&receiving, |index, file| {
                lock(&saved).insert((id, index), file);
            });
        });
        receiving.detach();
        let page = self.pages.last().filter(|_| !self.player_open);
        if let Some(Page::Transfer | Page::PickedFiles | Page::Moving(_)) = page {
            self.open(Page::Moving(id));
        } else {
            self.say_of_transfer(texts::transfer_receiving(&offer.from.name), id, cx);
        }
    }

    pub fn refuse_offer(&mut self) {
        let offer = self.transfers.state.offer.take();
        if let (Some(offer), Some(nearby)) = (offer, &self.services.nearby) {
            nearby.refuse(&offer.id);
            self.transfers.seen = nearby.state().0;
        }
    }

    /// Whether somebody else has asked or told something that lies over the page.
    pub fn is_addressed(&self) -> bool {
        let Transfers {
            state, taken_back, ..
        } = &self.transfers;
        state.offer.is_some() || taken_back.is_some() || !state.texts.is_empty()
    }

    /// Closes the text that shows, which came from another device. The next one shows then.
    pub fn close_text(&mut self) {
        let texts = &mut self.transfers.state.texts;
        if texts.is_empty() {
            return;
        }
        let text = texts.remove(0);
        if let Some(nearby) = &self.services.nearby {
            nearby.close_text(&text.id);
            self.transfers.seen = nearby.state().0;
        }
    }

    /// Leaves the page of a transfer, if one is on top. One that still goes on is only left once the user
    /// is sure. Says whether there was one.
    pub fn leave_transfer(&mut self) -> bool {
        let Some(Page::Moving(id)) = self.pages.last().cloned() else {
            return false;
        };
        let transfer = self.transfers.transfer(id);
        if transfer.is_some_and(|transfer| transfer.stage == Stage::Moving) {
            self.ask(Dialog::StopTransfer(id));
        } else {
            self.finish_transfer(id);
        }
        true
    }

    /// Closes the transfer `id`, and stops it if it goes on. What was sent whole isn't picked any more.
    pub fn finish_transfer(&mut self, id: u64) {
        let transfer = self.transfers.transfer(id);
        let is_done = |transfer: &Transfer| {
            transfer.stage == Stage::Ended(End::Done) && transfer.failed() == 0
        };
        let sent = self.transfers.sent.get(&id);
        if transfer.is_some_and(is_done)
            && let Some(sent) = sent
        {
            let sent: HashSet<&Picked> = sent.files.iter().collect();
            let picked = Arc::make_mut(&mut self.transfers.files);
            picked.retain(|file| !sent.contains(file));
        }
        if let Some(nearby) = &self.services.nearby {
            nearby.stop(id);
        }
        self.forget_transfer(id);
        self.retain_pages(|_, page| *page != Page::Moving(id));
    }

    fn forget_transfer(&mut self, id: u64) {
        self.transfers.state.transfers.retain(|it| it.id != id);
        self.transfers.sent.remove(&id);
        lock(&self.transfers.saved).retain(|(transfer, _), _| *transfer != id);
        if let Some(nearby) = &self.services.nearby {
            nearby.forget(id);
            self.transfers.seen = nearby.state().0;
        }
    }

    /// Opens the file at `index` that came with the transfer `id`: a song or a video here, and any other
    /// as Windows does.
    pub fn open_received(&mut self, id: u64, index: usize, cx: &mut Context<Self>) {
        let Some(Saved { path, .. }) = self.transfers.saved(id, index) else {
            return;
        };
        cx.spawn(async move |app, cx| {
            let file = path.clone();
            let found = away(cx, move || local::read_one(&file)).await;
            let _ = app.update(cx, |app, cx| match found {
                Some(Media::Song(song)) => app.play_song(song, cx),
                Some(Media::Video(video)) => app.play_video(video, cx),
                _ => cx.open_with_system(&path),
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use some_core::nearby::{Failure, Fate};

    use super::*;
    use crate::{sample, theme};
    use core::prelude::v1::test;

    fn open(cx: &mut TestAppContext) -> (Entity<SomeApp>, &mut VisualTestContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit_material::init(cx);
            theme::init(theme::Mode::Dark, cx);
            cx.set_reduce_motion(true);
        });
        let (app, cx) =
            cx.add_window_view(|window, cx| SomeApp::new(sample::services(), window, cx));
        cx.simulate_resize(size(px(1280.), px(840.)));
        cx.run_until_parked();
        (app, cx)
    }

    /// A folder with a file and another folder in it, which is gone with it.
    struct Folder(PathBuf);

    impl Folder {
        fn new() -> Self {
            static NUMBER: AtomicU32 = AtomicU32::new(0);
            let number = NUMBER.fetch_add(1, Ordering::Relaxed);
            let folder = format!("some-drop-{}-{number}", std::process::id());
            let folder = std::env::temp_dir().join(folder);
            std::fs::create_dir_all(folder.join("inner")).unwrap();
            std::fs::write(folder.join("Example.txt"), "example").unwrap();
            Self(folder)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn files_go_where_they_are_looked_for() {
        assert_eq!(destination("Example.MP3").1, Some(Section::Music));
        assert_eq!(destination("Example.mkv").1, Some(Section::Video));
        for name in ["Example.jpg", "Example", ".mp3", "Folder/Example.mp3"] {
            assert_eq!(destination(name), (dirs::download_dir(), None), "{name}");
        }
    }

    #[test]
    fn a_folder_that_came_is_a_new_one() {
        let within = Folder::new();
        std::fs::create_dir_all(within.0.join("Example (2)")).unwrap();
        let named = |folders: &Folders, name| {
            let folder = folders.of(name, &within.0).unwrap();
            folder.file_name().unwrap().to_owned()
        };
        let folders = Folders::default();
        assert_eq!(named(&folders, "Example"), "Example");
        assert_eq!(named(&folders, "Example"), "Example");
        assert_eq!(named(&folders, "Other"), "Other");
        assert_eq!(named(&Folders::default(), "Example"), "Example (3)");
    }

    #[test]
    fn a_transfer_says_how_it_goes() {
        let said = |stage| status(&sample::a_transfer(0, true, stage));
        assert_eq!(said(Stage::Asking).0, "Waiting for an answer…");
        let moving = "3 of 12 files · 12 MB / 133 MB · 1:41 left";
        assert_eq!(said(Stage::Moving), (moving.into(), false));
        let (sent, failed) = said(Stage::Ended(End::Done));
        assert_eq!((sent.as_str(), failed), ("Sent 12 files", false));
        assert!(said(Stage::Ended(End::Refused)).1);
        let mut one = sample::a_transfer(0, true, Stage::Moving);
        one.files.truncate(1);
        one.speed = 0;
        assert_eq!(status(&one).0, "2 MB / 2 MB");
        let mut some = sample::a_transfer(0, false, Stage::Ended(End::Done));
        for file in &mut some.files[..2] {
            file.fate = Fate::Failed(Failure::Damaged);
        }
        assert_eq!(status(&some), ("Received 10 of 12 files".into(), true));
    }

    #[gpui_kit::test]
    fn dropped_files_and_folders_are_picked_once(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        let folder = Folder::new();
        std::fs::write(folder.0.join("inner").join("Other.txt"), "other").unwrap();
        app.update(cx, |app, cx| {
            app.open_transfers(cx);
            assert!(app.shows_devices());
            cx.notify();
        });
        cx.run_until_parked();
        let paths = ["Example.txt", "inner", "gone"].map(|name| folder.0.join(name));
        for _ in 0..2 {
            let position = point(px(700.), px(300.));
            let paths = ExternalPaths(paths.to_vec().into());
            cx.simulate_event(FileDropEvent::Entered { position, paths });
            cx.simulate_event(FileDropEvent::Submit { position });
            cx.run_until_parked();
        }
        app.update(cx, |app, _| {
            let file = |name: &str, size| Picked {
                name: name.into(),
                size,
                what: What::File(folder.0.join(name)),
            };
            let files = [file("Example.txt", 7), file("inner/Other.txt", 5)];
            assert_eq!(*app.transfers.files, files);
            assert_eq!(files[1].title(), "Other.txt");
            assert!(app.message.is_none());

            app.open(Page::PickedFiles);
            app.remove_file(Some(0));
            assert_eq!(app.pages.last(), Some(&Page::PickedFiles));
            app.remove_file(Some(0));
            assert!(app.transfers.files.is_empty());
            assert_eq!(
                app.pages,
                [Page::Transfer],
                "nothing is left to look through"
            );
        });
    }

    #[gpui_kit::test]
    fn an_empty_folder_says_so(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        let folder = Folder::new();
        app.update(cx, |app, cx| {
            let paths = ExternalPaths(vec![folder.0.join("inner")].into());
            app.drop_files(&paths, cx);
        });
        cx.run_until_parked();
        app.update(cx, |app, _| {
            assert!(app.transfers.files.is_empty());
            assert_eq!(app.message.as_deref(), Some("There are no files in it"));
        });
    }

    #[gpui_kit::test]
    fn what_was_copied_is_picked(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        let folder = Folder::new();
        let mut paste = |entries| {
            cx.write_to_clipboard(ClipboardItem { entries });
            app.update(cx, |app, cx| {
                app.open_transfers(cx);
                app.remove_file(None);
                cx.notify();
            });
            cx.run_until_parked();
            cx.simulate_keystrokes("secondary-v");
            cx.run_until_parked();
            app.read_with(cx, |app, _| app.transfers.files.clone())
        };
        let string = |text: &str| ClipboardItem::new_string(text.into()).into_entries();
        let text = || string("https://example.com").next().unwrap();
        let file = ExternalPaths(vec![folder.0.join("Example.txt")].into());

        assert_eq!(*paste(vec![text()]), [Picked::text("https://example.com")]);
        let pasted = paste(vec![text(), ClipboardEntry::ExternalPaths(file)]);
        assert_eq!(pasted[0].name, "Example.txt");
        assert_eq!(pasted.len(), 1);

        let image = Image::from_bytes(ImageFormat::Png, b"picture".to_vec());
        let pasted = paste(vec![ClipboardEntry::Image(image), text()]);
        assert_eq!(pasted[0].name, "Pasted image.png");
        let path = pasted[0].path().unwrap().to_owned();
        assert_eq!(std::fs::read(&path).unwrap(), b"picture");
        drop(pasted);

        assert!(paste(string("  ").collect()).is_empty());
        assert!(!path.exists(), "nobody needs it any more");
    }

    #[gpui_kit::test]
    fn a_text_is_written_and_changed(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        app.update(cx, |app, cx| {
            app.open_transfers(cx);
            cx.notify();
        });
        cx.run_until_parked();
        let mut write = |index, text: &str| {
            app.update_in(cx, |app, window, cx| {
                app.write_text(index, window, cx);
                cx.notify();
            });
            cx.run_until_parked();
            cx.simulate_input(text);
            cx.run_until_parked();
            app.update(cx, |app, cx| {
                app.finish_text(cx);
                (app.dialog, app.transfers.files.clone())
            })
        };
        let (dialog, files) = write(None, " ");
        assert_eq!(dialog, Some(Dialog::WriteText(None)), "there is no text");
        assert!(files.is_empty());
        let (dialog, files) = write(None, "Example");
        assert_eq!(dialog, None);
        assert_eq!(*files, [Picked::text("Example")]);
        let (_, files) = write(Some(0), "s and more");
        assert_eq!(files.len(), 1, "it is the same one");
        assert_ne!(*files, [Picked::text("Example")]);
    }

    #[test]
    fn a_text_is_called_by_how_it_begins() {
        let title = |text: &'static str| Picked::text(text).title();
        assert_eq!(title(" Example "), "“Example”");
        assert_eq!(title("Example\nand more"), "“Example…”");
        let long = "one two three four five six seven eight nine";
        assert_eq!(title(long), format!("“{}…”", &long[..40]));
    }

    #[gpui_kit::test]
    fn a_device_waits_while_something_is_picked_for_it(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        let device = sample::devices(1).remove(0);
        app.update(cx, |app, cx| {
            app.open_transfers(cx);
            app.send_picked(&device, cx);
            assert_eq!(app.dialog, Some(Dialog::AddFiles));
            assert_eq!(app.transfers.waiting.as_ref(), Some(&device));
            cx.notify();
        });
        cx.run_until_parked();
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        app.update(cx, |app, _| {
            assert_eq!(app.dialog, None);
            assert!(app.transfers.waiting.is_none(), "nothing was picked");
        });
    }

    #[gpui_kit::test]
    fn the_devices_can_be_refreshed_where_they_are(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        app.update(cx, |app, cx| {
            app.open_transfers(cx);
            cx.notify();
        });
        // What was drawn last is what is refreshed.
        cx.run_until_parked();
        app.update(cx, |app, _| {
            assert!(!app.can_refresh(), "it isn't on the network yet");
            app.transfers.state.visible = true;
            assert!(app.can_refresh());
            app.transfers.state.refreshing = true;
            assert!(!app.can_refresh());
            app.transfers.state.refreshing = false;
            app.open(Page::PickedFiles);
            assert!(!app.can_refresh(), "they aren't on screen");
        });
    }

    #[gpui_kit::test]
    fn a_popup_tells_about_this_computer(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        app.update(cx, |app, cx| {
            app.open_transfers(cx);
            cx.notify();
        });
        cx.run_until_parked();
        let button = cx.debug_bounds("about-here").expect("the button").center();
        let mut press = |at| {
            cx.simulate_click(at, Modifiers::none());
            cx.run_until_parked();
            app.read_with(cx, |app, _| app.open_menu)
        };
        assert_eq!(press(button), Some("about-here"));
        assert_eq!(press(button), None);
        assert_eq!(press(button), Some("about-here"));
        assert_eq!(press(point(px(700.), px(700.))), None);
    }

    #[gpui_kit::test]
    fn an_offer_waits_for_its_answer(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        let offered = State {
            visible: true,
            offer: Some(sample::an_offer(3)),
            ..State::default()
        };
        app.update(cx, |app, cx| {
            app.open(Page::Saved);
            app.nearby_is(offered.clone(), cx);
            cx.notify();
        });
        cx.run_until_parked();
        // Beside the dialog.
        cx.simulate_click(point(px(20.), px(800.)), Modifiers::none());
        cx.run_until_parked();
        app.update(cx, |app, cx| {
            assert!(app.transfers.state.offer.is_some());
            cx.notify();
        });
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        app.update(cx, |app, cx| {
            assert!(app.transfers.state.offer.is_none());
            assert_eq!(app.pages, [Page::Saved], "Escape closes nothing else");
            assert!(!app.is_addressed());

            app.nearby_is(offered.clone(), cx);
            app.nearby_is(State::default(), cx);
            assert!(app.is_addressed(), "it says that it was taken back");
            app.accept_offer(cx);
            assert!(app.message.is_none(), "there is nothing to accept");
            cx.notify();
        });
        cx.run_until_parked();
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        app.read_with(cx, |app, _| {
            assert!(!app.is_addressed());
            assert_eq!(app.pages, [Page::Saved]);
        });
    }

    #[gpui_kit::test]
    fn what_ended_elsewhere_is_said(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        let with = |stage| State {
            transfers: vec![sample::a_transfer(0, true, stage)],
            ..State::default()
        };
        app.update(cx, |app, cx| {
            app.nearby_is(with(Stage::Moving), cx);
            assert!(app.message.is_none());
            app.nearby_is(with(Stage::Ended(End::Done)), cx);
            let message = app.message.take();
            assert_eq!(message.as_deref(), Some("Example phone: Sent 12 files"));
            // Once is enough.
            app.nearby_is(with(Stage::Ended(End::Done)), cx);
            assert!(app.message.is_none());
            assert_eq!(app.pages, [], "nothing opens by itself");

            // On its own page it says so itself.
            app.nearby_is(with(Stage::Moving), cx);
            app.open_transfer(0, cx);
            assert_eq!(app.pages, [Page::Transfer, Page::Moving(0)]);
            app.nearby_is(with(Stage::Ended(End::Lost)), cx);
            assert!(app.message.is_none());

            // But not on the one before.
            app.open_transfers(cx);
            app.nearby_is(with(Stage::Moving), cx);
            assert_eq!(app.transfers.devices(), sample::devices(1));
            app.nearby_is(with(Stage::Ended(End::Lost)), cx);
            assert!(app.message.is_some());
            assert_eq!(app.transfers.devices(), [], "the device is gone");
        });
    }

    #[gpui_kit::test]
    fn what_ended_is_there_as_long_as_something_leads_to_it(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        app.update(cx, |app, cx| {
            let ended = Stage::Ended(End::Done);
            let state = State {
                transfers: vec![
                    sample::a_transfer(0, true, ended),
                    sample::a_transfer(1, true, ended),
                    sample::a_transfer(2, true, Stage::Moving),
                ],
                ..State::default()
            };
            app.open_transfers(cx);
            app.open(Page::Moving(0));
            app.nearby_is(state, cx);
            let known = |app: &SomeApp| -> Vec<u64> {
                let transfers = app.transfers.state.transfers.iter();
                transfers.map(|transfer| transfer.id).collect()
            };
            app.look_nearby();
            assert_eq!(known(app), [0, 1, 2], "a page and a message lead to them");
            app.message = None;
            app.go(Tab::Library);
            app.look_nearby();
            assert_eq!(known(app), [0, 2], "the page is only behind another tab");
            app.go_to_root(Tab::Tools);
            app.look_nearby();
            assert_eq!(known(app), [2]);
        });
    }

    #[gpui_kit::test]
    fn a_transfer_that_goes_on_is_left_only_if_the_user_is_sure(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        let with = |stage| State {
            transfers: vec![sample::a_transfer(0, true, stage)],
            ..State::default()
        };
        let open = |app: &mut SomeApp, stage, cx: &mut Context<SomeApp>| {
            app.nearby_is(with(stage), cx);
            app.open_transfer(0, cx);
            cx.notify();
        };
        let mut leave = |stage| {
            app.update(cx, |app, cx| open(app, stage, cx));
            cx.run_until_parked();
            cx.simulate_keystrokes("escape");
            cx.run_until_parked();
            app.read_with(cx, |app, _| (app.dialog, app.pages.len()))
        };
        for stage in [Stage::Asking, Stage::Ended(End::Refused)] {
            assert_eq!(leave(stage), (None, 1), "nothing is lost with it");
        }
        assert_eq!(leave(Stage::Moving), (Some(Dialog::StopTransfer(0)), 2));
        app.update(cx, |app, cx| {
            // There is nothing to stop any more.
            app.nearby_is(with(Stage::Ended(End::Done)), cx);
            assert_eq!((app.dialog, app.pages.len()), (None, 2));
            app.finish_transfer(0);
            assert_eq!(app.pages, [Page::Transfer]);
            assert_eq!(app.transfers.state.transfers, []);
        });
    }
}
