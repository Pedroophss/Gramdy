mod grammar;
mod guard;
mod input;
mod llm;
mod settings;
mod textio;

use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{Manager, RunEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tauri_plugin_opener::OpenerExt;

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_log::Builder::new().build())
        .plugin(tauri_plugin_single_instance::init(|_, _, _| {}))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            let handle = app.handle().clone();

            app.manage(input::EnigoState::new()?);
            let settings = settings::load(&handle);
            let hotkey = settings.hotkey.clone();
            app.manage(Mutex::new(settings));

            let open_config = MenuItem::with_id(app, "config", "Open config folder", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit Gramdy", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open_config, &quit])?;
            TrayIconBuilder::with_id("main")
                .icon(tauri::include_image!("icons/32x32.png"))
                .tooltip("Gramdy")
                .menu(&menu)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "config" => {
                        if let Some(dir) = settings::config_dir(app) {
                            let _ = app.opener().open_path(dir.to_string_lossy(), None::<&str>);
                        }
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;

            let result = app.global_shortcut().on_shortcut(hotkey.as_str(), |app, _shortcut, event| {
                // Act on release so the user's fingers are off the hotkey.
                if event.state() == ShortcutState::Released {
                    grammar::trigger(app.clone());
                }
            });
            match result {
                Ok(()) => grammar::set_status(&handle, &format!("ready ({hotkey})")),
                Err(e) => grammar::set_status(&handle, &format!("could not register '{hotkey}': {e}")),
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building Gramdy");

    // Tray app: keep running when there are no windows.
    app.run(|_app, event| {
        if let RunEvent::ExitRequested { api, code, .. } = event {
            if code.is_none() {
                api.prevent_exit();
            }
        }
    });
}
