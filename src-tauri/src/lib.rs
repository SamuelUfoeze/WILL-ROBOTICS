mod ble;
mod cloud;
mod face;
mod guardrails;
mod llm;
mod privacy;
mod sensor;
mod state;
mod stt;
mod wake_word;

use ble::{BLEManager, RobotCommand};
use cloud::CloudClient;
use face::FaceRecognizer;
use guardrails::Guardrails;
use llm::LLMEngine;
use privacy::PrivacyManager;
use sensor::SensorReader;
use stt::STTEngine;
use wake_word::WakeWordDetector;

use state::AppState;
use std::sync::Arc;
use tokio::sync::Mutex;
use std::path::PathBuf;
use tauri::Manager;

pub struct AppContext {
    pub state: Arc<Mutex<AppState>>,
    pub ble: BLEManager,
    pub stt: Arc<Mutex<STTEngine>>,
    pub llm: Arc<Mutex<LLMEngine>>,
    pub cloud: Arc<Mutex<CloudClient>>,
    pub wake_word: Arc<Mutex<WakeWordDetector>>,
    pub face: Arc<Mutex<FaceRecognizer>>,
    pub sensor: SensorReader,
    pub guardrails: Arc<Mutex<Guardrails>>,
    pub privacy: Arc<Mutex<PrivacyManager>>,
}

impl AppContext {
    fn new(app_dir: PathBuf) -> Self {
        Self {
            state: Arc::new(Mutex::new(AppState::default())),
            ble: BLEManager::new(),
            stt: Arc::new(Mutex::new(STTEngine::new())),
            llm: Arc::new(Mutex::new(LLMEngine::new())),
            cloud: Arc::new(Mutex::new(CloudClient::default())),
            wake_word: Arc::new(Mutex::new(WakeWordDetector::new())),
            face: Arc::new(Mutex::new(FaceRecognizer::new())),
            sensor: SensorReader::new(),
            guardrails: Arc::new(Mutex::new(Guardrails::new(true))),
            privacy: Arc::new(Mutex::new(PrivacyManager::new(app_dir))),
        }
    }
}

#[tauri::command]
async fn get_state(ctx: tauri::State<'_, AppContext>) -> Result<AppState, String> {
    let state = ctx.state.lock().await;
    Ok(state.clone())
}

#[tauri::command]
async fn set_mode(ctx: tauri::State<'_, AppContext>, mode: String) -> Result<(), String> {
    let mut state = ctx.state.lock().await;
    let is_pro = mode == "pro";
    state.mode = if is_pro {
        state::AppMode::Pro
    } else {
        state::AppMode::Safety
    };
    drop(state);
    let mut guardrails = ctx.guardrails.lock().await;
    *guardrails = Guardrails::new(!is_pro);
    Ok(())
}

#[tauri::command]
async fn start_listening(ctx: tauri::State<'_, AppContext>) -> Result<(), String> {
    let mut state = ctx.state.lock().await;
    if state.is_busy() {
        return Err("Already processing".into());
    }
    state.listening = state::ListeningState::ActiveListening;
    state.mic_active = true;
    Ok(())
}

#[tauri::command]
async fn stop_listening(ctx: tauri::State<'_, AppContext>) -> Result<(), String> {
    let mut state = ctx.state.lock().await;
    state.listening = state::ListeningState::Dormant;
    state.mic_active = false;
    Ok(())
}

