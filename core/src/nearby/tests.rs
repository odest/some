//! Devices that only know each other, on this computer. They don't reach the network it is on.

use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
    thread,
    time::{Duration, Instant, UNIX_EPOCH},
};

use sha2::{Digest, Sha256};

use super::*;

/// Whichever port is free
const ANY: &[u16] = &[0];

/// Has `one` find `other`.
pub fn meet(one: &Nearby, other: &Nearby) {
    let runtime = &one.engine.runtime;
    let port = runtime.block_on(other.engine.port());
    runtime.block_on(one.engine.meet(port));
}

struct Test {
    nearby: Nearby,
    folder: PathBuf,
}

impl Test {
    fn new(name: &str) -> Self {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let folder = format!("some-nearby-{}-{number}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        let me = Me {
            name: name.into(),
            model: "Test".into(),
            kind: Kind::Computer,
        };
        let nearby = Nearby::on(&folder, me, ANY).unwrap();
        assert!(!nearby.was_shown());
        nearby.show().unwrap();
        assert!(nearby.was_shown());
        fs::create_dir_all(folder.join("in")).unwrap();
        Self { nearby, folder }
    }

    /// Two that have found each other.
    fn pair() -> (Self, Self) {
        let (one, other) = (Self::new("One"), Self::new("Other"));
        one.meet(&other);
        (one, other)
    }

    fn meet(&self, other: &Self) {
        meet(&self.nearby, &other.nearby);
    }

