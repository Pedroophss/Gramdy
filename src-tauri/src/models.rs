//! Catalog of the models Gramdy can download and run itself (GGUF, pinned to a repo commit).
use std::path::PathBuf;
use std::sync::OnceLock;
use tauri::{AppHandle, Manager};

static DIR: OnceLock<PathBuf> = OnceLock::new();

/// Remembers the app data folder (call once at startup).
pub fn init(app: &AppHandle) {
    let dir = app.path().app_data_dir().unwrap_or_else(|_| PathBuf::from(".")).join("models");
    let _ = DIR.set(dir);
}

pub struct ModelInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub file: &'static str,
    pub url: &'static str,
    pub size: u64,
    pub sha256: &'static str,
    pub license: &'static str,
    /// Qwen3 thinks by default; an empty think block switches that off.
    pub thinking_model: bool,
}

pub const CATALOG: &[ModelInfo] = &[
    ModelInfo {
        id: "qwen2.5-1.5b",
        name: "Qwen2.5 1.5B (fast)",
        description: "Small and quick, fine for everyday corrections.",
        file: "qwen2.5-1.5b-instruct-q4_k_m.gguf",
        url: "https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF/resolve/91cad51170dc346986eccefdc2dd33a9da36ead9/qwen2.5-1.5b-instruct-q4_k_m.gguf",
        size: 1_117_320_736,
        sha256: "6a1a2eb6d15622bf3c96857206351ba97e1af16c30d7a74ee38970e434e9407e",
        license: "Apache-2.0",
        thinking_model: false,
    },
    ModelInfo {
        id: "qwen3-4b",
        name: "Qwen3 4B (better quality)",
        description: "Larger and more accurate, especially for other languages. Needs more memory.",
        file: "Qwen3-4B-Q4_K_M.gguf",
        url: "https://huggingface.co/Qwen/Qwen3-4B-GGUF/resolve/bc640142c66e1fdd12af0bd68f40445458f3869b/Qwen3-4B-Q4_K_M.gguf",
        size: 2_497_280_256,
        sha256: "7485fe6f11af29433bc51cab58009521f205840f5b4ae3a32fa7f92e8534fdf5",
        license: "Apache-2.0",
        thinking_model: true,
    },
];

pub const DEFAULT_ID: &str = "qwen2.5-1.5b";

pub fn find(id: &str) -> &'static ModelInfo {
    CATALOG.iter().find(|m| m.id == id).unwrap_or(&CATALOG[0])
}

pub fn models_dir() -> PathBuf {
    DIR.get().cloned().unwrap_or_else(|| PathBuf::from("models"))
}

pub fn path(m: &ModelInfo) -> PathBuf {
    models_dir().join(m.file)
}

/// A finished download only exists under its final name once its checksum matched.
pub fn is_ready(m: &ModelInfo) -> bool {
    std::fs::metadata(path(m)).map(|md| md.len() == m.size).unwrap_or(false)
}