#[tauri::command]
async fn send_message(
    ctx: tauri::State<'_, AppContext>,
    text: String,
) -> Result<String, String> {
    {
        let mut state = ctx.state.lock().await;
        state.listening = state::ListeningState::Processing;
    }

    let guardrails = ctx.guardrails.lock().await;
    let is_pro = {
        let state = ctx.state.lock().await;
        state.mode.is_pro()
    };

    let input_result = guardrails.filter_input(&text);
    if input_result.action == guardrails::FilterAction::Block {
        let reason = input_result.reason.unwrap_or_else(|| "Blocked".into());
        let mut state = ctx.state.lock().await;
        state.listening = state::ListeningState::Dormant;
        return Err(reason);
    }

    let system_prompt = guardrails.system_prompt_for_mode(is_pro);
    let system_prompt_owned = system_prompt.to_string();
    drop(guardrails);

    {
        let mut privacy = ctx.privacy.lock().await;
        privacy.add_conversation_entry("user", &text);
    }

    let response = {
        let cloud = ctx.cloud.lock().await;
        if cloud.is_enabled() {
            drop(cloud);
            ctx.cloud.lock().await.query(&text).await.map_err(|e| e.to_string())?
        } else {
            drop(cloud);
            let mut llm = ctx.llm.lock().await;
            let resp = llm
                .generate(&text, &system_prompt_owned)
                .await
                .map_err(|e| e.to_string())?;
            resp.text
        }
    };

    let guardrails = ctx.guardrails.lock().await;
    let output_result = guardrails.filter_output(&response);
    let final_response = match output_result.action {
        guardrails::FilterAction::Block => {
            "I'm sorry, I can't respond to that.".to_string()
        }
        guardrails::FilterAction::Flag => {
            response
        }
        guardrails::FilterAction::Pass => response,
    };
    drop(guardrails);

    {
        let mut privacy = ctx.privacy.lock().await;
        privacy.add_conversation_entry("assistant", &final_response);
    }

    let mut state = ctx.state.lock().await;
    state.listening = state::ListeningState::Speaking;
    Ok(final_response)
}

#[tauri::command]
async fn toggle_online_mode(ctx: tauri::State<'_, AppContext>) -> Result<bool, String> {
    let mut state = ctx.state.lock().await;
    state.online_mode = !state.online_mode;
    let mut cloud = ctx.cloud.lock().await;
    cloud.set_enabled(state.online_mode);
    Ok(state.online_mode)
}

#[tauri::command]
async fn set_cloud_api_key(
    ctx: tauri::State<'_, AppContext>,
    api_key: String,
) -> Result<(), String> {
    let mut cloud = ctx.cloud.lock().await;
    let mut config = cloud.config().clone();
    config.api_key = Some(api_key);
    cloud.set_config(config);
    Ok(())
}

