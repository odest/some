use some_core::recognition;

use crate::{Core, Result};

/// A song as Shazam knows it.
#[derive(uniffi::Record)]
pub struct Recognized {
    pub title: String,
    /// All of its artists, as they are shown
    pub artist: String,
    pub cover: Option<String>,
}

impl From<recognition::Recognized> for Recognized {
    fn from(song: recognition::Recognized) -> Self {
        Self {
            title: song.title,
            artist: song.artist,
            cover: song.cover,
        }
    }
}

/// What is heard of a song. The microphone adds to it while [`Core::recognize`] waits.
#[derive(uniffi::Object)]
pub struct Listening(recognition::Listening);

#[uniffi::export]
impl Listening {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self(recognition::Listening::new())
    }

    /// Adds what was recorded since the last time, and says whether to go on recording. It is of one
    /// channel, with 16,000 samples a second of 16 bits, the lower byte first.
    pub fn hear(&self, sound: Vec<u8>) -> bool {
        let (samples, _) = sound.as_chunks::<2>();
        let samples: Vec<i16> = samples.iter().copied().map(i16::from_le_bytes).collect();
        self.0.hear(&samples)
    }

    /// Ends [`Core::recognize`] with [`CoreException::Stopped`](crate::CoreException::Stopped).
    pub fn stop(&self) {
        self.0.stop();
    }
}

#[uniffi::export]
impl Core {
    /// The song in what is being heard, or null if Shazam doesn't know it. It is asked while there is
    /// still more to hear, and the answer ends the listening.
    pub fn recognize(&self, listening: &Listening) -> Result<Option<Recognized>> {
        let song = self.shazam.recognize(&listening.0)?;
        Ok(song.map(Recognized::from))
    }
}
