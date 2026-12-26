//! What one Some says to another, without the user seeing it.
//!
//! It goes as the preview of a file of a kind that only Some knows, in LocalSend's own request for
//! sending files. That takes one connection, and both sides know for sure who the other one is.

use std::{sync::Arc, time::Duration};

use localsend::{
    http::{StatusCodeError, client::ClientError, dto_v2::PrepareUploadRequestDtoV2},
    model::{discovery::ProtocolType, transfer::FileDto},
};
use tokio::{sync::mpsc, time::sleep};
use tokio_util::sync::CancellationToken;

use super::{Device, Nearby, engine::Engine, identity::Identity};

/// The kind of file that words come as
const KIND: &str = "application/x-some-word";
/// How long a word may take, the longest of which are some hundred kilobytes
const PATIENCE: Duration = Duration::from_secs(20);
/// How often a device that has a transfer going on is asked again, and how many times
const AGAIN: Duration = Duration::from_millis(500);
const TIMES: usize = 20;

/// Follows what is there, on the threads of the network, which must not wait for it.
pub trait Listener: Send + Sync {
    /// This device is on the network, or on another one.
    fn shown(&self);
    /// These are the others now.
    fn found(&self, devices: &[Device]);
    /// A device that runs Some has said `text`. Says whether that is any use here.
    fn heard(&self, from: Device, text: String) -> bool;
}

/// Why a word wasn't heard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unheard {
    Gone,
    /// Files are on their way there.
    Busy,
    /// It has no use for it.
    Unwanted,
}

/// What is said with `file`, if it is a word.
pub fn word_of(file: &FileDto) -> Option<&String> {
    file.preview.as_ref().filter(|_| file.file_type == KIND)
}

impl Engine {
    /// Tells the device `id`, which runs Some.
    async fn say(&self, id: &str, text: &str) -> Result<(), Unheard> {
        let file = FileDto {
            id: "word".to_owned(),
            file_name: "word.json".to_owned(),
            size: text.len() as u64,
            file_type: KIND.to_owned(),
            sha256: None,
            preview: Some(text.to_owned()),
            metadata: None,
        };
        let request = PrepareUploadRequestDtoV2 {
            info: self.about(self.port().await),
            files: [(file.id.clone(), file)].into(),
        };
        for time in 0..TIMES {
            if time > 0 {
                sleep(AGAIN).await;
            }
            match self.said(id, &request).await {
                Err(Unheard::Busy) => {}
                answer => return answer,
            }
        }
        Err(Unheard::Busy)
    }

    async fn said(&self, id: &str, request: &PrepareUploadRequestDtoV2) -> Result<(), Unheard> {
        let (_, channels) = self.found(id).await.ok_or(Unheard::Gone)?;
        // Without encryption nobody knows who that is.
        let channels = channels.iter();
        for channel in channels.filter(|channel| channel.protocol == ProtocolType::Https) {
            let answer = match self.client(Some(id), Some(PATIENCE)) {
                Ok(client) => {
                    let (host, port) = (&channel.host, channel.port);
                    let (request, end) = (request.clone(), CancellationToken::new());
                    let https = ProtocolType::Https;
                    let answer = client.prepare_upload(https, host, port, None, request, None, end);
                    answer.await
                }
                Err(error) => Err(error),
            };
            match answer {
                Ok(_) => {
                    self.tried(id, channel, Ok(())).await;
                    return Ok(());
                }
                Err(ClientError::StatusCode(StatusCodeError { status, .. })) => {
                    return Err(match status {
                        409 => Unheard::Busy,
                        _ => Unheard::Unwanted,
                    });
                }
                Err(error) => {
                    log::info!("a device can't be told: {error}");
                    self.tried(id, channel, Err(error.to_string())).await;
                }
            }
        }
        self.list_anew().await;
        Err(Unheard::Gone)
    }
}

impl Nearby {
    /// Has `listener` told from now on. There is only one.
    pub(crate) fn listen(&self, listener: Arc<dyn Listener>) {
        _ = self.engine.listener.set(listener);
    }

    /// What the others know this device by, once it was on the network.
    pub(crate) fn id(&self) -> Option<String> {
        Identity::kept(&self.engine.folder).map(|identity| identity.id)
    }

    /// Whether other devices that run Some are looked for, whoever else [looks](Self::look).
    pub(crate) fn seek(&self, seeking: bool) {
        self.engine
            .looking
            .send_if_modified(|looks| std::mem::replace(&mut looks.seeks, seeking) != seeking);
    }

    /// Says what comes through what this gives to the device `id`, one after the other. `told` is
    /// called with what came of each.
    pub(crate) fn line(
        &self,
        id: &str,
        mut told: impl FnMut(Result<(), Unheard>) + Send + 'static,
    ) -> mpsc::UnboundedSender<String> {
        let (line, mut texts) = mpsc::unbounded_channel::<String>();
        let (engine, id) = (self.engine.clone(), id.to_owned());
        self.engine.runtime.spawn(async move {
            while let Some(text) = texts.recv().await {
                let answer = engine.say(&id, &text).await;
                told(answer);
            }
        });
        line
    }
}
