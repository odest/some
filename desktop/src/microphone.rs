//! The sound of the room, through the computer's microphone.

use std::{ptr, slice, thread, time::Duration};

use some_core::recognition::{Listening, SAMPLE_RATE};
use windows::{
    Win32::{
        Foundation::{E_ACCESSDENIED, ERROR_NOT_FOUND},
        Media::Audio::{
            AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
            AUDCLNT_STREAMOPTIONS_RAW, AudioClientProperties, IAudioCaptureClient, IAudioClient2,
            IMMDeviceEnumerator, MMDeviceEnumerator, WAVE_FORMAT_PCM, WAVEFORMATEX, eCapture,
            eConsole,
        },
        System::Com::{CLSCTX_ALL, CoCreateInstance},
    },
    core::{Error, Result},
};

use crate::shell::Shell;

/// How often what was recorded is taken over
const PAUSE: Duration = Duration::from_millis(50);
/// How much Windows keeps until then, in units of 100 ns: a second, so that a busy moment loses none
const KEPT: i64 = 10_000_000;

/// Why the room can't be heard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// There is no microphone
    Missing,
    /// Windows' settings keep desktop apps from using it
    Forbidden,
    /// Such as while another app has it for itself
    Other,
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        log::warn!("couldn't use the microphone: {error}");
        match error.code() {
            code if code == ERROR_NOT_FOUND.to_hresult() => Self::Missing,
            E_ACCESSDENIED => Self::Forbidden,
            _ => Self::Other,
        }
    }
}

/// Records for `listening` until it has heard enough.
pub fn record(listening: &Listening) -> std::result::Result<(), Failure> {
    Ok(listen(|samples| listening.hear(samples))?)
}

/// Gives `hear` what is recorded, again and again until it says that it was enough.
fn listen(mut hear: impl FnMut(&[i16]) -> bool) -> Result<()> {
    let _shell = Shell::enter();
    let bytes = size_of::<i16>() as u16;
    let format = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: 1,
        nSamplesPerSec: SAMPLE_RATE,
        nAvgBytesPerSec: SAMPLE_RATE * u32::from(bytes),
        nBlockAlign: bytes,
        wBitsPerSample: bytes * 8,
        cbSize: 0,
    };
    // For calls, what isn't a voice is taken out of the sound, and music with it: often nothing at all
    // is left of a song.
    let unprocessed = AudioClientProperties {
        cbSize: size_of::<AudioClientProperties>() as u32,
        Options: AUDCLNT_STREAMOPTIONS_RAW,
        ..Default::default()
    };
    // Windows makes that format of whatever the microphone gives.
    let flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
    // SAFETY: Windows' own objects, used on the thread they were made on. What they are told
    // about the sound outlives the calls it is for.
    let (client, capture) = unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = devices.GetDefaultAudioEndpoint(eCapture, eConsole)?;
        let client: IAudioClient2 = device.Activate(CLSCTX_ALL, None)?;
        if let Err(error) = client.SetClientProperties(&unprocessed) {
            log::info!("the microphone's sound comes as it is made for calls: {error}");
        }
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, KEPT, 0, &format, None)?;
        let capture: IAudioCaptureClient = client.GetService()?;
        client.Start()?;
        (client, capture)
    };
    let mut samples = Vec::new();
    while hear(&samples) {
        thread::sleep(PAUSE);
        samples.clear();
        // SAFETY: a packet has as many samples as it says, and is only read until it is given back.
        unsafe {
            while capture.GetNextPacketSize()? > 0 {
                let (mut data, mut count, mut flags) = (ptr::null_mut(), 0, 0);
                capture.GetBuffer(&mut data, &mut count, &mut flags, None, None)?;
                if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
                    samples.resize(samples.len() + count as usize, 0);
                } else {
                    samples.extend_from_slice(slice::from_raw_parts(data.cast(), count as usize));
                }
                capture.ReleaseBuffer(count)?;
            }
        }
    }
    // SAFETY: as above. Letting go of it stops it too, so nothing is lost if this fails.
    _ = unsafe { client.Stop() };
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    #[test]
    fn a_failure_says_what_to_do() {
        let failure = |code| Failure::from(Error::from(code));
        assert_eq!(failure(ERROR_NOT_FOUND.to_hresult()), Failure::Missing);
        assert_eq!(failure(E_ACCESSDENIED), Failure::Forbidden);
        let taken = windows::Win32::Media::Audio::AUDCLNT_E_DEVICE_IN_USE;
        assert_eq!(failure(taken), Failure::Other);
    }

    #[test]
    #[ignore = "listens to the room for a second"]
    fn a_second_of_the_room_takes_a_second() {
        let mut heard = 0;
        let start = std::time::Instant::now();
        listen(|samples| {
            heard += samples.len();
            heard < SAMPLE_RATE as usize
        })
        .unwrap();
        let took = start.elapsed().as_secs_f32();
        assert!((0.8..2.).contains(&took), "{took} s");
    }
}
