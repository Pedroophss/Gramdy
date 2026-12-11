//! Commands the settings window calls (`window.__TAURI__.core.invoke`).
use crate::guard::{self, Verdict};
use crate::settings::{self, Settings};
use crate::{llm, register_hotkeys};
use serde::Serialize;
use std::sync::Mutex;
use tauri::{AppHandle, State};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_global_shortcut::GlobalShortcutExt;

#[tauri::command]
pub fn get_settings(state: State<Mutex<Settings>>) -> Settings {
    state.lock().map(|s| s.clone()).unwrap_or_default()
}

/// Validates, applies (hotkeys) and persists the settings. On a bad shortcut the previous
/// shortcuts are restored and the error is returned to the window.
#[tauri::command]
pub fn save_settings(app: AppHandle, state: State<Mutex<Settings>>, updated: Settings) -> Result<(), String> {
    if updated.base_url.trim().is_empty() {
        return Err("Server URL cannot be empty".into());
    }
    if updated.model.trim().is_empty() {
        return Err("Pick or type a model name".into());
    }
    let old = state.lock().map_err(|e| e.to_string())?.clone();
    if let Err(e) = register_hotkeys(&app, &updated) {
        let _ = register_hotkeys(&app, &old);
        return Err(e);
    }
    settings::save(&app, &updated)?;
    if updated.language != old.language {
        crate::apply_tray_language(&app, &updated.language);
    }
    *state.lock().map_err(|e| e.to_string())? = updated;
    Ok(())
}

/// The window pauses the shortcuts while it records a new one, so pressing the current
/// combination does not trigger a fix.
#[tauri::command]
pub fn set_hotkeys_paused(app: AppHandle, state: State<Mutex<Settings>>, paused: bool) -> Result<(), String> {
    if paused {
        app.global_shortcut().unregister_all().map_err(|e| e.to_string())
    } else {
        let s = state.lock().map_err(|e| e.to_string())?.clone();
        register_hotkeys(&app, &s)
    }
}

#[derive(Serialize)]
pub struct ConnInfo {
    pub models: Vec<String>,
    pub ms: u128,
}

/// Checks the server in the form (not yet saved) and lists its models.
#[tauri::command]
pub async fn test_connection(candidate: Settings) -> Result<ConnInfo, String> {
    let t = std::time::Instant::now();
    let models = llm::list_models(&candidate).await.map_err(|e| format!("{e:#}"))?;
    Ok(ConnInfo { models, ms: t.elapsed().as_millis() })
}

#[derive(Serialize)]
pub struct FixResult {
    /// "fixed" | "unchanged" | "kept"
    pub status: &'static str,
    pub text: String,
    pub reason: Option<&'static str>,
    pub ms: u128,
    pub model: String,
}

/// The "Try it" box: same pipeline as the hotkey (model + guard), without touching the clipboard.
#[tauri::command]
pub async fn fix_text(state: State<'_, Mutex<Settings>>, text: String, profile: Option<usize>) -> Result<FixResult, String> {
    let settings = state.lock().map_err(|e| e.to_string())?.clone();
    if text.trim().is_empty() {
        return Err("Type or paste some text first".into());
    }
    if text.chars().count() > guard::MAX_CHARS {
        return Err(format!("Text too long (max {} characters)", guard::MAX_CHARS));
    }
    let t = std::time::Instant::now();
    let chosen = profile.and_then(|i| settings.app_profiles.get(i));
    let extra = chosen.map(|p| llm::Extra { prompt: &p.prompt, rewrite: p.rewrite });
    let free = chosen.is_some_and(|p| p.rewrite);
    let output = llm::fix(&settings, &text, extra).await.map_err(|e| format!("{e:#}"))?;
    let ms = t.elapsed().as_millis();
    let verdict = if free { guard::check_free(&text, &output) } else { guard::check(&text, &output) };
    let (status, text, reason) = match verdict {
        Verdict::Accept(fixed) => ("fixed", fixed, None),
        Verdict::Unchanged => ("unchanged", text, None),
        Verdict::Reject(why) => ("kept", text, Some(why)),
    };
    Ok(FixResult { status, text, reason, ms, model: if settings.engine == "http" { settings.model } else { crate::models::find(&settings.model_id).name.to_string() } })
}

#[tauri::command]
pub fn get_autostart(app: AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(false)
}

#[tauri::command]
pub fn set_autostart(app: AppHandle, enabled: bool) -> Result<(), String> {
    let manager = app.autolaunch();
    if enabled { manager.enable() } else { manager.disable() }.map_err(|e| e.to_string())
}

#[derive(Serialize)]
pub struct AppInfo {
    pub version: &'static str,
    pub config_dir: String,
}

#[tauri::command]
pub fn app_info(app: AppHandle) -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        config_dir: settings::config_dir(&app).map(|p| p.display().to_string()).unwrap_or_default(),
    }
}

#[tauri::command]
pub fn open_config_folder(app: AppHandle) {
    use tauri_plugin_opener::OpenerExt;
    if let Some(dir) = settings::config_dir(&app) {
        let _ = app.opener().open_path(dir.to_string_lossy(), None::<&str>);
    }
}

/// The built-in system prompt, for the "Reset to default" button.
#[tauri::command]
pub fn default_prompt() -> &'static str {
    llm::SYSTEM_PROMPT
}

/// Waits a few seconds so the user can switch to another app, then returns that app's
/// executable name (for creating an app prompt).
#[tauri::command]
pub async fn detect_app(seconds: u64) -> Result<String, String> {
    tokio_sleep(seconds.min(10)).await;
    match crate::active_app::foreground_exe() {
        Some(exe) if exe == "gramdy.exe" => Err("That was Gramdy itself. Switch to the other app during the countdown.".into()),
        Some(exe) => Ok(exe),
        None => Err("Could not tell which app is in front".into()),
    }
}

async fn tokio_sleep(secs: u64) {
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(std::time::Duration::from_secs(secs))).await;
}

#[derive(Serialize)]
pub struct ModelRow {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub size: u64,
    pub license: &'static str,
    pub ready: bool,
}

#[derive(Serialize)]
pub struct ModelStatus {
    pub models: Vec<ModelRow>,
    /// Id of the model being downloaded right now, if any.
    pub downloading: Option<String>,
    pub gpu: String,
}

#[tauri::command]
pub fn model_status() -> ModelStatus {
    let gpu = llama_cpp_2::list_llama_ggml_backend_devices()
        .into_iter()
        .filter(|d| matches!(d.device_type, llama_cpp_2::LlamaBackendDeviceType::Gpu))
        .map(|d| d.description)
        .next()
        .unwrap_or_default();
    ModelStatus {
        models: crate::models::CATALOG
            .iter()
            .map(|m| ModelRow { id: m.id, name: m.name, description: m.description, size: m.size, license: m.license, ready: crate::models::is_ready(m) })
            .collect(),
        downloading: crate::model_dl::active_id(),
        gpu,
    }
}

#[tauri::command]
pub fn download_model(app: tauri::AppHandle, id: String) -> Result<(), String> {
    crate::model_dl::start(app, crate::models::find(&id)).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
pub fn cancel_download() {
    crate::model_dl::cancel();
}

#[tauri::command]
pub fn delete_model(id: String) -> Result<(), String> {
    if crate::model_dl::active_id().is_some() {
        return Err("A download is running".into());
    }
    crate::model_dl::delete(crate::models::find(&id));
    Ok(())
}
