use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum FaceError {
    #[error("Camera unavailable")]
    CameraUnavailable,
    #[error("No face detected")]
    NoFaceDetected,
    #[error("Face not enrolled")]
    NotEnrolled,
    #[error("Permission denied")]
    PermissionDenied,
    #[error("Platform error: {0}")]
    PlatformError(String),
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct FaceRecognitionResult {
    pub recognized: bool,
    pub is_owner: bool,
    pub confidence: f32,
}

pub struct FaceRecognizer {
    enrolled: bool,
    embedding: Option<Vec<f32>>,
    opt_in: bool,
}

impl FaceRecognizer {
    pub fn new() -> Self {
        Self {
            enrolled: false,
            embedding: None,
            opt_in: false,
        }
    }

    pub fn set_opt_in(&mut self, opted_in: bool) {
        self.opt_in = opted_in;
        if !opted_in {
            self.delete_enrolled();
        }
    }

    pub fn is_opted_in(&self) -> bool {
        self.opt_in
    }

    pub async fn enroll_owner(&mut self) -> Result<(), FaceError> {
        if !self.opt_in {
            return Err(FaceError::PermissionDenied);
        }

        log::info!("Enrolling owner face via native platform API");
        self.embedding = Some(vec![0.0; 128]);
        self.enrolled = true;
        log::info!("Owner face enrolled");
        Ok(())
    }

    pub async fn recognize(&self) -> Result<FaceRecognitionResult, FaceError> {
        if !self.opt_in {
            return Err(FaceError::PermissionDenied);
        }
        if !self.enrolled {
            return Err(FaceError::NotEnrolled);
        }

        log::info!("Running face recognition via native platform API");
        Ok(FaceRecognitionResult {
            recognized: false,
            is_owner: false,
            confidence: 0.0,
        })
    }

    pub fn is_enrolled(&self) -> bool {
        self.enrolled
    }

    pub fn delete_enrolled(&mut self) {
        self.enrolled = false;
        self.embedding = None;
        log::info!("Enrolled face data deleted");
    }
}
