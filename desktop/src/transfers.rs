//! Files that go to the devices on the same network, and those that come from them.

use std::{
    collections::HashMap,
    fs::File,
    io, mem,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{Arc, Mutex, PoisonError},
    thread,
};

use gpui_kit::*;
use some_core::{
    Saving,
    nearby::{Arriving, Device, End, Nearby, Outgoing, Receiving, Stage, State, Transfer},
    place_file,
};

use crate::{
    app::{Page, Section, SomeApp, Tab},
    downloads::{PartFile, folder_of_parts},
    feeds::away,
    language::texts,
    local::{Form, form},
    shell, system, words,
};

/// A file that was picked to be sent.
#[derive(Clone, Debug, PartialEq)]
pub struct Picked {
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
}

/// Where a file that came is now.
#[derive(Clone, Debug, PartialEq)]
pub struct Saved {
    pub path: PathBuf,
    /// Where the library shows it, if it does
    pub section: Option<Section>,
}

/// By the transfers they came with.
type AllSaved = Arc<Mutex<HashMap<u64, Vec<Saved>>>>;

#[derive(Default)]
pub struct Transfers {
    pub state: State,
    /// What the others see this computer as
    pub name: SharedString,
    /// Whether the page shows what others send, rather than sending
    pub receives: bool,
    /// The files to send
    pub files: Rc<Vec<Picked>>,
    /// Whether this computer couldn't be put on the network
    pub failed: bool,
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
    /// The last files that went to the device `id`, or go there.
    pub fn to(&self, id: &str) -> Option<&Transfer> {
        let mut transfers = self.state.transfers.iter();
        transfers.find(|transfer| transfer.sending && transfer.device.id == id)
    }

    /// Those that come from others, or came.
    pub fn incoming(&self) -> impl Iterator<Item = &Transfer> {
        let transfers = self.state.transfers.iter();
        transfers.filter(|transfer| !transfer.sending)
    }

    /// The devices that can be sent to, and those that are gone but whose last transfer says how it
    /// ended.
    pub fn devices(&self) -> Vec<Device> {
        let mut devices = self.state.devices.clone();
        for transfer in self.state.transfers.iter().filter(|it| it.sending) {
            if !devices.iter().any(|device| device.id == transfer.device.id) {
                devices.push(transfer.device.clone());
            }
        }
        devices
    }

    /// How large the picked files are together.
    pub fn size(&self) -> u64 {
        self.files.iter().map(|file| file.size).sum()
    }

    /// Where the files of the transfer `id` are.
    pub fn saved(&self, id: u64) -> Vec<Saved> {
        let saved = self.saved.lock().unwrap_or_else(PoisonError::into_inner);
        saved.get(&id).cloned().unwrap_or_default()
    }