    /// The state once it is as `wanted`.
    fn until(&self, wanted: impl Fn(&State) -> bool) -> State {
        let start = Instant::now();
        loop {
            let (_, state) = self.nearby.state();
            if wanted(&state) {
                return state;
            }
            assert!(start.elapsed() < Duration::from_secs(20), "{state:?}");
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn offer(&self) -> Arc<Offer> {
        self.until(|state| state.offer.is_some()).offer.unwrap()
    }

    /// What the last transfer ended with.
    fn end(&self) -> (End, Transfer) {
        let has_ended = |state: &State| state.transfers.first().is_some_and(Transfer::has_ended);
        let transfer = self.until(has_ended).transfers.remove(0);
        match transfer.stage {
            Stage::Ended(end) => (end, transfer),
            _ => unreachable!(),
        }
    }

    fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.folder.join(name);
        fs::write(&path, bytes).unwrap();
        path
    }

    /// Offers `files` to the only device there is, called what they are here.
    fn offer_all(&self, files: &[PathBuf]) -> Sending {
        let name = |path: &Path| {
            let name = path.strip_prefix(&self.folder).unwrap();
            name.to_str().unwrap().replace('\\', "/")
        };
        let outgoing = files.iter().map(|path| Outgoing {
            name: name(path),
            size: path.metadata().unwrap().len(),
            modified: path.metadata().unwrap().modified().ok(),
            text: None,
        });
        let device = self.nearby.state().1.devices.remove(0);
        self.nearby.send(&device.id, outgoing.collect()).unwrap()
    }

    fn send_all(&self, files: &[PathBuf]) {
        let sending = self.offer_all(files);
        for index in sending.answer() {
            if !sending.send(index, File::open(&files[index])) {
                break;
            }
        }
    }

    /// Takes what is offered and saves it in the folder `in`, several files at a time.
    fn take_all(&self) {
        let offer = self.offer();
        let receiving = self.nearby.accept(&offer.id).unwrap();
        thread::scope(|scope| {
            while let Some(arriving) = receiving.next() {
                scope.spawn(move || arriving.end(self.save(&arriving)));
            }
        });
    }

    fn save(&self, arriving: &Arriving) -> io::Result<()> {
        let path = self.received(arriving.name());
        fs::create_dir_all(path.parent().unwrap())?;
        let written = arriving.write(File::create_new(&path)?);
        if written.is_err() {
            fs::remove_file(&path)?;
        }
        written
    }

    fn received(&self, name: &str) -> PathBuf {
        self.folder.join("in").join(name)
    }

    fn all_received(&self) -> Vec<String> {
        let files = fs::read_dir(self.folder.join("in")).unwrap().flatten();
        let mut names: Vec<String> = files
            .map(|file| file.file_name().to_str().unwrap().into())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Test {
    fn drop(&mut self) {
        self.nearby
            .runtime
            .take()
            .unwrap()
            .shutdown_timeout(Duration::from_secs(1));
        _ = fs::remove_dir_all(&self.folder);
    }
}

/// `length` bytes that aren't the same anywhere.
fn bytes(length: usize) -> Vec<u8> {
    let mut random = length as u64 + 1;
    let next = |_| {
        random = random
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (random >> 56) as u8
    };
    (0..length).map(next).collect()
}

fn hash(path: &Path) -> Vec<u8> {
    Sha256::digest(fs::read(path).unwrap()).to_vec()
}

#[test]
fn files_arrive_as_they_were() {
    let (one, other) = Test::pair();
    let device = one.nearby.state().1.devices.remove(0);
    assert_eq!(
        (device.name.as_str(), device.kind),
        ("Other", Kind::Computer)
    );
    assert_eq!(device.model.as_deref(), Some("Test"));

    let files = [
        one.file("large.bin", &bytes(20_000_000)),
        one.file("empty", b""),
        one.file("čřž 写真 🎵 #1 & 100%+'a'.m4a", &bytes(1)),
        one.file(".profile", &bytes(70_000)),
    ];
    let long_ago = UNIX_EPOCH + Duration::from_secs(1_600_000_000);
    let file = File::options().write(true).open(&files[0]).unwrap();
    file.set_modified(long_ago).unwrap();
    drop(file);

    thread::scope(|scope| {
        scope.spawn(|| one.send_all(&files));
        let offer = other.offer();
        assert_eq!(offer.from.name, "One");
        assert_eq!((offer.files.len(), offer.size()), (4, 20_070_001));
        assert_eq!(offer.files[0].name, ".profile");
        other.take_all();
    });
    for file in &files {
        let received = other.received(file.file_name().unwrap().to_str().unwrap());
        assert_eq!(hash(file), hash(&received), "{file:?}");
    }
    let received = other.received("large.bin").metadata().unwrap();
    assert_eq!(received.modified().unwrap(), long_ago);

    for test in [&one, &other] {
        let (end, transfer) = test.end();
        assert_eq!(end, End::Done);
        assert_eq!((transfer.arrived(), transfer.failed()), (4, 0));
        assert_eq!((transfer.moved(), transfer.progress()), (20_070_001, 1.));
        let whole = |file: &Part| file.fate == Fate::Arrived && file.moved == file.size;
        assert!(transfer.files.iter().all(whole), "{transfer:?}");
        assert_eq!(transfer.sending, std::ptr::eq(test, &one));
        test.nearby.forget(transfer.id);
        assert!(test.nearby.state().1.transfers.is_empty());
    }

    // The one who received knows the other by now, so it goes back the same way.
    let back = other.until(|state| !state.devices.is_empty());
    assert_eq!(back.devices[0].name, "One");
    let file = other.file("back.txt", b"back");
    thread::scope(|scope| {
        scope.spawn(|| other.send_all(&[file]));
        one.take_all();
    });
    assert_eq!(fs::read(one.received("back.txt")).unwrap(), b"back");
}

#[test]
fn many_files_arrive() {
    let (one, other) = Test::pair();
    let files: Vec<PathBuf> = (0..500)
        .map(|number| one.file(&format!("{number}.txt"), &bytes(number)))
        .collect();
    thread::scope(|scope| {
        scope.spawn(|| one.send_all(&files));
        other.take_all();
    });
    assert_eq!(other.end().1.arrived(), 500);
    assert_eq!(other.all_received().len(), 500);
    assert_eq!(hash(&files[499]), hash(&other.received("499.txt")));
}

#[test]
fn what_isnt_wanted_isnt_sent() {
    let (one, other) = Test::pair();
    let sending = one.offer_all(&[one.file("a", b"a")]);
    thread::scope(|scope| {
        let answer = scope.spawn(|| sending.answer());
        let offer = other.offer();
        assert!(!answer.is_finished());
        other.nearby.refuse(&offer.id);
        assert!(answer.join().unwrap().is_empty());
        assert_eq!(one.end().0, End::Refused);
    });
    let (_, state) = other.nearby.state();
    assert!(state.offer.is_none() && state.transfers.is_empty());

    // One that is hidden wants nothing.
    let file = [one.file("b", b"b")];
    let sending = one.offer_all(&file);
    other.nearby.hide();
    assert!(sending.answer().is_empty());
    assert!(matches!(one.end().0, End::Refused | End::Unreachable));
    assert!(!other.nearby.state().1.visible);
}

#[test]
fn an_offer_can_be_taken_back() {
    let (one, other) = Test::pair();
    let sending = one.offer_all(&[one.file("a", b"a")]);
    thread::scope(|scope| {
        scope.spawn(|| assert!(sending.answer().is_empty()));
        let offer = other.offer();
        one.nearby.stop(sending.id());
        other.until(|state| state.offer.is_none());
        assert!(other.nearby.accept(&offer.id).is_none());
    });
    assert_eq!(one.end().0, End::StoppedHere);
    assert!(other.nearby.state().1.transfers.is_empty());
}

/// Sends a file from `one` to `other` whose writing goes on until `stop` has been done, and gives
/// what both ended with.
fn stopped_midway(one: &Test, other: &Test, stop: impl FnOnce() + Send) -> (End, End) {
    let files = [
        one.file("first", b"1"),
        one.file("large", &bytes(60_000_000)),
        one.file("z", b"z"),
    ];
    let ends = stopped_at(one, other, &files, stop);
    assert_eq!(other.all_received(), ["first"]);
    for test in [one, other] {
        let (_, transfer) = test.end();
        let [first, large, last] = &transfer.files[..] else {
            panic!("{transfer:?}");
        };
        assert_eq!(first.fate, Fate::Arrived);
        // It can break off before the word comes that it was stopped.
        let broken = [Failure::Left, Failure::Damaged].map(Fate::Failed);
        assert!(broken.contains(&large.fate) && large.moved > 0, "{large:?}");
        assert_eq!(last.fate, Fate::Failed(Failure::Left));
    }
    ends
}

/// Sends `files` and calls `stop` once some of the large one is there.
fn stopped_at(
    one: &Test,
    other: &Test,
    files: &[PathBuf],
    stop: impl FnOnce() + Send,
) -> (End, End) {
    thread::scope(|scope| {
        scope.spawn(|| one.send_all(files));
        scope.spawn(|| other.take_all());
        other.until(|state| {
            let transfer = state.transfers.first();
            transfer.is_some_and(|transfer| transfer.moved() > 1_000_000)
        });
        stop();
    });
    (one.end().0, other.end().0)
}

#[test]
fn either_side_can_stop() {
    let (one, other) = Test::pair();
    let stop = |test: &Test| test.nearby.stop(test.nearby.state().1.transfers[0].id);
    let ends = stopped_midway(&one, &other, || stop(&one));
    assert_eq!(ends, (End::StoppedHere, End::StoppedThere));

    let (one, other) = Test::pair();
    let ends = stopped_midway(&one, &other, || stop(&other));
    assert_eq!(ends, (End::StoppedThere, End::StoppedHere));

    // Both go on afterwards.
    fs::remove_file(other.received("first")).unwrap();
    let file = one.file("again", b"again");
    thread::scope(|scope| {
        scope.spawn(|| one.send_all(&[file]));
        other.take_all();
    });
    assert_eq!(other.end().0, End::Done);
}

#[test]
fn a_file_that_breaks_off_as_the_last_one_isnt_done() {
    let stop = |test: &Test| test.nearby.stop(test.nearby.state().1.transfers[0].id);
    for (is_sender, wanted) in [
        (true, (End::StoppedHere, End::StoppedThere)),
        (false, (End::StoppedThere, End::StoppedHere)),
    ] {
        let (one, other) = Test::pair();
        let files = [one.file("large", &bytes(60_000_000))];
        let ends = stopped_at(&one, &other, &files, || {
            stop(if is_sender { &one } else { &other });
        });
        assert_eq!(ends, wanted);
        assert!(other.all_received().is_empty());
    }
}

#[test]
fn a_transfer_goes_on_when_its_device_is_hidden() {
    let (one, other) = Test::pair();
    let files = [
        one.file("large", &bytes(60_000_000)),
        one.file("last", b"last"),
    ];
    thread::scope(|scope| {
        scope.spawn(|| one.send_all(&files));
        scope.spawn(|| other.take_all());
        other.until(|state| {
            state
                .transfers
                .first()
                .is_some_and(|transfer| transfer.moved() > 0)
        });
        other.nearby.hide();
        one.nearby.hide();
        assert!(!other.nearby.state().1.visible);
    });
    assert_eq!((one.end().0, other.end().0), (End::Done, End::Done));
    assert_eq!(other.all_received(), ["large", "last"]);
    // After that there is nothing left to reach.
    let runtime = &other.nearby.engine.runtime;
    runtime.block_on(async {
        tokio::time::sleep(Duration::from_secs(3)).await;
        assert!(other.nearby.engine.port().await == engine::PORTS[0]);
    });
}

#[test]
fn a_device_that_is_gone_is_noticed() {
    let (one, other) = Test::pair();
    let files = [one.file("large", &bytes(60_000_000))];
    thread::scope(|scope| {
        scope.spawn(|| one.send_all(&files));
        let offer = other.offer();
        let receiving = other.nearby.accept(&offer.id).unwrap();
        let arriving = receiving.next().unwrap();
        // What is left of a device whose app has been closed
        other
            .nearby
            .engine
            .runtime
            .block_on(other.nearby.engine.vanish());
        assert!(
            arriving
                .write(File::create_new(other.received("large")).unwrap())
                .is_err()
        );
        assert_eq!(one.end().0, End::Lost);
    });
    let sending = one.offer_all(&files);
    assert!(sending.answer().is_empty());
    assert_eq!(one.end().0, End::Unreachable);
}

#[test]
fn a_device_that_was_gone_comes_back() {
    let (one, other) = Test::pair();
    let id = &one.nearby.state().1.devices[0].id;
    let runtime = &one.nearby.engine.runtime;
    runtime.block_on(async {
        let (_, channels) = one.nearby.engine.found(id).await.unwrap();
        for channel in channels {
            let gone = Err("no answer".into());
            one.nearby.engine.tried(id, &channel, gone).await;
        }
    });
    one.until(|state| state.devices.is_empty());
    other.meet(&one);
    one.until(|state| state.devices.len() == 1);
}

#[test]
fn a_refresh_looks_whether_the_others_are_there() {
    let (one, other) = Test::pair();
    let refreshed = || {
        one.nearby.refresh();
        assert!(one.nearby.state().1.refreshing);
        one.until(|state| !state.refreshing).devices.len()
    };
    assert_eq!(refreshed(), 1);
    let engine = &other.nearby.engine;
    engine.runtime.block_on(engine.vanish());
    // One that only doesn't answer in time is given a second chance.
    refreshed();
    assert_eq!(refreshed(), 0);

    one.nearby.hide();
    one.nearby.refresh();
    assert!(!one.nearby.state().1.refreshing, "nobody looks for others");
}

#[test]
fn a_file_that_cant_be_read_or_saved_is_left_out() {
    let (one, other) = Test::pair();
    let files = [
        one.file("a", b"aaa"),
        one.file("gone", b"gone"),
        one.file("z", b"zzz"),
    ];
    let shorter = one.file("shorter", &bytes(1000));
    let files = [&files[..], std::slice::from_ref(&shorter)].concat();
    thread::scope(|scope| {
        scope.spawn(|| {
            let sending = one.offer_all(&files);
            assert_eq!(sending.answer(), [0, 1, 2, 3]);
            assert!(sending.send(0, File::open(&files[0])));
            assert!(sending.send(1, File::open(one.folder.join("not there"))));
            assert!(sending.send(2, File::open(&files[2])));
            fs::write(&shorter, "less").unwrap();
            sending.send(3, File::open(&shorter));
        });
        let offer = other.offer();
        let receiving = other.nearby.accept(&offer.id).unwrap();
        while let Some(arriving) = receiving.next() {
            match arriving.name() {
                "z" => arriving.end(Err(io::Error::other("no"))),
                _ => arriving.end(other.save(&arriving)),
            }
        }
    });
    assert_eq!(other.all_received(), ["a"]);
    let fates = |test: &Test| {
        let (end, transfer) = test.end();
        assert_eq!(end, End::Done);
        assert_eq!((transfer.arrived(), transfer.failed()), (1, 3));
        assert_eq!(transfer.progress(), 1.);
        let files = transfer.files.into_iter();
        files
            .map(|file| (file.name.to_string(), file.fate))
            .collect::<Vec<_>>()
    };
    let known = |fates: [(&str, Fate); 4]| fates.map(|(name, fate)| (name.to_owned(), fate));
    // Each side only knows what it did itself.
    let (unread, damaged) = (
        Fate::Failed(Failure::Unread),
        Fate::Failed(Failure::Damaged),
    );
    let sent = [
        ("a", Fate::Arrived),
        ("gone", unread),
        ("z", Fate::Failed(Failure::Untaken)),
        ("shorter", unread),
    ];
    assert_eq!(fates(&one), known(sent));
    let received = [
        ("a", Fate::Arrived),
        ("gone", damaged),
        ("shorter", damaged),
        ("z", Fate::Failed(Failure::Unsaved)),
    ];
    assert_eq!(fates(&other), known(received));
}

#[test]
fn a_file_that_failed_is_sent_again() {
    let (one, other) = Test::pair();
    let files = [one.file("a", b"a"), one.file("b", b"bbb")];
    let sending = one.offer_all(&files);
    let send = |sending: &Sending| {
        for index in sending.answer() {
            sending.send(index, File::open(&files[index]));
        }
    };
    thread::scope(|scope| {
        scope.spawn(|| send(&sending));
        let offer = other.offer();
        let receiving = other.nearby.accept(&offer.id).unwrap();
        while let Some(arriving) = receiving.next() {
            match arriving.name() {
                "b" => arriving.end(Err(io::Error::other("no"))),
                _ => arriving.end(other.save(&arriving)),
            }
        }
    });
    let (_, transfer) = one.end();
    assert_eq!((transfer.arrived(), transfer.failed()), (1, 1));
    assert!(sending.again(0).is_none(), "it is there");

    let refused = sending.again(1).unwrap();
    assert!(sending.again(1).is_none(), "it is on its way");
    let (_, state) = one.nearby.state();
    assert_eq!(state.transfers.len(), 1);
    let transfer = &state.transfers[0];
    assert_eq!((transfer.id, transfer.stage), (sending.id(), Stage::Asking));
    assert!(transfer.has_begun());
    thread::scope(|scope| {
        scope.spawn(|| send(&refused));
        let offer = other.offer();
        assert_eq!((offer.files.len(), &*offer.files[0].name), (1, "b"));
        other.nearby.refuse(&offer.id);
    });
    let (end, transfer) = one.end();
    assert_eq!((end, transfer.failed()), (End::Refused, 1));

    let again = refused.again(1).unwrap();
    drop((sending, refused));
    thread::scope(|scope| {
        scope.spawn(|| send(&again));
        other.take_all();
    });
    let (end, transfer) = one.end();
    assert_eq!((end, transfer.arrived()), (End::Done, 2));
    assert_eq!((transfer.moved(), transfer.progress()), (4, 1.));
    assert_eq!(other.all_received(), ["a", "b"]);
}

#[test]
fn nothing_more_comes_once_there_is_no_room() {
    let (one, other) = Test::pair();
    let files = [
        one.file("a", b"a"),
        one.file("b", b"b"),
        one.file("c", b"c"),
    ];
    thread::scope(|scope| {
        scope.spawn(|| one.send_all(&files));
        let offer = other.offer();
        let receiving = other.nearby.accept(&offer.id).unwrap();
        let arriving = receiving.next().unwrap();
        arriving.end(Err(io::ErrorKind::StorageFull.into()));
        assert!(receiving.next().is_none());
    });
    assert_eq!((one.end().0, other.end().0), (End::StoppedThere, End::Full));
}

#[test]
fn a_folder_arrives_as_one() {
    let (one, other) = Test::pair();
    fs::create_dir_all(one.folder.join("Folder/inner")).unwrap();
    let files = ["Folder/a.txt", "Folder/inner/a.txt", "alone.txt"];
    let files = files.map(|name| one.file(name, name.as_bytes()));
    thread::scope(|scope| {
        scope.spawn(|| one.send_all(&files));
        let offer = other.offer();
        let names: Vec<&str> = offer.files.iter().map(|file| &*file.name).collect();
        assert_eq!(names, ["alone.txt", "Folder/a.txt", "Folder/inner/a.txt"]);
        other.take_all();
    });
    assert_eq!(other.end().1.arrived(), 3);
    assert_eq!(other.all_received(), ["Folder", "alone.txt"]);
    let inner = fs::read(other.received("Folder/inner/a.txt")).unwrap();
    assert_eq!(inner, b"Folder/inner/a.txt");
}

#[test]
fn a_text_alone_is_shown() {
    let (one, other) = Test::pair();
    let device = one.nearby.state().1.devices.remove(0);
    let send = |texts: &[&str]| {
        let texts = texts.iter().map(|text| Outgoing::text((*text).into()));
        one.nearby.send(&device.id, texts.collect()).unwrap()
    };
    let long = "čřž 写真 🎵\n".repeat(10_000);
    for text in ["first", &long] {
        assert!(send(&[text]).answer().is_empty());
        let (end, transfer) = one.end();
        assert_eq!((end, transfer.arrived()), (End::Done, 1));
        assert_eq!(transfer.progress(), 1.);
    }
    let (_, state) = other.nearby.state();
    assert!(state.offer.is_none() && state.transfers.is_empty());
    let texts: Vec<&str> = state.texts.iter().map(|text| &*text.text).collect();
    assert_eq!(texts, ["first", &long]);
    assert_eq!(state.texts[0].from.name, "One");
    other.nearby.close_text(&state.texts[0].id);
    assert_eq!(other.nearby.state().1.texts, state.texts[1..]);

    // Among others it is a file.
    let sending = send(&["one", "two"]);
    thread::scope(|scope| {
        scope.spawn(|| {
            for index in sending.answer() {
                sending.send(index, Err(io::ErrorKind::NotFound.into()));
            }
        });
        other.take_all();
    });
    assert_eq!(one.end().1.arrived(), 2);
    assert_eq!(other.all_received(), ["one.txt", "two.txt"]);
    assert_eq!(fs::read(other.received("two.txt")).unwrap(), b"two");
}

#[test]
fn nobody_can_send_texts_without_end() {
    let (one, other) = Test::pair();
    let device = one.nearby.state().1.devices.remove(0);
    let send = || {
        let text = vec![Outgoing::text("again".into())];
        one.nearby.send(&device.id, text).unwrap().answer();
        one.end().0
    };
    while send() == End::Done {}
    assert_eq!(one.end().0, End::Refused);
    let texts = other.nearby.state().1.texts;
    other.nearby.close_text(&texts[0].id);
    assert_eq!(send(), End::Done);
}

#[test]
fn a_taken_port_is_left_to_who_has_it() {
    static PORTS: std::sync::OnceLock<[u16; 2]> = std::sync::OnceLock::new();
    let taken = std::net::TcpListener::bind("0.0.0.0:0").unwrap();
    let ports = PORTS.get_or_init(|| [taken.local_addr().unwrap().port(), 0]);
    let folder = std::env::temp_dir().join(format!("some-nearby-port-{}", std::process::id()));
    let me = Me {
        name: "Taken".into(),
        model: "Test".into(),
        kind: Kind::Phone,
    };
    let nearby = Nearby::on(&folder, me, ports).unwrap();
    nearby.show().unwrap();
    let port = nearby.engine.runtime.block_on(nearby.engine.port());
    assert_ne!(port, ports[0]);
    assert_eq!(nearby.state().1.port, port);
    drop(nearby);
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn waiting_for_the_state_ends() {
    let one = Test::new("One");
    let nearby = &one.nearby;
    let (seen, _) = nearby.state();
    thread::scope(|scope| {
        let waiting = scope.spawn(move || nearby.state_after(seen));
        nearby.hide();
        let (count, state) = waiting.join().unwrap().unwrap();
        assert!(count > seen);
        assert!(!state.visible || nearby.state_after(count).is_some());
        let (seen, _) = nearby.state();
        let waiting = scope.spawn(move || nearby.state_after(seen));
        nearby.close();
        assert!(waiting.join().unwrap().is_none());
    });
}
