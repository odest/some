//! Devices that only know each other, on this computer.

use std::{
    env, fs,
    path::PathBuf,
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use super::*;
use crate::{
    library::{
        List,
        tests::{ids, songs},
    },
    nearby::{Me, tests::meet},
};

struct Test {
    sync: DeviceSync,
    library: Library,
    nearby: Arc<Nearby>,
    folder: PathBuf,
}

impl Test {
    fn new(name: &str) -> Self {
        let folder = env::temp_dir().join(format!("some-sync-{}", uuid::Uuid::new_v4()));
        let me = Me {
            name: name.into(),
            model: "Test".into(),
            kind: Kind::Computer,
        };
        let nearby = Arc::new(Nearby::on(&folder, me, &[0]).unwrap());
        let library = Library::passing();
        let sync = DeviceSync::new(library.clone(), nearby.clone());
        nearby.show().unwrap();
        Self {
            sync,
            library,
            nearby,
            folder,
        }
    }

    fn id(&self) -> String {
        self.nearby.id().unwrap()
    }

    /// The state once it is as `wanted`.
    fn until(&self, wanted: impl Fn(&State) -> bool) -> State {
        self.wait(|| Some(self.sync.state().1).filter(&wanted))
    }

    fn wait<T>(&self, wanted: impl Fn() -> Option<T>) -> T {
        let start = Instant::now();
        loop {
            if let Some(wanted) = wanted() {
                return wanted;
            }
            let state = self.sync.state().1;
            assert!(start.elapsed() < Duration::from_secs(20), "{state:?}");
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn until_liked(&self, wanted: &[&str]) {
        self.wait(|| (ids(&self.library, List::LikedSongs) == wanted).then_some(()));
    }

    fn step(&self, wanted: impl Fn(&Step) -> bool) -> Step {
        let state = self.until(|state| state.pairing.as_ref().is_some_and(|it| wanted(&it.step)));
        state.pairing.unwrap().step
    }

    fn until_synced(&self) {
        let is_synced = |it: &Paired| it.link == Link::Here && it.synced.is_some();
        self.until(|state| state.on && state.devices.iter().all(is_synced));
    }

    /// Asks `other` until both show a code.
    fn ask(&self, other: &Self) -> (Step, Step) {
        self.sync.turn(true);
        let is_there = |state: &State| state.around.iter().any(|it| it.id == other.id());
        assert!(!self.until(is_there).on);
        self.sync.pair(&other.id());
        let is_code = |step: &Step| matches!(step, Step::Compare(_));
        (self.step(is_code), other.step(is_code))
    }

    fn pair_with(&self, other: &Self) {
        meet(&self.nearby, &other.nearby);
        let (here, there) = self.ask(other);
        assert_eq!(here, there);
        self.sync.agree();
        self.step(|step| *step == Step::Waiting);
        other.sync.agree();
        self.until_synced();
        other.until_synced();
    }
}

impl Drop for Test {
    fn drop(&mut self) {
        self.sync.close();
        self.nearby.close();
        _ = fs::remove_dir_all(&self.folder);
    }
}

#[test]
fn paired_devices_keep_the_same_library() {
    let (one, other) = (Test::new("One"), Test::new("Other"));
    one.library.put(List::LikedSongs, &songs(&["1"]));
    other.library.put(List::SavedMusic, &songs(&["2"]));
    one.pair_with(&other);
    other.until_liked(&["1"]);
    let state = one.sync.state().1;
    assert_eq!(state.devices[0].name, "Other");
    assert!(!state.adding && state.pairing.is_none() && state.around.is_empty());

    // What changes afterwards goes there by itself.
    other.library.put(List::LikedSongs, &songs(&["3"]));
    one.until_liked(&["1", "3"]);
    one.library.take(&[List::LikedSongs], &["1"]);
    other.until_liked(&["3"]);

    // Off means off, on both.
    other.sync.turn(false);
    one.until(|state| state.devices[0].link == Link::Away);
    one.library.put(List::LikedSongs, &songs(&["4"]));
    one.sync.sync(&other.id());
    thread::sleep(Duration::from_millis(500));
    assert_eq!(ids(&other.library, List::LikedSongs), ["3"]);
    other.sync.turn(true);
    other.until_liked(&["3", "4"]);

    // Without a device there is nothing to be on for.
    one.sync.unpair(&other.id());
    for test in [&one, &other] {
        test.until(|state| !state.on && state.devices.is_empty());
    }
    assert_eq!(ids(&one.library, List::LikedSongs), ["3", "4"]);
    assert_eq!(ids(&other.library, List::LikedSongs), ["3", "4"]);
}

#[test]
fn either_side_can_decline() {
    let (one, other) = (Test::new("One"), Test::new("Other"));
    meet(&one.nearby, &other.nearby);
    one.ask(&other);
    one.sync.agree();
    other.sync.add(false);
    one.step(|step| *step == Step::Failed);
    assert!(
        other
            .until(|state| state.pairing.is_none())
            .devices
            .is_empty()
    );

    // Whoever is adding a device can take that back.
    one.sync.add(false);
    one.until(|state| !state.adding && state.pairing.is_none());
    one.ask(&other);
    one.sync.add(false);
    other.until(|state| state.pairing.is_none());
    let state = one.until(|state| !state.adding);
    assert!(!state.on && state.devices.is_empty());
}

#[test]
fn a_device_that_comes_back_gets_what_it_has_missed() {
    let (one, other) = (Test::new("One"), Test::new("Other"));
    one.pair_with(&other);
    other.nearby.hide();
    one.library.put(List::LikedSongs, &songs(&["1"]));
    other.library.put(List::LikedSongs, &songs(&["2"]));
    one.until(|state| state.devices[0].link == Link::Away);
    other.nearby.show().unwrap();
    meet(&other.nearby, &one.nearby);
    one.until_liked(&["1", "2"]);
    other.until_liked(&["1", "2"]);
}

#[test]
fn another_version_is_told_of() {
    let (one, other) = (Test::new("One"), Test::new("Other"));
    meet(&one.nearby, &other.nearby);
    one.sync.turn(true);
    one.until(|state| !state.around.is_empty());
    one.sync.pair(&other.id());
    one.step(|step| matches!(step, Step::Compare(_)));
    let line = other.nearby.line(&one.id(), |_| {});
    // It says something that this one can't know.
    _ = line.send(r#"{"version":2,"word":{"say":"dance"}}"#.into());
    assert_eq!(
        one.step(|it| matches!(it, Step::Old { .. })),
        Step::Old { here: true }
    );
}

#[test]
fn nobody_else_gets_or_changes_anything() {
    let (one, other) = (Test::new("One"), Test::new("Other"));
    let stranger = Test::new("Stranger");
    one.library.put(List::LikedSongs, &songs(&["1"]));
    one.pair_with(&other);
    // As if it had been paired, but only as it sees that
    stranger.library.put(List::LikedSongs, &songs(&["9"]));
    stranger.library.pair(&one.id(), "One", Kind::Computer);
    stranger.nearby.hide();
    stranger.nearby.show().unwrap();
    stranger.until(|state| !state.devices.is_empty());
    meet(&stranger.nearby, &one.nearby);
    let page = stranger.library.changes_for(&one.id(), None, 0).unwrap();
    let line = stranger.nearby.line(&one.id(), |_| {});
    for word in [
        Word::Changes(page),
        Word::Ask {
            library: None,
            after: 0,
            back: true,
        },
        Word::Agree,
    ] {
        let word = Some(serde_json::to_value(word).unwrap());
        let version = VERSION;
        _ = line.send(serde_json::to_string(&Envelope { version, word }).unwrap());
    }
    // It is told that it isn't paired.
    stranger.until(|state| state.devices.is_empty());
    assert_eq!(ids(&one.library, List::LikedSongs), ["1"]);
    assert_eq!(ids(&stranger.library, List::LikedSongs), ["9"]);
    assert_eq!(one.sync.state().1.devices.len(), 1);
}
