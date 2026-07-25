use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsentStore {
    pub face_opt_in: bool,
    pub conversation_log_enabled: bool,
    pub max_conversation_messages: usize,
}

impl Default for ConsentStore {
    fn default() -> Self {
        Self {
            face_opt_in: false,
            conversation_log_enabled: false,
            max_conversation_messages: 50,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversationEntry {
    pub role: String,
    pub content: String,
    pub timestamp: String,
}

pub struct PrivacyManager {
    consent: ConsentStore,
    storage_path: PathBuf,
    conversation_history: Vec<ConversationEntry>,
}

impl PrivacyManager {
    pub fn new(app_dir: PathBuf) -> Self {
        let storage_path = app_dir.join("consent.json");
        let consent = Self::load_consent(&storage_path);
        Self {
            consent,
            storage_path,
            conversation_history: Vec::new(),
        }
    }

    fn load_consent(path: &PathBuf) -> ConsentStore {
        if path.exists() {
            std::fs::read_to_string(path)
                .ok()
                .and_then(|data| serde_json::from_str(&data).ok())
                .unwrap_or_default()
        } else {
            ConsentStore::default()
        }
    }

    pub fn set_storage_path(&mut self, path: PathBuf) {
        self.storage_path = path.join("consent.json");
        self.consent = Self::load_consent(&self.storage_path);
    }

    fn persist(&self) {
        if let Ok(json) = serde_json::to_string(&self.consent) {
            let _ = std::fs::write(&self.storage_path, json);
        }
    }

    pub fn consent(&self) -> &ConsentStore {
        &self.consent
    }

    pub fn set_face_opt_in(&mut self, opt_in: bool) {
        self.consent.face_opt_in = opt_in;
        if !opt_in {
            self.clear_face_data();
        }
        self.persist();
    }

    pub fn is_face_opted_in(&self) -> bool {
        self.consent.face_opt_in
    }

    pub fn set_conversation_logging(&mut self, enabled: bool) {
        self.consent.conversation_log_enabled = enabled;
        if !enabled {
            self.conversation_history.clear();
        }
        self.persist();
    }

    pub fn add_conversation_entry(&mut self, role: &str, content: &str) {
        if !self.consent.conversation_log_enabled {
            return;
        }
        let entry = ConversationEntry {
            role: role.to_string(),
            content: content.to_string(),
            timestamp: chrono::Utc::now().to_rfc3339(),
        };
        self.conversation_history.push(entry);
        if self.conversation_history.len() > self.consent.max_conversation_messages {
            let excess = self.conversation_history.len() - self.consent.max_conversation_messages;
            self.conversation_history.drain(0..excess);
        }
    }

    pub fn conversation_history(&self) -> &[ConversationEntry] {
        &self.conversation_history
    }

    pub fn clear_conversation_history(&mut self) {
        self.conversation_history.clear();
    }

    pub fn clear_face_data(&mut self) {
        let face_data_path = self
            .storage_path
            .parent()
            .unwrap_or(&self.storage_path)
            .join("face_embeddings.bin");
        let _ = std::fs::remove_file(&face_data_path);
    }

    pub fn delete_all_data(&mut self) {
        self.conversation_history.clear();
        self.consent.face_opt_in = false;
        self.clear_face_data();
        self.persist();
    }

    pub fn can_use_camera(&self, mode_is_pro: bool) -> bool {
        self.consent.face_opt_in && mode_is_pro
    }
}
