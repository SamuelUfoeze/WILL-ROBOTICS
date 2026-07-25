use btleplug::api::{Central, Manager as _, Peripheral, ScanFilter, WriteType};
use btleplug::platform::Manager;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::Mutex;
use uuid::Uuid;

#[allow(dead_code)]
pub const ROBOT_SERVICE_UUID: Uuid = Uuid::from_u128(0x0000ffe0_0000_1000_8000_00805f9b34fb);
pub const ROBOT_COMMAND_CHAR_UUID: Uuid = Uuid::from_u128(0x0000ffe1_0000_1000_8000_00805f9b34fb);
pub const ROBOT_STATUS_CHAR_UUID: Uuid = Uuid::from_u128(0x0000ffe2_0000_1000_8000_00805f9b34fb);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BLEDevice {
    pub id: String,
    pub name: Option<String>,
    pub rssi: Option<i16>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RobotStatus {
    pub battery: Option<u8>,
    pub connected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RobotCommand {
    MoveServo { index: u8, position: u8 },
    Gesture { name: String },
    SetLED { r: u8, g: u8, b: u8 },
    Wiggle,
    LookLeft,
    LookRight,
    Nod,
    ShakeHead,
    Sleep,
    Wake,
}

impl RobotCommand {
    pub fn to_bytes(&self) -> Vec<u8> {
        match self {
            RobotCommand::MoveServo { index, position } => vec![0x01, *index, *position],
            RobotCommand::Gesture { name } => {
                let mut bytes = vec![0x02];
                bytes.extend_from_slice(name.as_bytes());
                bytes
            }
            RobotCommand::SetLED { r, g, b } => vec![0x03, *r, *g, *b],
            RobotCommand::Wiggle => vec![0x10],
            RobotCommand::LookLeft => vec![0x11],
            RobotCommand::LookRight => vec![0x12],
            RobotCommand::Nod => vec![0x13],
            RobotCommand::ShakeHead => vec![0x14],
            RobotCommand::Sleep => vec![0x20],
            RobotCommand::Wake => vec![0x21],
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum BLEError {
    #[error("Bluetooth adapter not available")]
    NoAdapter,
    #[error("Device not found")]
    DeviceNotFound,
    #[error("Not connected")]
    NotConnected,
    #[error("Connection failed: {0}")]
    ConnectionFailed(String),
    #[error("Write failed: {0}")]
    WriteFailed(String),
    #[error("Discovery failed: {0}")]
    DiscoveryFailed(String),
    #[error("Reconnection failed: {0}")]
    ReconnectionFailed(String),
}

pub struct BLEManager {
    peripheral: Arc<Mutex<Option<(btleplug::platform::Peripheral, String)>>>,
    manager: Arc<Mutex<Option<Manager>>>,
}

impl BLEManager {
    pub fn new() -> Self {
        Self {
            peripheral: Arc::new(Mutex::new(None)),
            manager: Arc::new(Mutex::new(None)),
        }
    }

    pub async fn init(&self) -> Result<(), BLEError> {
        let manager = Manager::new().await.map_err(|e| {
            BLEError::DiscoveryFailed(format!("Failed to create BLE manager: {}", e))
        })?;
        let mut mg = self.manager.lock().await;
        *mg = Some(manager);
        Ok(())
    }

    pub async fn scan(&self) -> Result<Vec<BLEDevice>, BLEError> {
        let mg = self.manager.lock().await;
        let manager = mg.as_ref().ok_or(BLEError::NoAdapter)?;

        let adapters = manager.adapters().await.map_err(|e| {
            BLEError::DiscoveryFailed(format!("No adapters found: {}", e))
        })?;
        let central = adapters.into_iter().next().ok_or(BLEError::NoAdapter)?;

        central
            .start_scan(ScanFilter::default())
            .await
            .map_err(|e| BLEError::DiscoveryFailed(format!("Scan start failed: {}", e)))?;

        tokio::time::sleep(tokio::time::Duration::from_secs(3)).await;

        let peripherals = central.peripherals().await.map_err(|e| {
            BLEError::DiscoveryFailed(format!("Peripheral list failed: {}", e))
        })?;

        central.stop_scan().await.ok();

        let mut devices = Vec::new();
        for p in peripherals {
            let props = p.properties().await.ok().flatten();
            devices.push(BLEDevice {
                id: p.id().to_string(),
                name: props.as_ref().and_then(|p| p.local_name.clone()),
                rssi: props.as_ref().and_then(|p| p.rssi),
            });
        }

        Ok(devices)
    }

    pub async fn connect(&self, device_id: &str) -> Result<(), BLEError> {
        let mg = self.manager.lock().await;
        let manager = mg.as_ref().ok_or(BLEError::NoAdapter)?;

        let adapters = manager.adapters().await.map_err(|_| BLEError::NoAdapter)?;
        let central = adapters.into_iter().next().ok_or(BLEError::NoAdapter)?;

        let peripherals = central.peripherals().await.map_err(|_| BLEError::DeviceNotFound)?;
        let peripheral = peripherals
            .into_iter()
            .find(|p| p.id().to_string() == device_id)
            .ok_or(BLEError::DeviceNotFound)?;

        peripheral.connect().await.map_err(|e| {
            BLEError::ConnectionFailed(format!("Connect failed: {}", e))
        })?;

        peripheral.discover_services().await.map_err(|e| {
            BLEError::ConnectionFailed(format!("Service discovery failed: {}", e))
        })?;

        let mut p = self.peripheral.lock().await;
        *p = Some((peripheral, device_id.to_string()));

        Ok(())
    }

    pub async fn disconnect(&self) -> Result<(), BLEError> {
        let mut p = self.peripheral.lock().await;
        if let Some((peripheral, _)) = p.take() {
            peripheral.disconnect().await.map_err(|e| {
                BLEError::ConnectionFailed(format!("Disconnect failed: {}", e))
            })?;
        }
        Ok(())
    }

    pub async fn reconnect(&self) -> Result<(), BLEError> {
        let saved_id = {
            let p = self.peripheral.lock().await;
            p.as_ref().map(|(_, id)| id.clone())
        };

        if let Some(id) = saved_id {
            self.disconnect().await.ok();
            self.connect(&id).await?;
            Ok(())
        } else {
            Err(BLEError::NotConnected)
        }
    }

    pub async fn send_command(&self, command: &RobotCommand) -> Result<(), BLEError> {
        let p = self.peripheral.lock().await;
        let (peripheral, _) = p.as_ref().ok_or(BLEError::NotConnected)?;

        if !peripheral.is_connected().await.unwrap_or(false) {
            return Err(BLEError::NotConnected);
        }

        let chars = peripheral.characteristics();
        let char = chars
            .iter()
            .find(|c| c.uuid == ROBOT_COMMAND_CHAR_UUID)
            .ok_or(BLEError::NotConnected)?;

        let bytes = command.to_bytes();
        peripheral
            .write(char, &bytes, WriteType::WithoutResponse)
            .await
            .map_err(|e| BLEError::WriteFailed(format!("Write failed: {}", e)))?;

        log::info!("Sent command: {:?} ({} bytes)", command, bytes.len());
        Ok(())
    }

    pub async fn send_raw(&self, data: &[u8]) -> Result<(), BLEError> {
        let p = self.peripheral.lock().await;
        let (peripheral, _) = p.as_ref().ok_or(BLEError::NotConnected)?;

        if !peripheral.is_connected().await.unwrap_or(false) {
            return Err(BLEError::NotConnected);
        }

        let chars = peripheral.characteristics();
        let char = chars
            .iter()
            .find(|c| c.uuid == ROBOT_COMMAND_CHAR_UUID)
            .ok_or(BLEError::NotConnected)?;

        peripheral
            .write(char, data, WriteType::WithoutResponse)
            .await
            .map_err(|e| BLEError::WriteFailed(format!("Write failed: {}", e)))?;

        Ok(())
    }

    pub async fn read_status(&self) -> Result<RobotStatus, BLEError> {
        let p = self.peripheral.lock().await;
        let (peripheral, _) = p.as_ref().ok_or(BLEError::NotConnected)?;

        if !peripheral.is_connected().await.unwrap_or(false) {
            return Err(BLEError::NotConnected);
        }

        let chars = peripheral.characteristics();
        let char = chars
            .iter()
            .find(|c| c.uuid == ROBOT_STATUS_CHAR_UUID)
            .ok_or(BLEError::NotConnected)?;

        let data = peripheral
            .read(char)
            .await
            .map_err(|e| BLEError::WriteFailed(format!("Read failed: {}", e)))?;

        let battery = data.first().copied();
        Ok(RobotStatus {
            battery,
            connected: true,
        })
    }

    pub async fn is_connected(&self) -> bool {
        let p = self.peripheral.lock().await;
        if let Some((peripheral, _)) = p.as_ref() {
            peripheral.is_connected().await.unwrap_or(false)
        } else {
            false
        }
    }

    pub async fn device_id(&self) -> Option<String> {
        let p = self.peripheral.lock().await;
        p.as_ref().map(|(_, id)| id.clone())
    }
}