#[tauri::command]
async fn load_llm_model(
    ctx: tauri::State<'_, AppContext>,
    model_path: String,
) -> Result<(), String> {
    let mut llm = ctx.llm.lock().await;
    llm.load_model(&model_path).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn load_stt_model(
    ctx: tauri::State<'_, AppContext>,
    model_path: String,
) -> Result<(), String> {
    let mut stt = ctx.stt.lock().await;
    stt.load_model(&model_path).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn scan_ble_devices(ctx: tauri::State<'_, AppContext>) -> Result<Vec<ble::BLEDevice>, String> {
    ctx.ble.scan().await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn connect_ble(ctx: tauri::State<'_, AppContext>, device_id: String) -> Result<(), String> {
    {
        let mut state = ctx.state.lock().await;
        state.connection = state::ConnectionState::Connecting;
    }

    let result = ctx.ble.connect(&device_id).await;
    if let Err(e) = result {
        let mut state = ctx.state.lock().await;
        state.connection = state::ConnectionState::Disconnected;
        return Err(e.to_string());
    }

    let mut state = ctx.state.lock().await;
    state.connection = state::ConnectionState::Connected;
    Ok(())
}

#[tauri::command]
async fn disconnect_ble(ctx: tauri::State<'_, AppContext>) -> Result<(), String> {
    ctx.ble.disconnect().await.map_err(|e| e.to_string())?;
    let mut state = ctx.state.lock().await;
    state.connection = state::ConnectionState::Disconnected;
    Ok(())
}

#[tauri::command]
async fn reconnect_ble(ctx: tauri::State<'_, AppContext>) -> Result<(), String> {
    ctx.ble.reconnect().await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn send_robot_command(
    ctx: tauri::State<'_, AppContext>,
    command_type: String,
    value: Option<String>,
) -> Result<(), String> {
    let command = match command_type.as_str() {
        "wiggle" => RobotCommand::Wiggle,
        "look_left" => RobotCommand::LookLeft,
        "look_right" => RobotCommand::LookRight,
        "nod" => RobotCommand::Nod,
        "shake" => RobotCommand::ShakeHead,
        "sleep" => RobotCommand::Sleep,
        "wake" => RobotCommand::Wake,
        "gesture" => RobotCommand::Gesture {
            name: value.unwrap_or_default(),
        },
        "led" => {
            let parts: Vec<&str> = value.as_deref().unwrap_or("").splitn(3, ',').collect();
            let r = parts.first().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
            let g = parts.get(1).and_then(|s| s.trim().parse().ok()).unwrap_or(0);
            let b = parts.get(2).and_then(|s| s.trim().parse().ok()).unwrap_or(0);
            RobotCommand::SetLED { r, g, b }
        }
        "servo" => {
            let parts: Vec<&str> = value.as_deref().unwrap_or("").splitn(2, ',').collect();
            let index = parts.first().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
            let position = parts.get(1).and_then(|s| s.trim().parse().ok()).unwrap_or(90);
            RobotCommand::MoveServo { index, position }
        }
        _ => return Err(format!("Unknown command: {}", command_type)),
    };

    ctx.ble
        .send_command(&command)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn read_robot_status(ctx: tauri::State<'_, AppContext>) -> Result<ble::RobotStatus, String> {
    ctx.ble.read_status().await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn start_wake_word(ctx: tauri::State<'_, AppContext>) -> Result<(), String> {
    {
        let mut ww = ctx.wake_word.lock().await;
        ww.start().map_err(|e| e.to_string())?;
    }
    let mut state = ctx.state.lock().await;
    state.listening = state::ListeningState::WakeWordOnly;
    state.mic_active = true;
    Ok(())
}

#[tauri::command]
async fn stop_wake_word(ctx: tauri::State<'_, AppContext>) -> Result<(), String> {
    {
        let mut ww = ctx.wake_word.lock().await;
        ww.stop();
    }
    let mut state = ctx.state.lock().await;
    state.listening = state::ListeningState::Dormant;
    state.mic_active = false;
    Ok(())
}

#[tauri::command]
async fn load_wake_word_model(
    ctx: tauri::State<'_, AppContext>,
    model_path: String,
) -> Result<(), String> {
    let mut ww = ctx.wake_word.lock().await;
    ww.load_model(&model_path).map_err(|e| e.to_string())
}

#[tauri::command]
async fn set_wake_words(
    ctx: tauri::State<'_, AppContext>,
    words: Vec<String>,
) -> Result<(), String> {
    let mut ww = ctx.wake_word.lock().await;
    ww.set_wake_words(words);
    Ok(())
}

#[tauri::command]
async fn set_face_opt_in(ctx: tauri::State<'_, AppContext>, opt_in: bool) -> Result<(), String> {
    let mut privacy = ctx.privacy.lock().await;
    privacy.set_face_opt_in(opt_in);
    drop(privacy);
    let mut face = ctx.face.lock().await;
    face.set_opt_in(opt_in);
    Ok(())
}

#[tauri::command]
async fn enroll_face(ctx: tauri::State<'_, AppContext>) -> Result<(), String> {
    {
        let state = ctx.state.lock().await;
        let privacy = ctx.privacy.lock().await;
        if !privacy.can_use_camera(state.mode.is_pro()) {
            return Err("Face enrollment requires opt-in and Pro mode".into());
        }
    }
    {
        let mut face = ctx.face.lock().await;
        face.enroll_owner().await.map_err(|e| e.to_string())?;
    }
    let mut state = ctx.state.lock().await;
    state.face_enrolled = true;
    Ok(())
}

#[tauri::command]
async fn recognize_face(ctx: tauri::State<'_, AppContext>) -> Result<face::FaceRecognitionResult, String> {
    {
        let state = ctx.state.lock().await;
        let privacy = ctx.privacy.lock().await;
        if !privacy.can_use_camera(state.mode.is_pro()) {
            return Err("Face recognition requires opt-in and Pro mode".into());
        }
    }
    {
        let mut state = ctx.state.lock().await;
        state.camera_active = true;
    }

    let result = {
        let face = ctx.face.lock().await;
        let recog_result = face.recognize().await;
        match recog_result {
            Ok(r) => r,
            Err(e) => {
                let mut state = ctx.state.lock().await;
                state.camera_active = false;
                return Err(e.to_string());
            }
        }
    };

    let mut state = ctx.state.lock().await;
    state.camera_active = false;
    state.owner_recognized = result.is_owner;
    Ok(result)
}

#[tauri::command]
async fn delete_face_data(ctx: tauri::State<'_, AppContext>) -> Result<(), String> {
    {
        let mut face = ctx.face.lock().await;
        face.delete_enrolled();
    }
    {
        let mut privacy = ctx.privacy.lock().await;
        privacy.set_face_opt_in(false);
    }
    let mut state = ctx.state.lock().await;
    state.face_enrolled = false;
    state.owner_recognized = false;
    Ok(())
}


#[tauri::command]
async fn capture_and_transcribe(
    ctx: tauri::State<'_, AppContext>,
    duration_secs: f32,
) -> Result<stt::STTResult, String> {
    let stt = ctx.stt.lock().await;
    let sample_rate = stt.sample_rate();
    drop(stt);

    let audio = stt::capture_audio(duration_secs, sample_rate)
        .map_err(|e| e.to_string())?;

    let stt = ctx.stt.lock().await;
    stt.transcribe(&audio).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn unload_llm(ctx: tauri::State<'_, AppContext>) -> Result<(), String> {
    let mut llm = ctx.llm.lock().await;
    llm.unload();
    Ok(())
}

#[tauri::command]
async fn get_gyroscope(ctx: tauri::State<'_, AppContext>) -> Result<sensor::GyroData, String> {
    ctx.sensor.read_gyroscope().await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_guardrails_config(ctx: tauri::State<'_, AppContext>) -> Result<guardrails::GuardrailsConfig, String> {
    let guardrails = ctx.guardrails.lock().await;
    Ok(guardrails.config().clone())
}

#[tauri::command]
async fn set_guardrails_config(
    ctx: tauri::State<'_, AppContext>,
    config: guardrails::GuardrailsConfig,
) -> Result<(), String> {
    let mut guardrails = ctx.guardrails.lock().await;
    guardrails.set_config(config);
    Ok(())
}

#[tauri::command]
async fn get_consent(ctx: tauri::State<'_, AppContext>) -> Result<privacy::ConsentStore, String> {
    let privacy = ctx.privacy.lock().await;
    Ok(privacy.consent().clone())
}

#[tauri::command]
async fn set_conversation_logging(ctx: tauri::State<'_, AppContext>, enabled: bool) -> Result<(), String> {
    let mut privacy = ctx.privacy.lock().await;
    privacy.set_conversation_logging(enabled);
    Ok(())
}

#[tauri::command]
async fn clear_conversation_history(ctx: tauri::State<'_, AppContext>) -> Result<(), String> {
    let mut privacy = ctx.privacy.lock().await;
    privacy.clear_conversation_history();
    Ok(())
}

#[tauri::command]
async fn delete_all_data(ctx: tauri::State<'_, AppContext>) -> Result<(), String> {
    {
        let mut face = ctx.face.lock().await;
        face.delete_enrolled();
    }
    {
        let mut privacy = ctx.privacy.lock().await;
        privacy.delete_all_data();
    }
    let mut state = ctx.state.lock().await;
    state.face_enrolled = false;
    state.owner_recognized = false;
    Ok(())
}

#[tauri::command]
async fn get_conversation_history(
    ctx: tauri::State<'_, AppContext>,
) -> Result<Vec<privacy::ConversationEntry>, String> {
    let privacy = ctx.privacy.lock().await;
    Ok(privacy.conversation_history().to_vec())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    env_logger::init();

    let ctx = AppContext::new(PathBuf::from("."));

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(ctx)
        .setup(|app| {
            let app_dir = app.path().app_data_dir().unwrap_or_else(|_| PathBuf::from("."));
            std::fs::create_dir_all(&app_dir).ok();
            let state = app.state::<AppContext>();
            let mut privacy = state.privacy.blocking_lock();
            privacy.set_storage_path(app_dir);
            drop(privacy);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            set_mode,
            start_listening,
            stop_listening,
            send_message,
            toggle_online_mode,
            set_cloud_api_key,
            load_llm_model,
            load_stt_model,
            scan_ble_devices,
            connect_ble,
            disconnect_ble,
            reconnect_ble,
            send_robot_command,
            read_robot_status,
            start_wake_word,
            stop_wake_word,
            load_wake_word_model,
            set_wake_words,
            set_face_opt_in,
            enroll_face,
            recognize_face,
            delete_face_data,
            capture_and_transcribe,
            unload_llm,
            get_gyroscope,
            get_guardrails_config,
            set_guardrails_config,
            get_consent,
            set_conversation_logging,
            clear_conversation_history,
            delete_all_data,
            get_conversation_history,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
