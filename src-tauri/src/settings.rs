use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    /// Global shortcut for the LLM engine, e.g. "ctrl+shift+g".
    pub hotkey: String,
    /// Opt-in second engine: SymSpell + GECToR on `hotkey_gector` (fast, CPU, English-only).
    /// Off by default: it loads ~430 MB of model plus a dictionary at startup.
    pub enable_gector: bool,
    /// Global shortcut for the GECToR engine.
    pub hotkey_gector: String,
    /// Folder with the GECToR ONNX model. Empty = `<config dir>/models/gector-bert-en`.
    pub gector_dir: String,
    /// Fix obvious typos (SymSpell) before GECToR, which does not fix spelling.
    pub spellcheck: bool,
    /// SymSpell dictionary. Empty = `<config dir>/models/spell-en/frequency_dictionary_en_82_765.txt`.
    pub spell_dict: String,
    /// OpenAI-compatible base URL (Ollama, LM Studio, llama-server...).
    pub base_url: String,
    pub model: String,
    /// Optional; local servers ignore it.
    pub api_key: String,
    pub timeout_secs: u64,
    /// Custom system prompt for the model. Empty = the built-in default.
    pub system_prompt: String,
    /// Window language code ("en", "pt"...). Empty until the window picks the system language.
    pub language: String,
    /// "local" runs the model inside Gramdy; "http" talks to an OpenAI-compatible server (Ollama...).
    pub engine: String,
    /// Which downloaded model the local engine uses (see models.rs).
    pub model_id: String,
    /// Use the graphics card for the local engine when there is one.
    pub gpu: bool,
    /// Extra instructions for specific apps (matched by executable name).
    pub app_profiles: Vec<AppProfile>,
}

/// Extra instructions applied when the text comes from one app, e.g. "slack.exe".
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct AppProfile {
    pub name: String,
    pub exe: String,
    pub prompt: String,
    pub enabled: bool,
    /// Free mode: the profile prompt replaces the base instructions and the result is not
    /// limited to a minimal edit (rewrite, change tone, translate...).
    pub rewrite: bool,
}

impl Settings {
    /// The enabled profile whose executable matches `exe` (case-insensitive).
    pub fn profile_for(&self, exe: &str) -> Option<&AppProfile> {
        self.app_profiles
            .iter()
            .find(|p| p.enabled && !p.prompt.trim().is_empty() && p.exe.trim().eq_ignore_ascii_case(exe))
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hotkey: "ctrl+shift+g".into(),
            enable_gector: false,
            hotkey_gector: "ctrl+shift+h".into(),
            gector_dir: String::new(),
            spellcheck: true,
            spell_dict: String::new(),
            base_url: "http://127.0.0.1:11434/v1".into(),
            model: "qwen2.5:3b".into(),
            api_key: String::new(),
            timeout_secs: 60,
            system_prompt: String::new(),
            language: String::new(),
            engine: "local".into(),
            model_id: crate::models::DEFAULT_ID.into(),
            gpu: true,
            app_profiles: Vec::new(),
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
        // Editors (Notepad, PowerShell 5) may write a UTF-8 BOM; serde_json rejects it.
        Ok(text) => serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap_or_else(|e| {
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

pub fn gector_path(app: &AppHandle, settings: &Settings) -> PathBuf {
    if !settings.gector_dir.is_empty() {
        return PathBuf::from(&settings.gector_dir);
    }
    config_dir(app).unwrap_or_default().join("models").join("gector-bert-en")
}

pub fn spell_dict_path(app: &AppHandle, settings: &Settings) -> PathBuf {
    if !settings.spell_dict.is_empty() {
        return PathBuf::from(&settings.spell_dict);
    }
    config_dir(app)
        .unwrap_or_default()
        .join("models")
        .join("spell-en")
        .join("frequency_dictionary_en_82_765.txt")
}

/// Persists settings to `settings.json` in the config dir.
pub fn save(app: &AppHandle, settings: &Settings) -> Result<(), String> {
    let dir = config_dir(app).ok_or("no config directory")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("settings.json"), json).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_matches_exe_case_insensitively_and_only_when_enabled() {
        let mut s = Settings::default();
        s.app_profiles = vec![
            AppProfile { name: "Slack".into(), exe: "Slack.exe".into(), prompt: "Casual tone.".into(), enabled: true, rewrite: false },
            AppProfile { name: "Off".into(), exe: "off.exe".into(), prompt: "x".into(), enabled: false, rewrite: false },
            AppProfile { name: "Empty".into(), exe: "empty.exe".into(), prompt: "  ".into(), enabled: true, rewrite: false },
        ];
        assert_eq!(s.profile_for("slack.exe").map(|p| p.name.as_str()), Some("Slack"));
        assert!(s.profile_for("off.exe").is_none());
        assert!(s.profile_for("empty.exe").is_none());
        assert!(s.profile_for("code.exe").is_none());
    }

    #[test]
    fn system_prompt_is_custom_or_default_plus_extra() {
        let mut s = Settings::default();
        assert_eq!(crate::llm::build_system_prompt(&s, None), crate::llm::SYSTEM_PROMPT);
        assert!(crate::llm::build_system_prompt(&s, Some("Be brief.")).ends_with("Be brief."));
        s.system_prompt = "Custom.".into();
        assert_eq!(crate::llm::build_system_prompt(&s, Some(" ")), "Custom.");
    }
}
