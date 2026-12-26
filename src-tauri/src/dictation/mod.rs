//! Dictation of a question: the microphone, then speech recognition, both on this computer.
//!
//! - [`install`]: the one-time download of the model. The only part that uses the network, and it
//!   sends nothing.
//! - [`mic`]: the recording, in memory only.
//! - Recognition: sherpa-onnx (ONNX Runtime), inside the app. No service of the system or of the
//!   web view is used: they may send the voice to a server.
//!
//! The model loads while the person speaks and leaves the memory right after: the chat model needs
//! the room.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

use serde::Serialize;
use sherpa_onnx::{OfflineRecognizer, OfflineRecognizerConfig, OfflineTransducerModelConfig};

use crate::error::{AppError, Result};
use crate::messages::ErrorCode;

pub mod install;
pub mod mic;

use mic::{Recorder, Sound};

/// Shorter than any word: a click on the button by mistake.
const MIN_SECONDS: f32 = 0.3;

/// What the button needs to know.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DictationStatus {
    pub installed: bool,
    pub download_bytes: u64,
}

/// Progress of the download of the model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DictationProgress {
    pub done: u64,
    pub total: u64,
}

/// What the microphone hears, about 12 times a second.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DictationLevel {
    /// From 0 (silence) to 1.
    pub level: f32,
    pub seconds: f32,
}

type Loading = JoinHandle<Result<Model>>;

#[derive(Default)]
enum Phase {
    #[default]
    Idle,
    /// The microphone is opening (macOS may be asking for the permission).
    Opening,
    Recording(Recorder, Loading),
}

/// State of the dictation, managed by Tauri next to [`crate::state::AppState`].
pub struct Dictation {
    data_dir: PathBuf,
    phase: Mutex<Phase>,
    download: Mutex<Option<Arc<AtomicBool>>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn failed(reason: &str) -> AppError {
    AppError::coded(ErrorCode::DictationFailed, [("reason", reason.to_string())])
}

fn busy() -> AppError {
    AppError::coded(ErrorCode::DictationBusy, [])
}

impl Dictation {
    pub fn new(data_dir: PathBuf) -> Self {
        Dictation {
            data_dir,
            phase: Mutex::default(),
            download: Mutex::default(),
        }
    }

    pub fn status(&self) -> DictationStatus {
        DictationStatus {
            installed: install::installed(&self.data_dir),
            download_bytes: install::DOWNLOAD_BYTES,
        }
    }

    /// Downloads the model; `Ok(false)` when cancelled.
    pub fn install(&self, mut on: impl FnMut(DictationProgress)) -> Result<bool> {
        let cancel = Arc::new(AtomicBool::new(false));
        {
            let mut download = lock(&self.download);
            if download.is_some() {
                return Err(busy());
            }
            *download = Some(Arc::clone(&cancel));
        }
        let r = install::ensure(&self.data_dir, &cancel, &mut |done, total| {
            on(DictationProgress { done, total })
        });
        *lock(&self.download) = None;
        r
    }

    pub fn cancel_install(&self) {
        if let Some(cancel) = lock(&self.download).as_ref() {
            cancel.store(true, Ordering::SeqCst);
        }
    }

    /// Opens the microphone and starts to load the model.
    pub fn start(&self, mut on: impl FnMut(DictationLevel) + Send + 'static) -> Result<()> {
        if !install::installed(&self.data_dir) {
            return Err(AppError::coded(ErrorCode::DictationModelMissing, []));
        }
        {
            let mut phase = lock(&self.phase);
            if !matches!(*phase, Phase::Idle) {
                return Err(busy());
            }
            *phase = Phase::Opening;
        }
        let opened = Recorder::start(move |level, seconds| on(DictationLevel { level, seconds }))
            .and_then(|recorder| {
                let dir = install::model_dir(&self.data_dir);
                let loading = std::thread::Builder::new()
                    .name("dictation-model".into())
                    .spawn(move || load(&dir))?;
                Ok(Phase::Recording(recorder, loading))
            });
        let mut phase = lock(&self.phase);
        match opened {
            Ok(recording) => *phase = recording,
            Err(e) => {
                *phase = Phase::Idle;
                return Err(e);
            }
        }
        Ok(())
    }

