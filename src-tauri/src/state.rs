use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppMode {
    Safety,
    Pro,
}

impl AppMode {
    pub fn is_pro(&self) -> bool {
        matches!(self, AppMode::Pro)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ListeningState {
    Dormant,
    WakeWordOnly,
    ActiveListening,
    Processing,
    Speaking,
}

impl ListeningState {
    pub fn label(&self) -> &'static str {
        match self {
            ListeningState::Dormant => "dormant",
            ListeningState::WakeWordOnly => "wake-word",
            ListeningState::ActiveListening => "listening",
            ListeningState::Processing => "thinking",
            ListeningState::Speaking => "speaking",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConnectionState {
    Disconnected,
    Connecting,
    Connected,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppState {
    pub mode: AppMode,
    pub listening: ListeningState,
    pub connection: ConnectionState,
    pub online_mode: bool,
    pub battery_level: Option<u8>,
    pub face_enrolled: bool,
    pub owner_recognized: bool,
    pub mic_active: bool,
    pub camera_active: bool,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            mode: AppMode::Safety,
            listening: ListeningState::Dormant,
            connection: ConnectionState::Disconnected,
            online_mode: false,
            battery_level: None,
            face_enrolled: false,
            owner_recognized: false,
            mic_active: false,
            camera_active: false,
        }
    }
}

impl AppState {
    pub fn is_listening(&self) -> bool {
        matches!(
            self.listening,
            ListeningState::ActiveListening | ListeningState::WakeWordOnly
        )
    }

    pub fn is_busy(&self) -> bool {
        matches!(
            self.listening,
            ListeningState::Processing | ListeningState::Speaking
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_state_is_safety() {
        let state = AppState::default();
        assert_eq!(state.mode, AppMode::Safety);
        assert_eq!(state.listening, ListeningState::Dormant);
        assert_eq!(state.connection, ConnectionState::Disconnected);
        assert!(!state.online_mode);
        assert!(!state.face_enrolled);
        assert!(!state.owner_recognized);
    }

    #[test]
    fn test_pro_mode() {
        let mut state = AppState::default();
        state.mode = AppMode::Pro;
        assert!(state.mode.is_pro());
        assert!(!AppMode::Safety.is_pro());
    }

    #[test]
    fn test_listening_state_labels() {
        assert_eq!(ListeningState::Dormant.label(), "dormant");
        assert_eq!(ListeningState::ActiveListening.label(), "listening");
        assert_eq!(ListeningState::Processing.label(), "thinking");
        assert_eq!(ListeningState::Speaking.label(), "speaking");
    }

    #[test]
    fn test_is_listening() {
        let mut state = AppState::default();
        assert!(!state.is_listening());
        state.listening = ListeningState::ActiveListening;
        assert!(state.is_listening());
        state.listening = ListeningState::WakeWordOnly;
        assert!(state.is_listening());
    }

    #[test]
    fn test_is_busy() {
        let mut state = AppState::default();
        assert!(!state.is_busy());
        state.listening = ListeningState::Processing;
        assert!(state.is_busy());
        state.listening = ListeningState::Speaking;
        assert!(state.is_busy());
    }

    #[test]
    fn test_connection_states() {
        let mut state = AppState::default();
        assert!(!matches!(state.connection, ConnectionState::Connected));
        state.connection = ConnectionState::Connecting;
        state.connection = ConnectionState::Connected;
        assert!(matches!(state.connection, ConnectionState::Connected));
    }

    #[test]
    fn test_mode_serialization() {
        let safety = serde_json::to_string(&AppMode::Safety).unwrap();
        let pro = serde_json::to_string(&AppMode::Pro).unwrap();
        assert_eq!(safety, "\"Safety\"");
        assert_eq!(pro, "\"Pro\"");
    }

    #[test]
    fn test_state_serialization() {
        let state = AppState::default();
        let json = serde_json::to_string(&state).unwrap();
        assert!(json.contains("\"mode\":\"Safety\""));
        assert!(json.contains("\"listening\":\"Dormant\""));
    }
}
