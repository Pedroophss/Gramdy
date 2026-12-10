//! Reading the current selection and writing text back into the focused app,
//! through the clipboard (restored afterwards). Pattern adapted from Handy's
//! `clipboard.rs`, which only had the paste half.
use crate::input::{self, EnigoState};
use arboard::{Clipboard, ImageData};
use enigo::Enigo;
use std::sync::mpsc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

/// Runs `f` with the shared Enigo on the main thread (macOS keyboard APIs need
/// it) and waits for the result. Never call this from the main thread.
fn with_enigo<T: Send + 'static>(
    app: &AppHandle,
    f: impl FnOnce(&mut Enigo) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let (tx, rx) = mpsc::sync_channel(1);
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let result = (|| {
            let state = handle
                .try_state::<EnigoState>()
                .ok_or("keyboard injection is not initialized")?;
            let mut enigo = state.0.lock().map_err(|e| format!("lock error: {e}"))?;
            f(&mut enigo)
        })();
        let _ = tx.send(result);
    })
    .map_err(|e| format!("could not reach the main thread: {e}"))?;
    rx.recv().map_err(|_| "main thread dropped the request".to_string())?
}

/// What the clipboard held before we touched it.
pub enum Backup {
    Text(String),
    Image(ImageData<'static>),
    Empty,
}

impl Backup {
    pub fn save(cb: &mut Clipboard) -> Self {
        if let Ok(text) = cb.get_text() {
            if !text.is_empty() {
                return Backup::Text(text);
            }
        }
        match cb.get_image() {
            Ok(img) => Backup::Image(img),
            Err(_) => Backup::Empty,
        }
    }

    pub fn restore(self, cb: &mut Clipboard) {
        let _ = match self {
            Backup::Text(t) => cb.set_text(t),
            Backup::Image(i) => cb.set_image(i),
            Backup::Empty => cb.clear(),
        };
    }
}

/// Copies the current selection of the focused app and returns it, or `None`
/// when nothing is selected. The clipboard is left holding the selection:
/// the caller restores `backup` when done.
pub fn capture_selection(app: &AppHandle, cb: &mut Clipboard) -> Result<Option<String>, String> {
    // Sentinel: lets us tell "nothing selected" from "selection equals old clipboard".
    let sentinel = format!(
        "\u{200b}gramdy-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    );
    cb.set_text(sentinel.clone()).map_err(|e| format!("clipboard write failed: {e}"))?;

    with_enigo(app, |enigo| {
        input::release_hotkey_modifiers(enigo);
        std::thread::sleep(Duration::from_millis(30));
        input::send_copy_ctrl_c(enigo, 30)
    })?;

    let deadline = Instant::now() + Duration::from_millis(700);
    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(25));
        if let Ok(text) = cb.get_text() {
            if text != sentinel {
                return Ok(Some(text));
            }
        }
    }
    Ok(None)
}

/// Pastes `text` over the (still active) selection of the focused app.
pub fn paste_replace(app: &AppHandle, cb: &mut Clipboard, text: &str) -> Result<(), String> {
    cb.set_text(text.to_string()).map_err(|e| format!("clipboard write failed: {e}"))?;
    std::thread::sleep(Duration::from_millis(50));
    with_enigo(app, |enigo| input::send_paste_ctrl_v(enigo, 50))?;
    // Give the target app time to read the clipboard before we restore it.
    std::thread::sleep(Duration::from_millis(250));
    Ok(())
}
