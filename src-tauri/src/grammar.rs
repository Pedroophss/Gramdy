//! The hotkey action: copy the selection, fix it with the local model,
//! paste the result over the selection.
use crate::guard::{self, Verdict};
use crate::settings::Settings;
use crate::{llm, textio};
use arboard::Clipboard;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

static BUSY: AtomicBool = AtomicBool::new(false);

pub fn set_status(app: &AppHandle, text: &str) {
    log::info!("{text}");
    if let Some(tray) = app.tray_by_id("main") {
        let _ = tray.set_tooltip(Some(format!("Gramdy - {text}")));
    }
}

/// Starts a grammar fix on a worker thread (never block the event loop:
/// keyboard injection hops to the main thread and waits for it).
pub fn trigger(app: AppHandle) {
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        let status = match run(&app) {
            Ok(msg) => msg,
            Err(e) => format!("error: {e}"),
        };
        set_status(&app, &status);
        BUSY.store(false, Ordering::SeqCst);
    });
}

fn run(app: &AppHandle) -> Result<String, String> {
    let settings: Settings = app
        .state::<Mutex<Settings>>()
        .lock()
        .map_err(|e| e.to_string())?
        .clone();

    let mut cb = Clipboard::new().map_err(|e| format!("clipboard unavailable: {e}"))?;
    let backup = textio::Backup::save(&mut cb);

    let result = fix_selection(app, &mut cb, &settings);
    backup.restore(&mut cb);
    result
}

fn fix_selection(app: &AppHandle, cb: &mut Clipboard, settings: &Settings) -> Result<String, String> {
    set_status(app, "reading selection...");
    let Some(original) = textio::capture_selection(app, cb)? else {
        return Ok("select some text first".into());
    };
    if original.chars().count() > guard::MAX_CHARS {
        return Ok(format!("selection too long (max {} characters)", guard::MAX_CHARS));
    }

    set_status(app, "fixing...");
    let output = tauri::async_runtime::block_on(llm::fix(settings, &original))
        .map_err(|e| format!("{e:#}"))?;

    match guard::check(&original, &output) {
        Verdict::Accept(fixed) => {
            textio::paste_replace(app, cb, &fixed)?;
            Ok("fixed".into())
        }
        Verdict::Unchanged => Ok("no changes needed".into()),
        Verdict::Reject(why) => Ok(format!("kept original ({why})")),
    }
}
