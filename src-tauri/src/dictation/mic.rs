//! The microphone: records the default input device in memory, in mono, until it is told to stop.
//! Nothing is written to disk.

use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, StreamConfig};

use crate::error::{AppError, Result};
use crate::messages::ErrorCode;

/// Longest recording kept. The window stops by itself before.
pub const MAX_SECONDS: usize = 120;
/// Time between two measures of the level.
const TICK: Duration = Duration::from_millis(80);

/// A recording, in mono.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Sound {
    pub samples: Vec<f32>,
    pub rate: u32,
}

impl Sound {
    pub fn seconds(&self) -> f32 {
        if self.rate == 0 {
            0.0
        } else {
            self.samples.len() as f32 / self.rate as f32
        }
    }
}

#[derive(Default)]
struct Capture {
    sound: Sound,
    /// Loudest sample since the last measure.
    peak: f32,
    failure: Option<String>,
}

fn lock(m: &Mutex<Capture>) -> MutexGuard<'_, Capture> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Capture {
    /// Adds a block of interleaved samples: the channels are averaged.
    fn push<T: Copy>(&mut self, block: &[T], channels: usize)
    where
        f32: FromSample<T>,
    {
        let room =
            (self.sound.rate as usize * MAX_SECONDS).saturating_sub(self.sound.samples.len());
        for frame in block.chunks(channels.max(1)).take(room) {
            let sum: f32 = frame.iter().map(|s| f32::from_sample_(*s)).sum();
            let value = sum / frame.len() as f32;
            self.peak = self.peak.max(value.abs());
            self.sound.samples.push(value);
        }
    }
}

/// Level shown on the screen, from 0 (silence, -50 dB) to 1 (-6 dB: close to the microphone).
fn shown_level(peak: f32) -> f32 {
    if peak <= 0.0 {
        return 0.0;
    }
    ((20.0 * peak.log10() + 50.0) / 44.0).clamp(0.0, 1.0)
}

/// A recording in progress. The stream lives in its own thread, because it cannot change thread on
/// every system. Dropping it stops the microphone.
pub struct Recorder {
    stop: Option<mpsc::Sender<()>>,
    thread: Option<JoinHandle<()>>,
    capture: Arc<Mutex<Capture>>,
}

impl Recorder {
    /// Opens the default microphone. `on_level(level, seconds)` is called about 12 times a second.
    pub fn start(mut on_level: impl FnMut(f32, f32) + Send + 'static) -> Result<Recorder> {
        allowed()?;
        let capture = Arc::new(Mutex::new(Capture::default()));
        let (stop, stopped) = mpsc::channel::<()>();
        let (ready, started) = mpsc::channel::<Result<()>>();
        let shared = Arc::clone(&capture);
        let thread = std::thread::Builder::new()
            .name("dictation-mic".into())
            .spawn(move || {
                let stream = match open(&shared) {
                    Ok(stream) => stream,
                    Err(e) => {
                        let _ = ready.send(Err(e));
                        return;
                    }
                };
                let _ = ready.send(Ok(()));
                while matches!(stopped.recv_timeout(TICK), Err(RecvTimeoutError::Timeout)) {
                    let (level, seconds) = {
                        let mut c = lock(&shared);
                        let peak = std::mem::take(&mut c.peak);
                        (shown_level(peak), c.sound.seconds())
                    };
                    on_level(level, seconds);
                }
                drop(stream);
            })?;
        let recorder = Recorder {
            stop: Some(stop),
            thread: Some(thread),
            capture,
        };
        started
            .recv()
            .unwrap_or_else(|_| Err(failed("the microphone did not start")))?;
        Ok(recorder)
    }

    fn close(&mut self) {
        self.stop = None;
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            log::warn!("dictation: the microphone thread panicked");
        }
    }

    /// Stops the microphone and gives what it heard. A microphone unplugged half-way keeps what
    /// came before.
    pub fn finish(mut self) -> Result<Sound> {
        self.close();
        let mut c = lock(&self.capture);
        let sound = std::mem::take(&mut c.sound);
        match c.failure.take() {
            Some(reason) if sound.samples.is_empty() => Err(failed(reason)),
            _ => Ok(sound),
        }
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.close();
    }
}

fn failed(reason: impl std::fmt::Display) -> AppError {
    AppError::coded(ErrorCode::DictationFailed, [("reason", reason.to_string())])
}

fn denied() -> AppError {
    AppError::coded(ErrorCode::MicrophoneDenied, [])
}

fn missing() -> AppError {
    AppError::coded(ErrorCode::MicrophoneMissing, [])
}

