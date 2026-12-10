use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    /// Global shortcut, e.g. "ctrl+shift+g".
    pub hotkey: String,
    /// OpenAI-compatible base URL (Ollama, LM Studio, llama-server...).
    pub base_url: String,
    pub model: String,
    /// Optional; local servers ignore it.
    pub api_key: String,
    pub timeout_secs: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hotkey: "ctrl+shift+g".into(),
            base_url: "http://127.0.0.1:11434/v1".into(),
            model: "qwen2.5:3b".into(),
            api_key: String::new(),
            timeout_secs: 60,
        }
    }
}

pub fn config_dir(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok()
}

/// Loads settings.json, writing the defaults on first run so it can be edited.
pub fn load(app: &AppHandle) -> Settings {
    let Some(dir) = config_dir(app) else {
        return Settings::default();
    };
    let path = dir.join("settings.json");
    match std::fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_else(|e| {
            log::warn!("Invalid {}: {e}; using defaults", path.display());
            Settings::default()
        }),
        Err(_) => {
            let s = Settings::default();
            let _ = std::fs::create_dir_all(&dir);
            if let Ok(json) = serde_json::to_string_pretty(&s) {
                let _ = std::fs::write(&path, json);
            }
            s
        }
    }
}
