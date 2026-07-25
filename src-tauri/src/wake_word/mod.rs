use serde::Serialize;

#[derive(Debug, thiserror::Error)]
pub enum WakeWordError {
    #[error("Model not loaded")]
    ModelNotLoaded,
    #[error("Audio error: {0}")]
    AudioError(String),
    #[error("Detection already active")]
    AlreadyActive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum WakeWordState {
    Idle,
    Listening,
    Detected,
}

pub struct WakeWordDetector {
    active: bool,
    model_path: Option<String>,
    sensitivity: f32,
    state: WakeWordState,
    wake_words: Vec<String>,
}

impl WakeWordDetector {
    pub fn new() -> Self {
        Self {
            active: false,
            model_path: None,
            sensitivity: 0.5,
            state: WakeWordState::Idle,
            wake_words: vec!["hey robot".to_string(), "hello robot".to_string()],
        }
    }

    pub fn load_model(&mut self, model_path: &str) -> Result<(), WakeWordError> {
        log::info!("Loading wake-word model from: {}", model_path);
        self.model_path = Some(model_path.to_string());
        Ok(())
    }

    pub fn set_wake_words(&mut self, words: Vec<String>) {
        self.wake_words = words;
    }

    pub fn set_sensitivity(&mut self, sensitivity: f32) {
        self.sensitivity = sensitivity.clamp(0.0, 1.0);
    }

    pub fn start(&mut self) -> Result<(), WakeWordError> {
        if self.active {
            return Err(WakeWordError::AlreadyActive);
        }
        log::info!("Wake word detector started");
        self.active = true;
        self.state = WakeWordState::Listening;
        Ok(())
    }

    pub fn stop(&mut self) {
        log::info!("Wake word detector stopped");
        self.active = false;
        self.state = WakeWordState::Idle;
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn state(&self) -> WakeWordState {
        self.state
    }

    pub fn process_audio(&mut self, audio: &[f32]) -> bool {
        if !self.active {
            return false;
        }

        let energy: f32 = audio.iter().map(|s| s * s).sum::<f32>() / audio.len() as f32;
        let threshold = 0.02 * (1.0 - self.sensitivity * 0.9);

        if energy > threshold {
            log::info!("Wake word detector: possible keyword spotted (energy={:.4})", energy);
            self.state = WakeWordState::Detected;
            true
        } else {
            false
        }
    }

    pub fn reset_detection(&mut self) {
        if self.active {
            self.state = WakeWordState::Listening;
        }
    }

    pub fn model_path(&self) -> Option<&str> {
        self.model_path.as_deref()
    }
}