fn refused(e: cpal::Error) -> AppError {
    let text = e.to_string();
    match e.kind() {
        cpal::ErrorKind::PermissionDenied => denied(),
        // Windows, microphone turned off for the apps: E_ACCESSDENIED, without a kind of its own
        _ if text.to_ascii_lowercase().contains("0x80070005") => denied(),
        cpal::ErrorKind::DeviceNotAvailable | cpal::ErrorKind::HostUnavailable => missing(),
        _ => failed(text),
    }
}

fn open(shared: &Arc<Mutex<Capture>>) -> Result<cpal::Stream> {
    let device = cpal::default_host()
        .default_input_device()
        .ok_or_else(missing)?;
    let supported = device.default_input_config().map_err(refused)?;
    let format = supported.sample_format();
    let config: StreamConfig = supported.into();
    lock(shared).sound.rate = config.sample_rate;
    let stream = match format {
        SampleFormat::F32 => listen::<f32>(&device, config, shared),
        SampleFormat::F64 => listen::<f64>(&device, config, shared),
        SampleFormat::I16 => listen::<i16>(&device, config, shared),
        SampleFormat::I32 => listen::<i32>(&device, config, shared),
        SampleFormat::I24 => listen::<cpal::I24>(&device, config, shared),
        SampleFormat::I8 => listen::<i8>(&device, config, shared),
        SampleFormat::U8 => listen::<u8>(&device, config, shared),
        SampleFormat::U16 => listen::<u16>(&device, config, shared),
        other => return Err(failed(format!("sample format {other}"))),
    }
    .map_err(refused)?;
    stream.play().map_err(refused)?;
    Ok(stream)
}

fn listen<T>(
    device: &cpal::Device,
    config: StreamConfig,
    shared: &Arc<Mutex<Capture>>,
) -> std::result::Result<cpal::Stream, cpal::Error>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = usize::from(config.channels);
    let sound = Arc::clone(shared);
    let errors = Arc::clone(shared);
    device.build_input_stream(
        config,
        move |block: &[T], _: &cpal::InputCallbackInfo| lock(&sound).push(block, channels),
        move |e: cpal::Error| {
            log::warn!("dictation: microphone: {e}");
            if !matches!(
                e.kind(),
                cpal::ErrorKind::DeviceChanged
                    | cpal::ErrorKind::Xrun
                    | cpal::ErrorKind::RealtimeDenied
            ) {
                lock(&errors).failure = Some(e.to_string());
            }
        },
        None,
    )
}

/// macOS: the first time, asks the person and waits for the answer; without the permission the
/// microphone would only give silence. Elsewhere, opening the microphone tells.
#[cfg(target_os = "macos")]
fn allowed() -> Result<()> {
    use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};

    // SAFETY: a constant of AVFoundation, and class methods without any precondition.
    let Some(audio) = (unsafe { AVMediaTypeAudio }) else {
        return Ok(());
    };
    match unsafe { AVCaptureDevice::authorizationStatusForMediaType(audio) } {
        AVAuthorizationStatus::Authorized => Ok(()),
        AVAuthorizationStatus::NotDetermined => {
            let (answer, answered) = mpsc::channel::<bool>();
            let handler = block2::RcBlock::new(move |granted: objc2::runtime::Bool| {
                let _ = answer.send(granted.as_bool());
            });
            // SAFETY: the block is copied by the call and only sends on a channel.
            unsafe {
                AVCaptureDevice::requestAccessForMediaType_completionHandler(audio, &handler);
            }
            match answered.recv() {
                Ok(true) => Ok(()),
                _ => Err(denied()),
            }
        }
        _ => Err(denied()),
    }
}

#[cfg(not(target_os = "macos"))]
fn allowed() -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_channels_are_averaged_and_the_length_is_bounded() {
        let mut c = Capture::default();
        c.sound.rate = 10;
        c.push(&[0.5f32, -0.5, 1.0, 0.5], 2);
        assert_eq!(c.sound.samples, [0.0, 0.75]);
        assert_eq!(c.peak, 0.75);
        c.push(&vec![i16::MAX; 5000], 1);
        assert_eq!(c.sound.samples.len(), 10 * MAX_SECONDS);
        assert!(c.sound.samples[2] > 0.99);
        assert_eq!(c.sound.seconds(), MAX_SECONDS as f32);
    }

    #[test]
    fn the_level_follows_the_voice() {
        assert_eq!(shown_level(0.0), 0.0);
        assert_eq!(shown_level(0.001), 0.0);
        assert!(shown_level(0.05) > 0.4);
        assert_eq!(shown_level(1.0), 1.0);
    }
}
