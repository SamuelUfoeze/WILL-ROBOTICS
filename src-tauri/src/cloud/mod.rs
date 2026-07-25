use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum CloudError {
    #[error("Network unavailable")]
    NetworkUnavailable,
    #[error("API error: {0}")]
    APIError(String),
    #[error("Permission denied - online mode not enabled")]
    PermissionDenied,
    #[error("Request timeout")]
    Timeout,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudConfig {
    pub endpoint: String,
    pub model: String,
    pub api_key: Option<String>,
}

impl Default for CloudConfig {
    fn default() -> Self {
        Self {
            endpoint: "https://api.openai.com/v1".to_string(),
            model: "gpt-4o-mini".to_string(),
            api_key: None,
        }
    }
}

#[derive(Serialize, Deserialize)]
struct ChatMessage {
    role: String,
    content: String,
}

#[derive(Serialize)]
struct ChatRequest {
    model: String,
    messages: Vec<ChatMessage>,
    max_tokens: u32,
    temperature: f32,
}

#[derive(Deserialize)]
struct ChatChoice {
    message: ChatMessage,
}

#[derive(Deserialize)]
struct ChatResponse {
    choices: Vec<ChatChoice>,
}

pub struct CloudClient {
    config: CloudConfig,
    enabled: bool,
}

impl Default for CloudClient {
    fn default() -> Self {
        Self {
            config: CloudConfig::default(),
            enabled: false,
        }
    }
}

impl CloudClient {
    pub fn new(config: CloudConfig) -> Self {
        Self {
            config,
            enabled: false,
        }
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub async fn query(&self, prompt: &str) -> Result<String, CloudError> {
        if !self.enabled {
            return Err(CloudError::PermissionDenied);
        }

        let api_key = self.config.api_key.as_deref().ok_or(CloudError::APIError(
            "No API key configured. Set API key in settings.".into(),
        ))?;

        let request = ChatRequest {
            model: self.config.model.clone(),
            messages: vec![
                ChatMessage {
                    role: "system".into(),
                    content: "You are a friendly robot companion. Keep responses short, playful, and safe for students.".into(),
                },
                ChatMessage {
                    role: "user".into(),
                    content: prompt.to_string(),
                },
            ],
            max_tokens: 256,
            temperature: 0.7,
        };

        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .map_err(|e| CloudError::APIError(format!("Client build: {}", e)))?;

        let response = client
            .post(format!("{}/chat/completions", self.config.endpoint))
            .header("Authorization", format!("Bearer {}", api_key))
            .header("Content-Type", "application/json")
            .json(&request)
            .send()
            .await
            .map_err(|e| {
                if e.is_timeout() {
                    CloudError::Timeout
                } else if e.is_connect() {
                    CloudError::NetworkUnavailable
                } else {
                    CloudError::APIError(format!("Request failed: {}", e))
                }
            })?;

        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(CloudError::APIError(format!(
                "API returned {}: {}",
                status, body
            )));
        }

        let chat_response: ChatResponse = response
            .json()
            .await
            .map_err(|e| CloudError::APIError(format!("Parse failed: {}", e)))?;

        let text = chat_response
            .choices
            .into_iter()
            .next()
            .map(|c| c.message.content)
            .unwrap_or_default();

        log::info!("Cloud response received ({} chars)", text.len());
        Ok(text)
    }

    pub fn config(&self) -> &CloudConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: CloudConfig) {
        self.config = config;
    }
}