    /// Stops the microphone and gives the text of what was said, empty when nothing was heard.
    pub fn finish(&self) -> Result<String> {
        let Some((recorder, loading)) = self.take() else {
            return Ok(String::new());
        };
        let sound = recorder.finish();
        let model = loading
            .join()
            .unwrap_or_else(|_| Err(failed("the model did not load")));
        let sound = sound?;
        if sound.seconds() < MIN_SECONDS {
            return Ok(String::new());
        }
        transcribe(&model?, &sound)
    }

    /// Stops the microphone and forgets what was said.
    pub fn cancel(&self) {
        drop(self.take());
    }

    fn take(&self) -> Option<(Recorder, Loading)> {
        let mut phase = lock(&self.phase);
        match std::mem::take(&mut *phase) {
            Phase::Recording(recorder, loading) => Some((recorder, loading)),
            other => {
                *phase = other;
                None
            }
        }
    }
}

/// The loaded model, about 1 GB. Always `Some` until it is dropped.
struct Model(Option<OfflineRecognizer>);

impl Drop for Model {
    fn drop(&mut self) {
        self.0 = None;
        // glibc keeps what a finished thread freed: without this, each dictation would add 600 MB.
        #[cfg(all(target_os = "linux", target_env = "gnu"))]
        // SAFETY: no precondition; gives free pages back to the system.
        unsafe {
            libc::malloc_trim(0);
        }
    }
}

fn load(dir: &Path) -> Result<Model> {
    let file = |name: &str| Some(dir.join(name).to_string_lossy().into_owned());
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get().clamp(1, 4));
    let mut config = OfflineRecognizerConfig::default();
    config.model_config.transducer = OfflineTransducerModelConfig {
        encoder: file(install::ENCODER),
        decoder: file(install::DECODER),
        joiner: file(install::JOINER),
    };
    config.model_config.tokens = file(install::TOKENS);
    config.model_config.model_type = Some("nemo_transducer".into());
    config.model_config.num_threads = threads as i32;
    OfflineRecognizer::create(&config)
        .map(|recognizer| Model(Some(recognizer)))
        .ok_or_else(|| failed("the model cannot be read"))
}

fn transcribe(model: &Model, sound: &Sound) -> Result<String> {
    let Some(recognizer) = &model.0 else {
        return Err(failed("the model is closed"));
    };
    let stream = recognizer.create_stream();
    stream.accept_waveform(sound.rate as i32, &sound.samples);
    recognizer.decode(&stream);
    let result = stream
        .get_result()
        .ok_or_else(|| failed("the model gave no result"))?;
    Ok(result.text.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_the_model_the_microphone_stays_closed() {
        let tmp = tempfile::tempdir().expect("tmp");
        let d = Dictation::new(tmp.path().to_path_buf());
        assert!(!d.status().installed);
        let e = d.start(|_| {}).expect_err("no model");
        assert_eq!(e.code(), Some(ErrorCode::DictationModelMissing));
        assert_eq!(d.finish().expect("nothing to finish"), "");
        d.cancel();
    }

    /// Real recognition, on demand (the model is 672 MB): `IBIDEM_SPEECH_MODEL` is the folder of
    /// the model, `IBIDEM_SPEECH_WAV` a 16-bit mono WAV file and `IBIDEM_SPEECH_TEXT` a part of
    /// what it says.
    #[test]
    #[ignore = "needs the speech model"]
    fn a_sentence_is_transcribed() {
        let var = |name: &str| std::env::var(name).expect(name);
        let wav = std::fs::read(var("IBIDEM_SPEECH_WAV")).expect("wav");
        let rate = u32::from_le_bytes([wav[24], wav[25], wav[26], wav[27]]);
        let samples = wav[44..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| f32::from(i16::from_le_bytes(*b)) / 32768.0)
            .collect();
        let start = std::time::Instant::now();
        let model = load(Path::new(&var("IBIDEM_SPEECH_MODEL"))).expect("model");
        let loaded = start.elapsed();
        let text = transcribe(&model, &Sound { samples, rate }).expect("text");
        println!(
            "loaded in {loaded:?}, done in {:?}: {text}",
            start.elapsed()
        );
        assert!(text.contains(&var("IBIDEM_SPEECH_TEXT")), "{text}");
    }
}
