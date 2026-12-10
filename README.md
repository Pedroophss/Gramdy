# Gramdy

Grammarly + [Handy](https://github.com/cjpais/Handy): select text in any app, press a global hotkey, and a **local** model fixes the English grammar in place.

## How it works
1. Hotkey (default `Ctrl+Shift+G`) fires on key release.
2. Gramdy copies the current selection (simulated Ctrl+C, clipboard restored afterwards).
3. A local OpenAI-compatible server (Ollama, LM Studio, llama-server) proofreads it at temperature 0.
4. A guard rejects output that is not a minimal edit (chatter, rewrites, changed line breaks); then the fix is pasted over the selection.

It lives in the system tray. Settings are in `settings.json` (tray menu -> Open config folder): `hotkey`, `base_url`, `model`, `api_key`, `timeout_secs`.

## Run
Needs Rust (stable) and the MSVC C++ build tools on Windows. Start a local model server first, e.g. `ollama pull qwen2.5:3b`.

```
cd src-tauri
cargo run
cargo test --lib
```

## Status
Early prototype (Windows first). Planned: embedded models (GECToR/CoEdIT/small GGUF) with optional GPU, diff overlay, settings UI.

Derived from Handy (MIT); see `NOTICE.md`.
