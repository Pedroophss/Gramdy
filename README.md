# Gramdy

Grammarly + [Handy](https://github.com/cjpais/Handy): select text in any app, press a global hotkey, and a **local** model fixes the English grammar in place.

## How it works
1. Hotkey (default `Ctrl+Shift+G`) fires on key release.
2. Gramdy copies the current selection (simulated Ctrl+C, clipboard restored afterwards).
3. A local OpenAI-compatible server (Ollama, LM Studio, llama-server) proofreads it at temperature 0.
4. A guard rejects output that is not a minimal edit (chatter, rewrites, changed line breaks); then the fix is pasted over the selection.

The local LLM is the main engine. A second, opt-in engine (`"enable_gector": true`) is available on its own hotkey for comparison:

| Hotkey | Engine | Notes |
|---|---|---|
| `Ctrl+Shift+G` | Local LLM (Ollama `qwen2.5:3b`) | ~200 ms on GPU, fixes spelling too, may over-edit (guarded) |
| `Ctrl+Shift+H` | SymSpell + GECToR (ONNX, CPU) | ~15-60 ms; SymSpell fixes obvious typos first (GECToR does no spelling), GECToR never paraphrases |

GECToR model: [`proofbird/gector-bert-en`](https://huggingface.co/proofbird/gector-bert-en) v2.3.0 (Apache-2.0, ~430 MB). Put its files in `models/gector-bert-en` and set `gector_dir` in `settings.json`
(default: `<config dir>/models/gector-bert-en`).
Spelling uses SymSpell's [`frequency_dictionary_en_82_765.txt`](https://github.com/wolfgarbe/SymSpell) (MIT) in `models/spell-en` (`spell_dict`, toggle with `spellcheck`). It skips names, acronyms, URLs, e-mails and short words.

It lives in the system tray. Click the tray icon (or launch Gramdy again) to open the window: **Try it** (paste text, see the corrections highlighted), **Settings** (shortcut, model server, launch at login) and **About**. Closing the window keeps Gramdy running in the tray. Settings are in `settings.json` (tray menu -> Open config folder): `hotkey`, `hotkey_gector`, `gector_dir`, `base_url`, `model`, `api_key`, `timeout_secs`.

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
