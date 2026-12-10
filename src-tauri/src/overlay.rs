//! A small floating pill ("Fixing...") shown while a hotkey fix runs.
//! It never takes focus (so the paste still lands in the user's app) and ignores the mouse.
use std::sync::atomic::{AtomicU64, Ordering};
use crate::settings::Settings;
use std::sync::Mutex;
use tauri::{AppHandle, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder};

const LABEL: &str = "overlay";
const W: f64 = 260.0;
const H: f64 = 56.0;

static GEN: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy)]
pub enum Kind {
    Work,
    Ok,
    Info,
    Err,
}

impl Kind {
    fn js(self) -> &'static str {
        match self {
            Kind::Work => "work",
            Kind::Ok => "ok",
            Kind::Info => "info",
            Kind::Err => "err",
        }
    }
}

/// Creates the (hidden) overlay window once at startup.
pub fn init(app: &AppHandle) {
    let built = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("overlay.html".into()))
        .title("Gramdy overlay")
        .inner_size(W, H)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focusable(false)
        .focused(false)
        .visible(false)
        .build();
    match built {
        Ok(w) => {
            let _ = w.set_ignore_cursor_events(true);
        }
        Err(e) => log::warn!("overlay unavailable: {e}"),
    }
}

fn place(app: &AppHandle, w: &tauri::WebviewWindow) {
    let monitor = app
        .cursor_position()
        .ok()
        .and_then(|p| app.monitor_from_point(p.x, p.y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten());
    if let (Some(m), Ok(size)) = (monitor, w.outer_size()) {
        let area = m.work_area();
        let x = area.position.x + (area.size.width as i32 - size.width as i32) / 2;
        let y = area.position.y + area.size.height as i32 - size.height as i32 - (60.0 * m.scale_factor()) as i32;
        let _ = w.set_position(PhysicalPosition::new(x, y));
    }
}

/// Shows the translated message `key` (see ui/i18n.js), optionally followed by `arg`;
/// a non-working kind hides itself after a moment.
pub fn show(app: &AppHandle, kind: Kind, key: &str, arg: Option<&str>) {
    let Some(w) = app.get_webview_window(LABEL) else { return };
    let id = GEN.fetch_add(1, Ordering::SeqCst) + 1;
    let js = |v: &str| serde_json::to_string(v).unwrap_or_else(|_| "\"\"".into());
    let lang = app.try_state::<Mutex<Settings>>().and_then(|s| s.lock().ok().map(|s| s.language.clone())).unwrap_or_default();
    let arg_js = arg.map(js).unwrap_or_else(|| "null".into());
    place(app, &w);
    let _ = w.eval(format!("window.setLang({}); window.setState('{}', {}, {arg_js})", js(&lang), kind.js(), js(key)));
    let _ = w.show();
    if !matches!(kind, Kind::Work) {
        let secs = if matches!(kind, Kind::Ok) { 1100 } else { 2200 };
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(secs));
            if GEN.load(Ordering::SeqCst) == id {
                let _ = w.eval("window.hideNow()");
                std::thread::sleep(std::time::Duration::from_millis(200));
                if GEN.load(Ordering::SeqCst) == id {
                    let _ = w.hide();
                }
            }
        });
    }
}
