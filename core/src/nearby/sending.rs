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
    Device, End, Outgoing, Stage, Transfer,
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
    files: Vec<Outgoing>,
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
            name: files
                .first()
                .map_or_else(String::new, |file| file.name.clone()),
            files: files.len(),
            arrived: 0,
            failed: 0,
            size: files.iter().map(|file| file.size).sum(),
            moved: 0,
            speed: 0,
        };
        self.begin(moving.clone(), transfer);
        Some(Sending {
            engine: self,
            moving,
            device,
            files,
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
    Failed,
    /// Nothing more can be sent.
    Over(End),
}

impl Sending {
    /// The [transfer](Transfer) this is.
    pub fn id(&self) -> u64 {
        self.moving.id
    }

    /// Waits for the other side to say which of the files it wants, by their places in what was
    /// offered. Each has to be [sent](Self::send) then. There are none if it doesn't want them or
    /// can't be reached, which is what the transfer ends with.
    pub fn answer(&self) -> Vec<usize> {
        self.engine.runtime.block_on(self.ask())
    }

    async fn ask(&self) -> Vec<usize> {
        let ids: Vec<String> = self
            .files
            .iter()
            .map(|_| Uuid::new_v4().to_string())
            .collect();
        let offered = ids.iter().zip(&self.files).map(|(id, file)| {
            let file = FileDto {
                id: id.clone(),
                file_name: file.name.clone(),
                size: file.size,
                file_type: names::media_type(&file.name).to_owned(),
                sha256: None,
                preview: None,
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
            .enumerate()
            .filter_map(|(index, id)| {
                let token = tokens.remove(&id)?;
                Some((index, Wanted { id, token }))
            })
            .collect();
        let mut indices: Vec<usize> = wanted.keys().copied().collect();
        indices.sort_unstable();
        let size = indices.iter().map(|index| self.files[*index].size).sum();
        self.engine.board.transfer(self.moving.id, |transfer| {
            if !transfer.has_ended() {
                transfer.stage = Stage::Moving;
                transfer.files = indices.len();
                transfer.size = size;
            }
        });
        _ = self.wanted.set(wanted);
        if indices.is_empty() {
            self.engine.end(self.moving.id, End::Refused);
        }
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
                    let answer = answer.response.ok_or(End::Refused)?;
                    return Ok((channel.clone(), answer.session_id, answer.files));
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
    /// in sending the next one. If there is no such file anymore, the other side is told so.
    pub fn send(&self, index: usize, file: io::Result<File>) -> bool {
        let wanted = self.wanted.get().and_then(|wanted| wanted.get(&index));
        let (Some(wanted), Some(remote)) = (wanted, self.moving.remote.get()) else {
            return true;
        };
        if self.moving.ended.is_cancelled() {
            return false;
        }
        let outgoing = &self.files[index];
        let moved = self.engine.board.transfer(self.moving.id, |transfer| {
            transfer.name.clone_from(&outgoing.name);
            transfer.moved
        });
        self.moving.busy.fetch_add(1, Ordering::Relaxed);
        let outcome = self
            .engine
            .runtime
            .block_on(self.upload(wanted, remote, outgoing, file));
        self.moving.busy.fetch_sub(1, Ordering::Relaxed);

        let is_last = self.engine.board.transfer(self.moving.id, |transfer| {
            if transfer.has_ended() {
                return false;
            }
            match outcome {
                Outcome::Arrived => transfer.arrived += 1,
                Outcome::Failed => transfer.failed += 1,
                Outcome::Over(_) => return false,
            }
            transfer.moved = moved.unwrap_or_default() + outgoing.size;
            transfer.arrived + transfer.failed >= transfer.files
        });
        if let Outcome::Over(end) = outcome {
            self.engine.end(self.moving.id, end);
        } else if is_last == Some(true) {
            self.engine.end(self.moving.id, End::Done);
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
        wanted: &Wanted,
        remote: &Remote,
        outgoing: &Outgoing,
        file: io::Result<File>,
    ) -> Outcome {
        let file = match file {
            Ok(file) => file,
            Err(error) => return self.leave_out(wanted, remote, &error).await,
        };
        let (sender, pieces) = mpsc::channel(WAITING);
        let body = Body::wrap_stream(ReceiverStream::new(pieces));
        let mut request = self.put(wanted, remote, body);
        let read = self.pour(file, outgoing.size, sender).await;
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
                    true => Outcome::Failed,
                    false => Outcome::Over(End::Lost),
                }
            }
            Err(_) => Outcome::Failed,
        }
    }

    /// Lets the other side know that `wanted` isn't coming, because of `error`, instead of having it
    /// wait. There is no word for that, but a file that is shorter than it should be fails there. If
    /// a part of it has come before, it has failed already.
    async fn leave_out(&self, wanted: &Wanted, remote: &Remote, error: &io::Error) -> Outcome {
        log::warn!("a file couldn't be read: {error}");
        _ = timeout(STALLED, self.put(wanted, remote, Body::from(""))).await;
        Outcome::Failed
    }

    /// Reads `size` bytes of `file` into `pieces`, for as long as somebody takes them.
    async fn pour(
        &self,
        file: File,
        size: u64,
        pieces: mpsc::Sender<io::Result<Bytes>>,
    ) -> io::Result<()> {
        let mut left = size;
        while left > 0 {
            let mut piece = Vec::with_capacity(PIECE);
            // This thread has nothing else to do, so it may wait for the disk.
            let read = (&file).take(left.min(PIECE as u64)).read_to_end(&mut piece);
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
                    self.engine.moved(&self.moving, length);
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
        // Whatever hasn't been sent isn't going to be.
        self.engine.end(self.moving.id, End::StoppedHere);
    }
}
