//! Files that come from another device.

use std::{
    fs::{File, FileTimes},
    io::{self, BufWriter, ErrorKind, Write},
    sync::{Arc, Mutex, PoisonError, atomic::Ordering},
    time::{Duration, SystemTime},
};

use bytes::Bytes;
use localsend::{http::server::common::save::FileUploadTarget, model::transfer::FileDto};
use sha2::{Digest, Sha256};
use tokio::{
    sync::{mpsc, oneshot},
    time::{sleep, timeout},
};

use super::{
    End, Failure, Fate,
    engine::{Engine, Moving},
    names,
};

/// How long nothing may come of a file before its sender is taken for gone
const STALLED: Duration = Duration::from_secs(30);
/// How long no file may come before it is looked whether the sender is still there
const QUIET: Duration = Duration::from_secs(10);
/// How many times in a row the sender may not answer, and how many it may do so without sending
/// anything
const UNANSWERED: u32 = 2;
const IDLE: u32 = 18;
/// How much is written at once
const PIECE: usize = 512 * 1024;

/// The files of an offer that was accepted.
pub struct Receiving {
    engine: Arc<Engine>,
    moving: Arc<Moving>,
    queue: tokio::sync::Mutex<mpsc::UnboundedReceiver<Arriving>>,
}

impl Receiving {
    pub(super) fn new(
        engine: Arc<Engine>,
        moving: Arc<Moving>,
        queue: mpsc::UnboundedReceiver<Arriving>,
    ) -> Self {
        Self {
            engine,
            moving,
            queue: queue.into(),
        }
    }

    /// The [transfer](super::Transfer) this is.
    pub fn id(&self) -> u64 {
        self.moving.id
    }

    /// Waits for the next file, and gives `None` once the transfer has ended. There can be several
    /// on their way at the same time, so this has to be asked for the next one meanwhile.
    pub fn next(&self) -> Option<Arriving> {
        self.engine.runtime.block_on(self.coming())
    }

    async fn coming(&self) -> Option<Arriving> {
        let mut queue = self.queue.lock().await;
        let (mut unanswered, mut idle) = (0, 0);
        loop {
            tokio::select! {
                biased;
                () = self.moving.ended.cancelled() => return None,
                arriving = queue.recv() => return arriving,
                () = sleep(QUIET) => {}
            }
            if self.moving.busy.load(Ordering::Relaxed) > 0 {
                (unanswered, idle) = (0, 0);
                continue;
            }
            // The one who sends would only tell if it was still there.
            let remote = self.moving.remote.get()?;
            unanswered = match self.engine.answers(remote).await {
                true => 0,
                false => unanswered + 1,
            };
            idle += 1;
            if unanswered >= UNANSWERED || idle >= IDLE {
                self.engine.end(self.moving.id, End::Lost);
                return None;
            }
        }
    }
}

impl Drop for Receiving {
    fn drop(&mut self) {
        // Nobody takes the files anymore.
        self.engine.end(self.moving.id, End::StoppedHere);
    }
}

/// A file that has begun to come. The other side waits until it is [written](Self::write) and then
/// [ended](Self::end).
pub struct Arriving {
    engine: Arc<Engine>,
    moving: Arc<Moving>,
    /// Its place in the transfer
    index: usize,
    /// What it can be called here
    name: String,
    size: u64,
    modified: Option<SystemTime>,
    /// What its bytes have to add up to, if the sender says so
    hash: Option<String>,
    inner: Mutex<Inner>,
}

struct Inner {
    target: Option<oneshot::Sender<FileUploadTarget>>,
    /// Tells the sender what became of it
    verdict: Option<oneshot::Sender<Result<(), String>>>,
    ended: bool,
}

/// Whether there is no room left where something was to be written.
fn is_full(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded | ErrorKind::FileTooLarge
    )
}

/// Why a file that couldn't be written didn't arrive.
fn failure(error: &io::Error) -> Failure {
    match error.kind() {
        ErrorKind::UnexpectedEof | ErrorKind::InvalidData | ErrorKind::ConnectionAborted => {
            Failure::Damaged
        }
        _ => Failure::Unsaved,
    }
}

impl Arriving {
    pub(super) fn new(
        engine: Arc<Engine>,
        moving: Arc<Moving>,
        file: FileDto,
        target: oneshot::Sender<FileUploadTarget>,
    ) -> Self {
        moving.busy.fetch_add(1, Ordering::Relaxed);
        Self {
            index: moving.places.get(&file.id).copied().unwrap_or(usize::MAX),
            engine,
            moving,
            name: names::file_path(&file.file_name),
            size: file.size,
            modified: file.metadata.and_then(|metadata| metadata.modified_time()),
            hash: file.sha256,
            inner: Mutex::new(Inner {
                target: Some(target),
                verdict: None,
                ended: false,
            }),
        }
    }

