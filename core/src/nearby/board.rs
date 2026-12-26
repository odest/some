//! What there is to show, for the app to wait for.

use std::{
    sync::{Condvar, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use super::{Part, State, Transfer};

/// How often what has moved is shown. More often only costs drawing.
const PACE: Duration = Duration::from_millis(100);
/// Over how long a speed is measured
const MEASURED: Duration = Duration::from_millis(500);
/// How much the last speed counts for the one that is shown, which would jump about otherwise
const NEWEST: f64 = 0.3;

#[derive(Default)]
struct Inner {
    /// How many times the state has changed
    count: u64,
    state: State,
    closed: bool,
    /// When something that has moved was last shown
    shown: Option<Instant>,
}

#[derive(Default)]
pub struct Board {
    inner: Mutex<Inner>,
    changed: Condvar,
}

/// Measures how fast a transfer is.
pub struct Meter {
    since: Instant,
    /// How much has moved since then
    moved: u64,
}

impl Default for Meter {
    fn default() -> Self {
        Self {
            since: Instant::now(),
            moved: 0,
        }
    }
}

impl Meter {
    /// Writes into `transfer`, of which `bytes` more have moved, how fast it is by now.
    fn measure(&mut self, transfer: &mut Transfer, bytes: u64) {
        self.moved += bytes;
        let took = self.since.elapsed();
        if took < MEASURED {
            return;
        }
        let speed = self.moved as f64 / took.as_secs_f64();
        transfer.speed = match transfer.speed {
            0 => speed as u64,
            before => (before as f64 * (1. - NEWEST) + speed * NEWEST) as u64,
        };
        *self = Self::default();
    }
}

impl Board {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn now(&self) -> (u64, State) {
        let inner = self.lock();
        (inner.count, inner.state.clone())
    }

    /// Something about the state as it is.
    pub fn read<T>(&self, read: impl FnOnce(&State) -> T) -> T {
        read(&self.lock().state)
    }

    pub fn after(&self, seen: u64) -> Option<(u64, State)> {
        let same = |inner: &mut Inner| inner.count == seen && !inner.closed;
        let inner = self.changed.wait_while(self.lock(), same);
        let inner = inner.unwrap_or_else(PoisonError::into_inner);
        (!inner.closed).then(|| (inner.count, inner.state.clone()))
    }

    /// Changes the state, and tells whoever waits if it is another one after that.
    pub fn change<T>(&self, change: impl FnOnce(&mut State) -> T) -> T {
        let mut inner = self.lock();
        let before = inner.state.clone();
        let answer = change(&mut inner.state);
        if inner.state != before {
            inner.count += 1;
            self.changed.notify_all();
        }
        answer
    }

    /// Changes the transfer `id`, if there is one. This isn't compared with what was there: a
    /// transfer can have so many files that doing it for each of them would take longer than they do.
    pub fn transfer<T>(&self, id: u64, change: impl FnOnce(&mut Transfer) -> T) -> Option<T> {
        let mut inner = self.lock();
        let mut transfers = inner.state.transfers.iter_mut();
        let answer = change(transfers.find(|transfer| transfer.id == id)?);
        inner.count += 1;
        self.changed.notify_all();
        Some(answer)
    }

    /// Changes the file at `index` of the transfer `id`, if there is one.
    pub fn file<T>(&self, id: u64, index: usize, change: impl FnOnce(&mut Part) -> T) -> Option<T> {
        self.transfer(id, |transfer| transfer.files.get_mut(index).map(change))?
    }

    /// Adds `bytes` to what has moved of the file at `index` of the transfer `id`. It is shown at some
    /// later time if it was only just shown how much that is.
    pub fn moved(&self, id: u64, index: usize, bytes: u64, meter: &mut Meter) {
        let mut inner = self.lock();
        let mut transfers = inner.state.transfers.iter_mut();
        let Some(transfer) = transfers.find(|transfer| transfer.id == id) else {
            return;
        };
        if let Some(file) = transfer.files.get_mut(index) {
            file.moved += bytes;
        }
        meter.measure(transfer, bytes);
        if inner.shown.is_none_or(|shown| shown.elapsed() >= PACE) {
            inner.shown = Some(Instant::now());
            inner.count += 1;
            self.changed.notify_all();
        }
    }

    pub fn close(&self) {
        self.lock().closed = true;
        self.changed.notify_all();
    }
}
