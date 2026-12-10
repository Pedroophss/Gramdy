mod gector;
mod grammar;
mod guard;
mod input;
mod llm;
mod settings;
mod spell;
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
            let hotkey_gector = settings.hotkey_gector.clone();
            let gector_dir = settings::gector_path(&handle, &settings);
            let spell_dict = settings::spell_dict_path(&handle, &settings);
            let enable_gector = settings.enable_gector;
            let spellcheck = settings.spellcheck && enable_gector;
            app.manage(Mutex::new(settings));
            app.manage(grammar::GectorState::default());
            app.manage(grammar::SpellState::default());

            if spellcheck {
                let handle = handle.clone();
                std::thread::spawn(move || match spell::Spell::load(&spell_dict) {
                    Ok(spell) => {
                        *handle.state::<grammar::SpellState>().0.lock().unwrap() = Some(std::sync::Arc::new(spell));
                        log::info!("spell dictionary loaded from {}", spell_dict.display());
                    }
                    Err(e) => log::warn!("spell checker not available: {e:#}"),
                });
            }

            // Load the GECToR model in the background (about a second).
            if enable_gector {
                let handle = handle.clone();
                std::thread::spawn(move || match gector::Gector::load(&gector_dir) {
                    Ok(model) => {
                        *handle.state::<grammar::GectorState>().0.lock().unwrap() = Some(std::sync::Arc::new(model));
                        log::info!("GECToR model loaded from {}", gector_dir.display());
                    }
                    Err(e) => log::warn!("GECToR not available: {e:#}"),
                });
            }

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

            // Load the model into memory now so the first real fix is not a cold start.
            if let Some(settings) = handle.try_state::<Mutex<settings::Settings>>() {
                let settings = settings.lock().map(|s| s.clone()).ok();
                if let Some(settings) = settings {
                    let warm_handle = handle.clone();
                    tauri::async_runtime::spawn(async move {
                        grammar::set_status(&warm_handle, "loading model...");
                        let msg = match llm::fix(&settings, "Hello.").await {
                            Ok(_) => format!("ready ({})", settings.hotkey),
                            Err(e) => format!("model server not reachable: {e:#}"),
                        };
                        grammar::set_status(&warm_handle, &msg);
                    });
                }
            }

            let mut hotkeys = vec![(hotkey, grammar::Engine::Llm)];
            if enable_gector {
                hotkeys.push((hotkey_gector, grammar::Engine::Gector));
            }
            for (key, engine) in hotkeys {
                let result = app.global_shortcut().on_shortcut(key.as_str(), move |app, _shortcut, event| {
                    // Act on release so the user's fingers are off the hotkey.
                    if event.state() == ShortcutState::Released {
                        grammar::trigger(app.clone(), engine);
                    }
                });
                if let Err(e) = result {
                    grammar::set_status(&handle, &format!("could not register '{key}': {e}"));
                }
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