    /// Its place among the files of the transfer.
    pub fn index(&self) -> usize {
        self.index
    }

    /// What it can be called here, with `/` between the folders it is in, if it is a part of one.
    /// There may be a file of that name already.
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn size(&self) -> u64 {
        self.size
    }

    /// Writes all of it into `file`, which is empty. If this fails, what is there of it is of no
    /// use.
    pub fn write(&self, file: File) -> io::Result<()> {
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        let target = inner.target.take();
        let target = target.ok_or_else(|| io::Error::other("it was written before"))?;
        let (sender, pieces) = mpsc::channel(16);
        let (verdict, result) = oneshot::channel();
        inner.verdict = Some(verdict);
        self.engine
            .board
            .file(self.moving.id, self.index, |file| file.fate = Fate::Moving);
        let stream = FileUploadTarget::Stream {
            binary_tx: sender,
            result_rx: result,
        };
        if target.send(stream).is_err() {
            self.moving.cut.store(true, Ordering::Relaxed);
            return Err(ErrorKind::ConnectionAborted.into());
        }
        self.engine.runtime.block_on(self.pour(pieces, &file))?;
        if let Some(modified) = self.modified {
            // Not every place keeps it.
            _ = file.set_times(FileTimes::new().set_modified(modified));
        }
        Ok(())
    }

    /// Writes what comes as `pieces` into `file`.
    async fn pour(&self, mut pieces: mpsc::Receiver<Bytes>, file: &File) -> io::Result<()> {
        let mut file = BufWriter::with_capacity(PIECE, file);
        let mut hasher = self.hash.as_ref().map(|_| Sha256::new());
        let mut written = 0;
        loop {
            let piece = tokio::select! {
                biased;
                () = self.moving.ended.cancelled() => {
                    return Err(ErrorKind::Interrupted.into());
                }
                piece = timeout(STALLED, pieces.recv()) => piece,
            };
            let Ok(piece) = piece else {
                self.engine.end(self.moving.id, End::Lost);
                return Err(ErrorKind::TimedOut.into());
            };
            let Some(piece) = piece else {
                break;
            };
            if written + piece.len() as u64 > self.size {
                let more = "it is larger than it was said to be";
                return Err(io::Error::new(ErrorKind::InvalidData, more));
            }
            // This thread has nothing else to do, so it may wait for the disk.
            file.write_all(&piece)?;
            if let Some(hasher) = &mut hasher {
                hasher.update(&piece);
            }
            written += piece.len() as u64;
            let moving = &self.moving;
            self.engine.moved(moving, self.index, piece.len() as u64);
        }
        file.flush()?;
        if written < self.size {
            self.moving.cut.store(true, Ordering::Relaxed);
            return Err(ErrorKind::UnexpectedEof.into());
        }
        if let (Some(hasher), Some(hash)) = (hasher, &self.hash) {
            let is = hasher.finalize();
            let is: String = is.iter().map(|byte| format!("{byte:02x}")).collect();
            if !is.eq_ignore_ascii_case(hash) {
                let other = "it isn't what was sent";
                return Err(io::Error::new(ErrorKind::InvalidData, other));
            }
        }
        Ok(())
    }

    /// Tells the other side whether the file is where it belongs now. Without room for it, there is
    /// none for the others either, and the transfer ends.
    pub fn end(&self, saved: io::Result<()>) {
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        if std::mem::replace(&mut inner.ended, true) {
            return;
        }
        self.moving.busy.fetch_sub(1, Ordering::Relaxed);
        self.engine
            .board
            .file(self.moving.id, self.index, |file| match &saved {
                Ok(()) => file.fate = Fate::Arrived,
                // Why the transfer ended is why this did.
                Err(_) if !file.is_ahead() => {}
                Err(error) => file.fate = Fate::Failed(failure(error)),
            });
        let full = saved.as_ref().is_err_and(is_full);
        if let Err(error) = &saved {
            log::warn!("a file didn't arrive: {error}");
        }
        if full {
            self.engine.end(self.moving.id, End::Full);
        }
        inner.target = None;
        if let Some(verdict) = inner.verdict.take() {
            _ = verdict.send(saved.map_err(|error| error.to_string()));
        }
    }
}

impl Drop for Arriving {
    fn drop(&mut self) {
        self.end(Err(io::Error::other("nobody took it")));
    }
}
