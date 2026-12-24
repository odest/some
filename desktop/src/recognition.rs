//! Which song plays in the room: listening to it, asking Shazam, and finding it on YouTube Music.

use std::sync::Arc;

use gpui_kit::*;
use some_core::{
    Error,
    music::{self, Song},
    recognition::{Listening, Recognized},
};

use crate::{
    app::{Dialog, SomeApp},
    feeds::away,
    media::Media,
    microphone::Failure,
    source::{Query, Services},
};

/// How recognizing the song goes.
#[derive(Debug, PartialEq)]
pub enum Recognition {
    Listening,
    /// Enough was heard, and Shazam's last answer isn't there yet
    Identifying,
    Found(Recognized, Match),
    /// Shazam doesn't know it
    Unknown,
    /// The microphone can't be used
    Unheard(Failure),
    /// Shazam couldn't be asked
    Failed,
}

/// The song on YouTube Music, where it can be played and downloaded from.
#[derive(Debug, PartialEq)]
pub enum Match {
    Searching,
    Found(Box<Song>),
    /// It can still be searched for
    Missing,
}

/// The song that is being recognized. The microphone is let go of when this is dropped.
pub struct Recognizing {
    pub state: Recognition,
    listening: Arc<Listening>,
    _tasks: Vec<Task<()>>,
}

impl Recognizing {
    /// As it looks in `state`, with nothing going on.
    #[cfg(feature = "capture")]
    pub fn resting(state: Recognition) -> Self {
        Self {
            state,
            listening: Arc::default(),
            _tasks: Vec::new(),
        }
    }
}

impl Drop for Recognizing {
    fn drop(&mut self) {
        self.listening.stop();
    }
}

/// What to search for to find `song`.
pub fn words(song: &Recognized) -> String {
    format!("{} {}", song.title, song.artist)
}

impl SomeApp {
    /// Listens for a song, from the start if it already does, for as long as its dialog is open.
    pub fn recognize(&mut self, cx: &mut Context<Self>) {
        self.ask(Dialog::Recognition);
        let listening = Arc::new(Listening::new());
        let Services {
            source, microphone, ..
        } = self.services.clone();

        let recording = cx.spawn({
            let listening = listening.clone();
            async move |app, cx| {
                let recorded = away(cx, move || {
                    microphone(&listening).inspect_err(|_| listening.stop())
                });
                let recorded = recorded.await;
                let _ = app.update(cx, |app, cx| match (recorded, app.recognition()) {
                    (Err(failure), _) => app.recognition_is(Recognition::Unheard(failure), cx),
                    (Ok(()), Some(Recognition::Listening)) => {
                        app.recognition_is(Recognition::Identifying, cx)
                    }
                    _ => {}
                });
            }
        });

        let asking = cx.spawn({
            let listening = listening.clone();
            async move |app, cx| {
                let shazam = source.clone();
                let answer = away(cx, move || shazam.recognize(&listening)).await;
                let state = match answer {
                    Ok(Some(song)) => Recognition::Found(song, Match::Searching),
                    Ok(None) => Recognition::Unknown,
                    // The microphone failed, which is said where that is found out.
                    Err(Error::Stopped) => return,
                    Err(error) => {
                        log::warn!("couldn't recognize the song: {error}");
                        Recognition::Failed
                    }
                };
                let query = match &state {
                    Recognition::Found(song, _) => {
                        Some(Query::Music(words(song), music::Search::Songs))
                    }
                    _ => None,
                };
                let _ = app.update(cx, |app, cx| app.recognition_is(state, cx));
                let Some(query) = query else {
                    return;
                };
                let answer = away(cx, move || source.part(&query, None)).await;
                let found = answer
                    .inspect_err(|error| log::warn!("couldn't find the song: {error}"))
                    .ok()
                    .and_then(|part| {
                        // The first one is nearly always it.
                        part.items.into_iter().find_map(|media| match media {
                            Media::Song(song) => Some(song),
                            _ => None,
                        })
                    });
                let _ = app.update(cx, |app, cx| {
                    if let Some(Recognizing {
                        state: Recognition::Found(_, on_music),
                        ..
                    }) = &mut app.recognizing
                    {
                        *on_music =
                            found.map_or(Match::Missing, |song| Match::Found(Box::new(song)));
                        cx.notify();
                    }
                });
            }
        });

        self.recognizing = Some(Recognizing {
            state: Recognition::Listening,
            listening,
            _tasks: vec![recording, asking],
        });
        cx.notify();
    }

    pub fn recognition(&self) -> Option<&Recognition> {
        Some(&self.recognizing.as_ref()?.state)
    }

    fn recognition_is(&mut self, state: Recognition, cx: &mut Context<Self>) {
        if let Some(recognizing) = &mut self.recognizing {
            recognizing.state = state;
            cx.notify();
        }
    }
}
