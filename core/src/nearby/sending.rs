//! Files that go to another device.

use std::{
    collections::HashMap,
    fs::File,
    io::{self, ErrorKind, Read},
    sync::{Arc, OnceLock, atomic::Ordering},
    time::{Duration, SystemTime},
};

use bytes::Bytes;
use localsend::{
    discovery::HttpChannel,
    http::{StatusCodeError, client::ClientError, dto_v2::PrepareUploadRequestDtoV2},
    model::transfer::{FileDto, FileMetadata},
    reqwest::Body,
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use tokio::{sync::mpsc, task::JoinHandle, time::timeout};
use tokio_stream::wrappers::ReceiverStream;
use uuid::Uuid;

use super::{
    Device, End, Failure, Fate, Outgoing, Part, Stage, Transfer,
    engine::{Engine, Moving, Remote, pinned},
    names,
};

/// How long nothing may go before the other side is taken for gone
const STALLED: Duration = Duration::from_secs(30);
/// How long the other side may take to put away a file it has all of
const PUT_AWAY: Duration = Duration::from_secs(300);
/// How long the word that the other side has stopped may take to come
const WORD: Duration = Duration::from_secs(1);
/// How much is read at once, and how many of these wait to be sent
const PIECE: usize = 256 * 1024;
const WAITING: usize = 4;

/// Files that were offered to another device.
pub struct Sending {
    engine: Arc<Engine>,
    moving: Arc<Moving>,
    device: Device,
    files: Arc<[Outgoing]>,
    /// The places of those the other side is asked about: all of them, or one that is sent again
    asked: Vec<usize>,
    /// Where the other side was seen, what works best first
    channels: Vec<HttpChannel>,
    /// What the other side wants of each file it takes, by the file's place among [`Self::files`]
    wanted: OnceLock<HashMap<usize, Wanted>>,
}

#[derive(Clone)]
struct Wanted {
    id: String,
    token: String,
}

impl Engine {
    pub(super) async fn offer_to(
        self: Arc<Self>,
        id: &str,
        files: Vec<Outgoing>,
    ) -> Option<Sending> {
        let (device, channels) = self.found(id).await?;
        let moving = Moving::sending(self.new_id());
        let transfer = Transfer {
            id: moving.id,
            device: device.clone(),
            sending: true,
            stage: Stage::Asking,
            files: files
                .iter()
                .map(|file| Part::new(&file.name, file.size))
                .collect(),
            speed: 0,
        };
        self.begin(moving.clone(), transfer);
        Some(Sending {
            engine: self,
            moving,
            device,
            asked: (0..files.len()).collect(),
            files: files.into(),
            channels,
            wanted: OnceLock::new(),
        })
    }
}

/// When a file was changed, as the protocol says it.
fn metadata(modified: SystemTime) -> Option<FileMetadata> {
    let modified = OffsetDateTime::from(modified).format(&Rfc3339).ok()?;
    Some(FileMetadata {
        modified: Some(modified),
        accessed: None,
    })
}

type Answer = Result<(), ClientError>;

/// What became of a file that was sent.
enum Outcome {
    Arrived,
    Failed(Failure),
    /// Nothing more can be sent.
    Over(End),
}

impl Sending {
    /// The [transfer](Transfer) this is.
    pub fn id(&self) -> u64 {
        self.moving.id
    }

    /// Offers the file at `index`, which didn't arrive, once more after the transfer has ended. That
    /// goes on with it then, through what this gives in place of `self`. The other side is asked
    /// again: what it had agreed to is over.
    pub fn again(&self, index: usize) -> Option<Self> {
        let is_free = self.engine.board.transfer(self.id(), |transfer| {
            let has_ended = transfer.has_ended();
            let file = transfer.files.get_mut(index)?;
            if !has_ended || !matches!(file.fate, Fate::Failed(_)) {
                return None;
            }
            file.fate = Fate::Waiting;
            file.moved = 0;
            transfer.stage = Stage::Asking;
            Some(())
        });
        is_free??;
        let moving = Moving::sending(self.id());
        self.engine.go_on(moving.clone());
        let found = self.engine.found(&self.device.id);
        let found = self.engine.runtime.block_on(found);
        Some(Self {
            engine: self.engine.clone(),
            moving,
            device: self.device.clone(),
            files: self.files.clone(),
            asked: vec![index],
            channels: found.map_or_else(|| self.channels.clone(), |(_, channels)| channels),
            wanted: OnceLock::new(),
        })
    }

    /// Waits for the other side to say which of the files it wants, by their places in what was
    /// offered. Each has to be [sent](Self::send) then. There are none if it doesn't want them or
    /// can't be reached, which is what the transfer ends with.
    pub fn answer(&self) -> Vec<usize> {
        self.engine.runtime.block_on(self.ask())
    }

    async fn ask(&self) -> Vec<usize> {
        let ids: Vec<(usize, String)> = self
            .asked
            .iter()
            .map(|index| (*index, Uuid::new_v4().to_string()))
            .collect();
        let offered = ids.iter().map(|(index, id)| {
            let file = &self.files[*index];
            let file = FileDto {
                id: id.clone(),
                file_name: file.name.clone(),
                size: file.size,
                file_type: names::media_type(&file.name).to_owned(),
                sha256: None,
                preview: file.text.clone(),
                metadata: file.modified.and_then(metadata),
            };
            (id.clone(), file)
        });
        let request = PrepareUploadRequestDtoV2 {
            info: self.engine.about(self.engine.port().await),
            files: offered.collect(),
        };
        let (channel, session, mut tokens) = match self.agreed(request).await {
            Ok(agreed) => agreed,
            Err(end) => {
                self.engine.end(self.moving.id, end);
                return Vec::new();
            }
        };
        _ = self.moving.remote.set(Remote {
            session,
            id: self.device.id.clone(),
            channel,
            hosts: self
                .channels
                .iter()
                .map(|channel| channel.host.clone())
                .collect(),
        });
        let wanted: HashMap<usize, Wanted> = ids
            .into_iter()
            .filter_map(|(index, id)| {
                let token = tokens.remove(&id)?;
                Some((index, Wanted { id, token }))
            })
            .collect();
        let mut indices: Vec<usize> = wanted.keys().copied().collect();
        indices.sort_unstable();
        if indices.is_empty() {
            let only = self.asked.first().filter(|_| self.asked.len() == 1);
            let text = only.filter(|index| self.files[**index].text.is_some());
            let end = match text {
                // It has read it in the offer.
                Some(index) => {
                    self.engine.board.file(self.moving.id, *index, |file| {
                        file.fate = Fate::Arrived;
                        file.moved = file.size;
                    });
                    End::Done
                }
                None => End::Refused,
            };
            self.engine.end(self.moving.id, end);
            return indices;
        }
        self.engine.board.transfer(self.moving.id, |transfer| {
            if transfer.has_ended() {
                return;
            }
            transfer.stage = Stage::Moving;
            for index in &self.asked {
                if !wanted.contains_key(index) {
                    transfer.files[*index].fate = Fate::Unwanted;
                }
            }
        });
        _ = self.wanted.set(wanted);
        indices
    }

    /// Asks the other side at one address after the other until it is reached. Gives the one it was
    /// reached at, what it calls the transfer, and its word for each file it wants.
    async fn agreed(
        &self,
        request: PrepareUploadRequestDtoV2,
    ) -> Result<(HttpChannel, String, HashMap<String, String>), End> {
        for channel in &self.channels {
            let HttpChannel {
                host,
                port,
                protocol,
            } = channel;
            let id = &self.device.id;
            let answer = match self.engine.client(pinned(id, *protocol), None) {
                Ok(client) => {
                    let (request, ended) = (request.clone(), self.moving.ended.clone());
                    let answer =
                        client.prepare_upload(*protocol, host, *port, None, request, None, ended);
                    answer.await
                }
                Err(error) => Err(error),
            };
            match answer {
                Ok(answer) => {
                    self.engine.tried(id, channel, Ok(())).await;
                    // Without one it wants no file.
                    let (session, files) = answer
                        .response
                        .map_or_else(Default::default, |answer| (answer.session_id, answer.files));
                    return Ok((channel.clone(), session, files));
                }
                Err(ClientError::Cancelled) => return Err(End::StoppedHere),
                Err(ClientError::StatusCode(StatusCodeError { status, .. })) => {
                    return Err(match status {
                        401 | 429 => End::Locked,
                        409 => End::Busy,
                        403 => End::Refused,
                        _ => End::Unreachable,
                    });
                }
                Err(error) => {
                    log::info!("a device can't be reached: {error}");
                    self.engine.tried(id, channel, Err(error.to_string())).await;
                }
            }
        }
        Err(End::Unreachable)
    }

    /// Sends the one at `index` of the files, read from `file`, and says whether there is any use
    /// in sending the next one. If there is no such file anymore, the other side is told so. A text
    /// is sent whatever `file` is.
    pub fn send(&self, index: usize, file: io::Result<File>) -> bool {
        let wanted = self.wanted.get().and_then(|wanted| wanted.get(&index));
        let (Some(wanted), Some(remote)) = (wanted, self.moving.remote.get()) else {
            return true;
        };
        if self.moving.ended.is_cancelled() {
            return false;
        }
        let outgoing = &self.files[index];
        let id = self.moving.id;
        self.engine
            .board
            .file(id, index, |file| file.fate = Fate::Moving);
        self.moving.busy.fetch_add(1, Ordering::Relaxed);
        let outcome = self
            .engine
            .runtime
            .block_on(self.upload(index, wanted, remote, file));
        self.moving.busy.fetch_sub(1, Ordering::Relaxed);

        let is_last = self.engine.board.transfer(id, |transfer| {
            if transfer.has_ended() {
                return false;
            }
            let file = &mut transfer.files[index];
            match outcome {
                Outcome::Arrived => {
                    file.fate = Fate::Arrived;
                    file.moved = outgoing.size;
                }
                Outcome::Failed(failure) => file.fate = Fate::Failed(failure),
                Outcome::Over(_) => return false,
            }
            !transfer.files.iter().any(Part::is_ahead)
        });
        if let Outcome::Over(end) = outcome {
            self.engine.end(id, end);
        } else if is_last == Some(true) {
            self.engine.end(id, End::Done);
        }
        !self.moving.ended.is_cancelled()
    }

    /// Asks the other side to take `body` as the file `wanted`, on a thread of its own.
    fn put(&self, wanted: &Wanted, remote: &Remote, body: Body) -> JoinHandle<Answer> {
        let (wanted, remote) = (wanted.clone(), remote.clone());
        let (engine, ended) = (self.engine.clone(), self.moving.ended.clone());
        tokio::spawn(async move {
            let client = engine.client(remote.pinned(), None)?;
            let HttpChannel {
                host,
                port,
                protocol,
            } = &remote.channel;
            let (session, id, token) = (&remote.session, &wanted.id, &wanted.token);
            let sent = client.upload(
                *protocol, host, *port, None, session, id, token, body, ended,
            );
            sent.await
        })
    }

    async fn upload(
        &self,
        index: usize,
        wanted: &Wanted,
        remote: &Remote,
        file: io::Result<File>,
    ) -> Outcome {
        let source: Box<dyn Read + Send> = match (&self.files[index].text, file) {
            (Some(text), _) => Box::new(io::Cursor::new(text.clone())),
            (None, Ok(file)) => Box::new(file),
            (None, Err(error)) => return self.leave_out(wanted, remote, &error).await,
        };
        let (sender, pieces) = mpsc::channel(WAITING);
        let body = Body::wrap_stream(ReceiverStream::new(pieces));
        let mut request = self.put(wanted, remote, body);
        let read = self.pour(source, index, sender).await;
        let answer = match &read {
            Err(error) if error.kind() == ErrorKind::TimedOut => None,
            _ => timeout(PUT_AWAY, &mut request).await.ok(),
        };
        let Some(answer) = answer else {
            request.abort();
            return Outcome::Over(End::Lost);
        };
        if let Err(error) = read {
            return self.leave_out(wanted, remote, &error).await;
        }
        match answer {
            Ok(Ok(())) => Outcome::Arrived,
            Ok(Err(ClientError::Cancelled)) => Outcome::Over(End::StoppedHere),
            // The transfer isn't known there anymore.
            Ok(Err(ClientError::StatusCode(StatusCodeError { status: 403, .. }))) => {
                Outcome::Over(End::StoppedThere)
            }
            Ok(Err(error)) => {
                log::info!("a file wasn't taken: {error}");
                // The word that it was stopped comes on another way.
                if timeout(WORD, self.moving.ended.cancelled()).await.is_ok() {
                    return Outcome::Over(End::StoppedThere);
                }
                match self.engine.answers(remote).await {
                    true => Outcome::Failed(Failure::Untaken),
                    false => Outcome::Over(End::Lost),
                }
            }
            Err(_) => Outcome::Failed(Failure::Untaken),
        }
    }

    /// Lets the other side know that `wanted` isn't coming, because of `error`, instead of having it
    /// wait. There is no word for that, but a file that is shorter than it should be fails there. If
    /// a part of it has come before, it has failed already.
    async fn leave_out(&self, wanted: &Wanted, remote: &Remote, error: &io::Error) -> Outcome {
        log::warn!("a file couldn't be read: {error}");
        _ = timeout(STALLED, self.put(wanted, remote, Body::from(""))).await;
        Outcome::Failed(Failure::Unread)
    }

    /// Reads `source`, which is the file at `index`, into `pieces`, for as long as somebody takes
    /// them.
    async fn pour(
        &self,
        mut source: Box<dyn Read + Send>,
        index: usize,
        pieces: mpsc::Sender<io::Result<Bytes>>,
    ) -> io::Result<()> {
        let mut left = self.files[index].size;
        while left > 0 {
            let mut piece = Vec::with_capacity(PIECE);
            // This thread has nothing else to do, so it may wait for the disk.
            let read = source
                .by_ref()
                .take(left.min(PIECE as u64))
                .read_to_end(&mut piece);
            let error = match read {
                Ok(0) => ErrorKind::UnexpectedEof.into(),
                Ok(_) => {
                    let length = piece.len() as u64;
                    match timeout(STALLED, pieces.send(Ok(piece.into()))).await {
                        Ok(Ok(())) => {}
                        // The request has ended, and says why.
                        Ok(Err(_)) => return Ok(()),
                        Err(_) => return Err(ErrorKind::TimedOut.into()),
                    }
                    left -= length;
                    self.engine.moved(&self.moving, index, length);
                    continue;
                }
                Err(error) => error,
            };
            // What has gone so far isn't all of it, which the other side has to know.
            _ = pieces.send(Err(io::Error::from(error.kind()))).await;
            return Err(error);
        }
        Ok(())
    }
}

impl Drop for Sending {
    fn drop(&mut self) {
        // Whatever hasn't been sent isn't going to be. If this has ended, what goes on under its name
        // is a file that is sent again.
        if !self.moving.ended.is_cancelled() {
            self.engine.end(self.moving.id, End::StoppedHere);
        }
    }
}