    #[cfg(feature = "capture")]
    pub fn save(&mut self, id: u64, saved: Vec<Saved>) {
        self.saved.lock().unwrap().insert(id, saved);
    }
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

/// The files at `paths`, and whether there were folders too.
fn look_at(paths: Vec<PathBuf>) -> (Vec<Picked>, bool) {
    let mut has_folders = false;
    let files = paths.into_iter().filter_map(|path| {
        let about = path.metadata().ok()?;
        if about.is_dir() {
            has_folders = true;
            return None;
        }
        Some(Picked {
            name: path.file_name()?.to_string_lossy().into_owned(),
            size: about.len(),
            path,
        })
    });
    (files.collect(), has_folders)
}

/// Offers the files at `paths` to the device `id`, and sends those that it wants. Says whether it was
/// there at all.
fn send(nearby: &Nearby, id: &str, paths: &[PathBuf]) -> bool {
    let outgoing = paths.iter().map(|path| {
        // As it is now, which can be other than when it was picked. One that is gone fails later.
        let about = path.metadata().ok();
        let modified = about.as_ref().and_then(|about| about.modified().ok());
        Outgoing {
            name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into(),
            size: about.map_or(0, |about| about.len()),
            modified,
            text: None,
        }
    });
    let Some(sending) = nearby.send(id, outgoing.collect()) else {
        return false;
    };
    for index in sending.answer() {
        if !sending.send(index, File::open(&paths[index])) {
            break;
        }
    }
    true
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

/// Saves what comes with `receiving` until it has ended, and gives `saved` each file that is there.
fn receive(receiving: &Receiving, saved: impl Fn(Saved) + Sync) {
    let folders = Folders::default();
    thread::scope(|scope| {
        while let Some(arriving) = receiving.next() {
            let (saved, folders) = (&saved, &folders);
            scope.spawn(move || {
                let result = save(&arriving, folders);
                arriving.end(result.map(saved));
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
            let (mut seen, mut state) = nearby.state();
            loop {
                let updated = app.update(cx, |app, cx| app.nearby_is(state, cx));
                if updated.is_err() {
                    return;
                }
                let nearby = nearby.clone();
                let Some(next) = away(cx, move || nearby.state_after(seen)).await else {
                    return;
                };
                (seen, state) = next;
            }
        }));
    }

    /// Whether the transfers are on screen.
    pub fn shows_transfers(&self) -> bool {
        !self.player_open && self.pages.last() == Some(&Page::Transfer)
    }

    /// Whether the side of the page that `transfer` is on can be seen.
    fn shows(&self, transfer: &Transfer) -> bool {
        self.shows_transfers() && self.transfers.receives != transfer.sending
    }

    /// Has the devices looked for only while they are on screen. What ended is left out once it was
    /// seen. Called once in every frame.
    pub fn look_nearby(&mut self) {
        let looking = self.shows_transfers();
        if mem::replace(&mut self.transfers.looking, looking) == looking {
            return;
        }
        let Some(nearby) = &self.services.nearby else {
            return;
        };
        nearby.look(looking);
        if !looking {
            for transfer in self.transfers.state.transfers.iter() {
                if transfer.has_ended() {
                    nearby.forget(transfer.id);
                }
            }
        }
    }

    /// Whether the devices are on screen and can be looked for anew.
    pub fn can_refresh_devices(&self) -> bool {
        let Transfers {
            state, receives, ..
        } = &self.transfers;
        self.shows_transfers() && !receives && state.visible && !state.refreshing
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
            let in_library = |saved: &Saved| saved.section.is_some();
            if self.transfers.saved(transfer.id).iter().any(in_library) && self.device.is_known() {
                self.look_through_device(cx);
            }
            if !self.shows(&transfer) && transfer.stage != Stage::Ended(End::StoppedHere) {
                let (said, _) = status(&transfer);
                let message = format!("{}: {said}", transfer.device.name);
                self.say_of_transfer(message, !transfer.sending, cx);
            }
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

    /// Opens the page of the transfers, over its tab, on the side that `receives` or the one that sends.
    pub fn open_transfers(&mut self, receives: bool, cx: &mut Context<Self>) {
        self.go_to_root(Tab::Tools);
        self.transfers.receives = receives;
        self.open(Page::Transfer);
        self.join_nearby(cx);
    }

    /// Lets the user pick files to send, and offers them to `device` right away if there is one.
    pub fn pick_files(&mut self, device: Option<Device>, cx: &mut Context<Self>) {
        let files = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(texts::transfer_choose().into()),
        });
        self.transfers.picking = Some(cx.spawn(async move |app, cx| {
            let Ok(Ok(Some(files))) = files.await else {
                return;
            };
            let (files, _) = away(cx, move || look_at(files)).await;
            let _ = app.update(cx, |app, cx| {
                app.add_files(files);
                if let Some(device) = device {
                    app.send_picked(&device, cx);
                }
                cx.notify();
            });
        }));
    }

    /// Adds the files that were dropped on the page to those to send.
    pub fn drop_files(&mut self, paths: &ExternalPaths, cx: &mut Context<Self>) {
        let paths = paths.paths().to_vec();
        cx.spawn(async move |app, cx| {
            let (files, has_folders) = away(cx, move || look_at(paths)).await;
            let _ = app.update(cx, |app, cx| {
                app.transfers.receives = false;
                app.add_files(files);
                if has_folders {
                    app.say(texts::transfer_no_folders(), cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Sends the files that were dropped on `device` there, and leaves the picked ones as they are.
    pub fn drop_on(&mut self, device: &Device, paths: &ExternalPaths, cx: &mut Context<Self>) {
        let (paths, device) = (paths.paths().to_vec(), device.clone());
        cx.spawn(async move |app, cx| {
            let (files, has_folders) = away(cx, move || look_at(paths)).await;
            let _ = app.update(cx, |app, cx| {
                let paths: Vec<_> = files.into_iter().map(|file| file.path).collect();
                if !paths.is_empty() {
                    app.send_files(&device, paths, cx);
                }
                if has_folders {
                    app.say(texts::transfer_no_folders(), cx);
                }
            });
        })
        .detach();
    }

    /// Adds `files` to those to send, each once.
    pub fn add_files(&mut self, files: Vec<Picked>) {
        let picked = Rc::make_mut(&mut self.transfers.files);
        for file in files {
            if !picked.iter().any(|other| other.path == file.path) {
                picked.push(file);
            }
        }
    }

    /// Leaves the file at `index` out, or all of them.
    pub fn remove_file(&mut self, index: Option<usize>) {
        let picked = Rc::make_mut(&mut self.transfers.files);
        match index {
            Some(index) if index < picked.len() => _ = picked.remove(index),
            Some(_) => {}
            None => picked.clear(),
        }
    }

    /// Offers the picked files to `device`, or has some picked for it if there are none. They stay,
    /// for another device to get them too.
    pub fn send_picked(&mut self, device: &Device, cx: &mut Context<Self>) {
        if self.transfers.files.is_empty() {
            return self.pick_files(Some(device.clone()), cx);
        }
        let paths = self.transfers.files.iter().map(|file| file.path.clone());
        self.send_files(device, paths.collect(), cx);
    }

    fn send_files(&mut self, device: &Device, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let last = self.transfers.to(&device.id);
        if last.is_some_and(|last| !last.has_ended()) {
            return;
        }
        let Some(nearby) = self.services.nearby.clone() else {
            return;
        };
        if let Some(last) = last {
            nearby.forget(last.id);
        }
        let (id, name) = (device.id.clone(), device.name.clone());
        cx.spawn(async move |app, cx| {
            let was_there = away(cx, move || send(&nearby, &id, &paths)).await;
            if !was_there {
                let _ = app.update(cx, |app, cx| {
                    app.say(format!("{name}: {}", texts::transfer_unreachable()), cx);
                    cx.notify();
                });
            }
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
        let (all, from) = (self.transfers.saved.clone(), offer.from.name.clone());
        let receiving = blocking::unblock(move || {
            let Some(receiving) = nearby.accept(&offer.id) else {
                return;
            };
            let id = receiving.id();
            receive(&receiving, |saved| {
                let mut all = all.lock().unwrap_or_else(PoisonError::into_inner);
                all.entry(id).or_default().push(saved);
            });
        });
        receiving.detach();
        if self.shows_transfers() {
            self.transfers.receives = true;
        } else {
            self.say_of_transfer(texts::transfer_receiving(from), true, cx);
        }
    }

    pub fn refuse_offer(&mut self) {
        let offer = self.transfers.state.offer.take();
        if let (Some(offer), Some(nearby)) = (offer, &self.services.nearby) {
            nearby.refuse(&offer.id);
        }
    }

    /// Whether somebody else has asked or told something that lies over the page.
    pub fn is_addressed(&self) -> bool {
        self.transfers.state.offer.is_some() || !self.transfers.state.texts.is_empty()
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
        }
    }

    /// Opens the part of the library that shows what came.
    pub fn show_in_library(&mut self, section: Section) {
        self.go_to_root(Tab::Library);
        self.show_section(section);
    }

    pub fn stop_transfer(&mut self, id: u64) {
        if let Some(nearby) = &self.services.nearby {
            nearby.stop(id);
        }
    }

    pub fn forget_transfer(&mut self, id: u64) {
        self.transfers.state.transfers.retain(|it| it.id != id);
        if let Some(nearby) = &self.services.nearby {
            nearby.forget(id);
        }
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
    fn dropped_files_are_picked_once_and_folders_not(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        let folder = Folder::new();
        app.update(cx, |app, cx| {
            app.open_transfers(true, cx);
            assert!(app.shows_transfers());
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
            let file = Picked {
                path: folder.0.join("Example.txt"),
                name: "Example.txt".into(),
                size: 7,
            };
            assert_eq!(*app.transfers.files, [file]);
            assert!(!app.transfers.receives, "they are to be sent");
            assert_eq!(app.message.as_deref(), Some("Folders can't be sent."));
            app.remove_file(Some(0));
            assert!(app.transfers.files.is_empty());
        });
    }

    #[gpui_kit::test]
    fn the_devices_can_be_refreshed_where_they_are(cx: &mut TestAppContext) {
        let (app, cx) = open(cx);
        app.update(cx, |app, cx| {
            app.open_transfers(false, cx);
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
            app.transfers.receives = true;
            assert!(!app.can_refresh(), "there are none on this side");
        });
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
            // It was taken back meanwhile.
            app.nearby_is(State::default(), cx);
            app.accept_offer(cx);
            assert!(app.message.is_none());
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
            // On its own page it says so itself.
            app.open_transfers(false, cx);
            app.nearby_is(with(Stage::Moving), cx);
            app.nearby_is(with(Stage::Ended(End::Lost)), cx);
            assert!(app.message.is_none());
            // But not on the side of what is received.
            app.open_transfers(true, cx);
            app.nearby_is(with(Stage::Moving), cx);
            app.nearby_is(with(Stage::Ended(End::Lost)), cx);
            assert!(app.message.is_some());
            // The device is gone, but not what became of the files.
            assert_eq!(app.transfers.devices(), sample::devices(1));
        });
    }
}
