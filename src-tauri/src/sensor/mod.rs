use serde::Serialize;

#[derive(Debug, thiserror::Error)]
pub enum SensorError {
    #[error("Sensor unavailable")]
    Unavailable,
}

#[derive(Debug, Clone, Serialize)]
pub struct GyroData {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

pub struct SensorReader;

impl SensorReader {
    pub fn new() -> Self {
        Self
    }

    pub async fn read_gyroscope(&self) -> Result<GyroData, SensorError> {
        Ok(GyroData {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        })
    }
}
