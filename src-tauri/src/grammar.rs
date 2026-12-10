//! The hotkey action: copy the selection, fix it with the local model,
//! paste the result over the selection.
use crate::gector::Gector;
use crate::guard::{self, Verdict};
use crate::spell::Spell;
use crate::settings::Settings;
use crate::{active_app, llm, overlay, textio};
use arboard::Clipboard;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager};

static BUSY: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Debug)]
pub enum Engine {
    /// Local LLM through an OpenAI-compatible server (Ollama...). Fixes spelling too.
    Llm,
    /// GECToR tagger on ONNX Runtime: tens of ms, grammar only.
    Gector,
}

/// The GECToR model, loaded in the background at startup.
#[derive(Default)]
pub struct GectorState(pub Mutex<Option<Arc<Gector>>>);

/// The spell checker that runs before GECToR, loaded in the background at startup.
#[derive(Default)]
pub struct SpellState(pub Mutex<Option<Arc<Spell>>>);

pub fn set_status(app: &AppHandle, text: &str) {
    log::info!("{text}");
    if let Some(tray) = app.tray_by_id("main") {
        let _ = tray.set_tooltip(Some(format!("Gramdy - {text}")));
    }
}

/// Starts a grammar fix on a worker thread (never block the event loop:
/// keyboard injection hops to the main thread and waits for it).
pub fn trigger(app: AppHandle, engine: Engine) {
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        overlay::show(&app, overlay::Kind::Work, "ov_fixing", None);
        let (kind, key, status) = match run(&app, engine) {
            Ok(msg) if msg == "fixed" => (overlay::Kind::Ok, "ov_fixed", msg),
            Ok(msg) => (overlay::Kind::Info, overlay_key(&msg), msg),
            Err(e) => (overlay::Kind::Err, "ov_error", format!("error: {e}")),
        };
        set_status(&app, &status);
        overlay::show(&app, kind, key, None);
        BUSY.store(false, Ordering::SeqCst);
    });
}

/// Translation key (ui/i18n.js) for a result message.
fn overlay_key(msg: &str) -> &'static str {
    if msg.starts_with("kept original") {
        "ov_kept"
    } else if msg.starts_with("select some text") {
        "ov_select"
    } else if msg.starts_with("selection too long") {
        "ov_toolong"
    } else {
        "ov_unchanged"
    }
}

fn run(app: &AppHandle, engine: Engine) -> Result<String, String> {
    let settings: Settings = app
        .state::<Mutex<Settings>>()
        .lock()
        .map_err(|e| e.to_string())?
        .clone();

    let mut cb = Clipboard::new().map_err(|e| format!("clipboard unavailable: {e}"))?;
    let backup = textio::Backup::save(&mut cb);

    let result = fix_selection(app, &mut cb, &settings, engine);
    backup.restore(&mut cb);
    result
}

fn fix_selection(app: &AppHandle, cb: &mut Clipboard, settings: &Settings, engine: Engine) -> Result<String, String> {
    // Which app the text comes from (it still has the focus; the overlay never takes it).
    let profile = active_app::foreground_exe().and_then(|exe| settings.profile_for(&exe).cloned());
    log::info!("foreground app: {}", active_app::foreground_exe().unwrap_or_else(|| "unknown".into()));
    if let (Some(p), Engine::Llm) = (&profile, engine) {
        let label = if p.name.trim().is_empty() { p.exe.clone() } else { p.name.clone() };
        log::info!("using the app prompt \"{label}\" ({}{})", p.exe, if p.rewrite { ", free mode" } else { "" });
        overlay::show(app, overlay::Kind::Work, "ov_fixing", Some(&label));
    }
    set_status(app, "reading selection...");
    let Some(original) = textio::capture_selection(app, cb)? else {
        return Ok("select some text first".into());
    };
    if original.chars().count() > guard::MAX_CHARS {
        return Ok(format!("selection too long (max {} characters)", guard::MAX_CHARS));
    }

    set_status(app, &format!("fixing ({engine:?})..."));
    let started = std::time::Instant::now();
    let output = match engine {
        Engine::Llm => tauri::async_runtime::block_on(llm::fix(settings, &original, profile.as_ref().map(|p| llm::Extra { prompt: &p.prompt, rewrite: p.rewrite })))
            .map_err(|e| format!("{e:#}"))?,
        Engine::Gector => {
            let model = app
                .state::<GectorState>()
                .0
                .lock()
                .map_err(|e| e.to_string())?
                .clone()
                .ok_or("GECToR model is not loaded (check gector_dir in settings.json)")?;
            // GECToR does not fix spelling, so typos go through SymSpell first (if loaded).
            let spelled = match app.state::<SpellState>().0.lock().map_err(|e| e.to_string())?.clone() {
                Some(spell) if settings.spellcheck => spell.fix(&original).0,
                _ => original.clone(),
            };
            model.correct(&spelled).map_err(|e| format!("{e:#}"))?
        }
    };
    log::info!("{engine:?} answered in {} ms", started.elapsed().as_millis());

    let verdict = if profile.as_ref().is_some_and(|p| p.rewrite) && matches!(engine, Engine::Llm) {
        guard::check_free(&original, &output)
    } else {
        guard::check(&original, &output)
    };
    match verdict {
        Verdict::Accept(fixed) => {
            textio::paste_replace(app, cb, &fixed)?;
            Ok("fixed".into())
        }
        Verdict::Unchanged => Ok("no changes needed".into()),
        Verdict::Reject(why) => Ok(format!("kept original ({why})")),
    }
}
