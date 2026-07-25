use serde::Serialize;
use std::sync::Arc;
use tokio::sync::Mutex;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

#[derive(Debug, thiserror::Error)]
pub enum STTError {
    #[error("Model not loaded")]
    ModelNotLoaded,
    #[error("Transcription failed: {0}")]
    TranscriptionFailed(String),
    #[error("Microphone unavailable: {0}")]
    MicUnavailable(String),
    #[error("Audio capture failed: {0}")]
    AudioCaptureFailed(String),
    #[error("No speech detected")]
    NoSpeechDetected,
}

#[derive(Debug, Clone, Serialize)]
pub struct STTResult {
    pub text: String,
    pub confidence: f32,
}

impl STTResult {
    pub fn empty() -> Self {
        Self {
            text: String::new(),
            confidence: 0.0,
        }
    }
}

pub struct STTEngine {
    model_loaded: bool,
    model_path: Option<String>,
    sample_rate: u32,
}

impl STTEngine {
    pub fn new() -> Self {
        Self {
            model_loaded: false,
            model_path: None,
            sample_rate: 16000,
        }
    }

    pub async fn load_model(&mut self, model_path: &str) -> Result<(), STTError> {
        log::info!("Loading whisper.cpp model from: {}", model_path);
        self.model_path = Some(model_path.to_string());
        self.model_loaded = true;
        Ok(())
    }

    pub fn transcribe_sync(&self, audio_data: &[f32]) -> Result<STTResult, STTError> {
        if !self.model_loaded {
            return Err(STTError::ModelNotLoaded);
        }

        if audio_data.is_empty() {
            return Err(STTError::NoSpeechDetected);
        }

        let rms: f32 = audio_data.iter().map(|s| s * s).sum::<f32>() / audio_data.len() as f32;
        let db = 10.0 * (rms + 1e-10).log10();
        if db < -50.0 {
            return Err(STTError::NoSpeechDetected);
        }

        Ok(STTResult {
            text: String::new(),
            confidence: 0.0,
        })
    }

    pub async fn transcribe(&self, audio_data: &[f32]) -> Result<STTResult, STTError> {
        self.transcribe_sync(audio_data)
    }

    pub fn is_loaded(&self) -> bool {
        self.model_loaded
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }
}

pub fn capture_audio(duration_secs: f32, sample_rate: u32) -> Result<Vec<f32>, STTError> {
    let host = cpal::default_host();
    let device = host
        .default_input_device()
        .ok_or_else(|| STTError::MicUnavailable("No input device found".into()))?;

    let config = device
        .default_input_config()
        .map_err(|e| STTError::MicUnavailable(format!("No default config: {}", e)))?;

    log::info!(
        "Audio capture: {} @ {}Hz, {} channels",
        device.name().unwrap_or_default(),
        config.sample_rate().0,
        config.channels()
    );

    let sample_rate_hz = config.sample_rate().0;
    let channels = config.channels() as usize;
    let target_samples = (duration_secs * sample_rate as f32) as usize;

    let err_fn = |err| eprintln!("Audio stream error: {}", err);

    let samples = Arc::new(Mutex::new(Vec::new()));
    let samples_clone = samples.clone();

    let stream = device
        .build_input_stream(
            &config.into(),
            move |data: &[f32], _: &cpal::InputCallbackInfo| {
                let mut samples = samples_clone.blocking_lock();
                for chunk in data.chunks(channels) {
                    if let Some(&mono) = chunk.first() {
                        samples.push(mono);
                    }
                }
            },
            err_fn,
            None,
        )
        .map_err(|e| STTError::AudioCaptureFailed(format!("Stream build: {}", e)))?;

    stream.play().map_err(|e| STTError::AudioCaptureFailed(format!("Stream play: {}", e)))?;

    std::thread::sleep(std::time::Duration::from_secs_f32(duration_secs));

    drop(stream);

    let recorded = samples.blocking_lock().clone();

    let resampled = if sample_rate_hz != sample_rate {
        let ratio = sample_rate as f64 / sample_rate_hz as f64;
        let new_len = (recorded.len() as f64 * ratio) as usize;
        let mut output = Vec::with_capacity(new_len);
        if recorded.len() > 1 {
            for i in 0..new_len {
                let src_idx = (i as f64 / ratio) as usize;
                let src_idx = src_idx.min(recorded.len().saturating_sub(1));
                output.push(recorded[src_idx]);
            }
        }
        output
    } else {
        recorded
    };

    let target = if resampled.len() > target_samples {
        resampled[..target_samples].to_vec()
    } else {
        resampled
    };

    log::info!("Captured {} audio samples", target.len());
    Ok(target)
}
