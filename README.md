<p align="center">
  <img src="src-tauri/ui/gramdy-logo.png" width="96" alt="Gramdy logo">
</p>

<h1 align="center">Gramdy</h1>

<p align="center">
  <b>Grammarly + <a href="https://github.com/cjpais/Handy">Handy</a>.</b><br>
  Select text in any app, press a hotkey, and a model running <i>on your own computer</i> fixes your English in place.
</p>

<p align="center">
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-black"></a>
  <img alt="Windows" src="https://img.shields.io/badge/platform-Windows-black">
  <img alt="Tauri 2" src="https://img.shields.io/badge/built%20with-Tauri%202%20%2B%20Rust-black">
</p>

<p align="center"><img src="docs/try.png" alt="Gramdy fixing a sentence, with the changes highlighted"></p>

## Why

Grammar checkers send everything you type to someone else's server. Gramdy keeps it on your machine:
a small local model proofreads the text, and nothing leaves your computer.

- **Works everywhere.** Slack, your browser, Word, a code editor: select, press the shortcut, done.
- **Private and free.** Runs on [Ollama](https://ollama.com), LM Studio or any OpenAI-compatible local server.
- **Fast.** About 200 ms for a sentence on a laptop GPU (RTX 3050 Ti, `qwen2.5:3b`).
- **Minimal edits.** A guard rejects chatter, rewrites and changed line breaks, so your text keeps your voice.
- **Your rules.** Edit the instructions sent to the model, and add prompts per app (casual in Slack, formal in Outlook).
- **Free mode.** For a given app the model can instead rewrite, change tone or translate.
- **10 interface languages.** English, 中文, हिन्दी, Español, Français, العربية, Português, Русский, 日本語, Deutsch.

> Corrections are English only for now.

## How it works

1. The global hotkey (default `Ctrl+Shift+G`) fires.
2. Gramdy copies the current selection (a simulated `Ctrl+C`; your clipboard is restored afterwards).
3. A local OpenAI-compatible server proofreads it at temperature 0.
4. The guard checks that the answer is a minimal edit, then the fix is pasted over your selection.

A small "Fixing…" pill appears at the bottom of the screen while it works. It never takes focus, so the paste lands where you were typing.

## Screenshots

| Settings | About |
|---|---|
| <img src="docs/settings.png" alt="Settings page"> | <img src="docs/about.png" alt="About page"> |

## Get started

You need Windows 10/11, [Rust](https://rustup.rs) (stable) with the MSVC C++ build tools, and a local model server.

```powershell
# 1. a local model
ollama pull qwen2.5:3b

# 2. run Gramdy
git clone https://github.com/Pedroophss/Gramdy.git
cd Gramdy/src-tauri
cargo run
```

Gramdy lives in the system tray. Click the tray icon (or launch it again) to open the window:

- **Try it**: paste text and see the corrections highlighted.
- **Settings**: shortcut, language, model server, prompt, per-app prompts, launch at login.
- **About**.

Closing the window keeps Gramdy running in the tray. Settings are saved to `settings.json` (tray menu → *Open config folder*).

### Per-app prompts

Settings → *App prompts* adds extra instructions for text that comes from a specific program (matched by its executable name, and a **Detect** button finds it for you). With **Free mode** on, those instructions replace the grammar ones entirely.

### Optional: fast engine (GECToR)

A second, opt-in engine on its own hotkey (`Ctrl+Shift+H`, enable it in Settings → Experimental): SymSpell + GECToR running as ONNX on the CPU in ~15–60 ms. It fixes grammar and obvious typos, with fewer corrections than the LLM and no paraphrasing.

| Engine | Notes |
|---|---|
| Local LLM (main) | Fixes spelling and grammar; may over-edit, so it is guarded |
| SymSpell + GECToR | Very fast, conservative; needs the model files below |

Download [`proofbird/gector-bert-en`](https://huggingface.co/proofbird/gector-bert-en) (Apache-2.0, ~430 MB) into `models/gector-bert-en` and set `gector_dir` in `settings.json`. Spelling uses SymSpell's [`frequency_dictionary_en_82_765.txt`](https://github.com/wolfgarbe/SymSpell) in `models/spell-en`.

## Develop

```powershell
cd src-tauri
cargo test --lib     # unit tests
cargo build          # the UI in src-tauri/ui is embedded at build time
```

The interface is plain HTML/CSS/JS in `src-tauri/ui` (no build step). Opening `ui/index.html` through any static server shows it with a mock backend, which is handy for design work. Translations live in `ui/i18n.js`; to add a language, add its name to `LANGS` and a dictionary to `STRINGS` (missing keys fall back to English), plus a row in `tray_labels` in `src/lib.rs`.

## Status

Early, Windows first. Ideas: embedded models (GECToR / CoEdIT / small GGUF) with optional GPU, macOS and Linux, more correction languages.

## Contributing

Issues and pull requests are welcome.

## License

[MIT](LICENSE). Gramdy is derived from [Handy](https://github.com/cjpais/Handy) by CJ Pais (MIT); see [NOTICE.md](NOTICE.md) for credits and third-party licenses. The notebook look uses the *Crossing Ink* font (SIL OFL).
