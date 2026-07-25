use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::context::LlamaContext;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::{AddBos, LlamaModel};
use llama_cpp_2::sampling::LlamaSampler;
use serde::Serialize;
use std::num::NonZeroU32;
use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum LLMError {
    #[error("Model not loaded")]
    ModelNotLoaded,
    #[error("Backend init failed: {0}")]
    BackendFailed(String),
    #[error("Model load failed: {0}")]
    ModelLoadFailed(String),
    #[error("Inference failed: {0}")]
    InferenceFailed(String),
    #[error("Context overflow")]
    ContextOverflow,
    #[error("Model file not found: {0}")]
    ModelNotFound(String),
}

#[derive(Debug, Clone, Serialize)]
pub struct LLMResponse {
    pub text: String,
    pub tokens_per_sec: f32,
    pub truncated: bool,
}

struct LlamaContextSend(LlamaContext<'static>);

unsafe impl Send for LlamaContextSend {}

pub struct LLMEngine {
    model: Option<LlamaModel>,
    context: Option<LlamaContextSend>,
    backend: Option<LlamaBackend>,
    model_path: Option<String>,
    n_ctx: u32,
}

impl LLMEngine {
    pub fn new() -> Self {
        Self {
            model: None,
            context: None,
            backend: None,
            model_path: None,
            n_ctx: 2048,
        }
    }

    pub async fn load_model(&mut self, model_path: &str) -> Result<(), LLMError> {
        if !Path::new(model_path).exists() {
            return Err(LLMError::ModelNotFound(model_path.to_string()));
        }

        let backend =
            LlamaBackend::init().map_err(|e| LLMError::BackendFailed(format!("Backend: {}", e)))?;

        let model = LlamaModel::load_from_file(&backend, model_path, &LlamaModelParams::default())
            .map_err(|e| LLMError::ModelLoadFailed(format!("Model load: {}", e)))?;

        let n_ctx = NonZeroU32::new(self.n_ctx);
        let ctx_params = LlamaContextParams::default().with_n_ctx(n_ctx);

        let context = model
            .new_context(&backend, ctx_params)
            .map_err(|e| LLMError::InferenceFailed(format!("Context: {}", e)))?;

        let context: LlamaContext<'static> = unsafe { std::mem::transmute(context) };

        log::info!("LLM model loaded: {} (ctx: {})", model_path, self.n_ctx);
        self.model_path = Some(model_path.to_string());
        self.model = Some(model);
        self.context = Some(LlamaContextSend(context));
        self.backend = Some(backend);

        Ok(())
    }

    pub async fn generate(
        &mut self,
        prompt: &str,
        system_prompt: &str,
    ) -> Result<LLMResponse, LLMError> {
        let model = self.model.as_ref().ok_or(LLMError::ModelNotLoaded)?;
        let context = &mut self.context.as_mut().ok_or(LLMError::ModelNotLoaded)?.0;
        let mut sampler = LlamaSampler::chain_simple([
            LlamaSampler::top_k(40),
            LlamaSampler::top_p(0.95, 1),
            LlamaSampler::temp(0.7),
        ]);

        let full_prompt = format!(
            "<|system|>\n{}\n<|user|>\n{}\n<|assistant|>\n",
            system_prompt, prompt
        );

        let tokens = model
            .str_to_token(&full_prompt, AddBos::Always)
            .map_err(|e| LLMError::InferenceFailed(format!("Tokenize: {}", e)))?;

        if tokens.len() >= self.n_ctx as usize {
            return Err(LLMError::ContextOverflow);
        }

        let n_ctx_tokens = self.n_ctx as usize;
        let mut batch = LlamaBatch::new(n_ctx_tokens, 1);

        for (i, &token) in tokens.iter().enumerate() {
            batch
                .add(token, i as i32, &[0], i == tokens.len() - 1)
                .map_err(|e| LLMError::InferenceFailed(format!("Batch add: {}", e)))?;
        }

        context
            .decode(&mut batch)
            .map_err(|e| LLMError::InferenceFailed(format!("Decode: {}", e)))?;

        let mut generated = String::new();
        let mut n_tokens = 0;
        let max_tokens = 256;
        let eos = model.token_eos();

        let start = std::time::Instant::now();

        for _ in 0..max_tokens {
            let token = sampler.sample(context, (tokens.len() + n_tokens - 1) as i32);

            if token == eos {
                break;
            }

            if let Ok(piece) = model.token_to_piece_bytes(token, 64, false, None) {
                if let Ok(s) = String::from_utf8(piece) {
                    generated.push_str(&s);
                }
            }
            n_tokens += 1;

            let mut batch = LlamaBatch::new(1, 1);
            batch
                .add(token, (tokens.len() + n_tokens - 1) as i32, &[0], true)
                .map_err(|e| LLMError::InferenceFailed(format!("Batch add: {}", e)))?;

            context
                .decode(&mut batch)
                .map_err(|e| LLMError::InferenceFailed(format!("Decode: {}", e)))?;
        }

        let elapsed = start.elapsed().as_secs_f32();
        let tokens_per_sec = if elapsed > 0.0 {
            n_tokens as f32 / elapsed
        } else {
            0.0
        };

        log::info!(
            "Generated {} tokens in {:.2}s ({:.1} tok/s)",
            n_tokens,
            elapsed,
            tokens_per_sec
        );

        Ok(LLMResponse {
            text: generated,
            tokens_per_sec,
            truncated: n_tokens >= max_tokens,
        })
    }

    pub fn is_loaded(&self) -> bool {
        self.model.is_some()
    }

    pub fn model_path(&self) -> Option<&str> {
        self.model_path.as_deref()
    }

    pub fn unload(&mut self) {
        self.context.take();
        self.model.take();
        self.backend.take();
        log::info!("LLM model unloaded");
    }
}
