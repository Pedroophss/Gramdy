mod active_app;
mod commands;
mod gector;
mod grammar;
mod guard;
mod input;
mod llm;
mod local_engine;
mod model_dl;
mod models;
mod overlay;
mod settings;
mod spell;
mod textio;

use settings::Settings;
use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, RunEvent, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

/// Tray menu entries: (open, config folder, quit) per language.
fn tray_labels(lang: &str) -> (&'static str, &'static str, &'static str) {
    match lang {
        "pt" => ("Abrir o Gramdy", "Abrir pasta de configuração", "Sair do Gramdy"),
        "es" => ("Abrir Gramdy", "Abrir carpeta de configuración", "Salir de Gramdy"),
        "fr" => ("Ouvrir Gramdy", "Ouvrir le dossier de configuration", "Quitter Gramdy"),
        "de" => ("Gramdy öffnen", "Konfigurationsordner öffnen", "Gramdy beenden"),
        "ru" => ("Открыть Gramdy", "Открыть папку настроек", "Выйти из Gramdy"),
        "zh" => ("打开 Gramdy", "打开配置文件夹", "退出 Gramdy"),
        "ja" => ("Gramdy を開く", "設定フォルダーを開く", "Gramdy を終了"),
        "hi" => ("Gramdy खोलें", "कॉन्फ़िग फ़ोल्डर खोलें", "Gramdy बंद करें"),
        "ar" => ("فتح Gramdy", "فتح مجلد الإعدادات", "إنهاء Gramdy"),
        _ => ("Open Gramdy", "Open config folder", "Quit Gramdy"),
    }
}

/// The tray menu items, kept so the language can change while the app runs.
struct TrayItems(MenuItem<tauri::Wry>, MenuItem<tauri::Wry>, MenuItem<tauri::Wry>);

pub fn apply_tray_language(app: &AppHandle, lang: &str) {
    if let Some(items) = app.try_state::<TrayItems>() {
        let (open, config, quit) = tray_labels(lang);
        let _ = items.0.set_text(open);
        let _ = items.1.set_text(config);
        let _ = items.2.set_text(quit);
    }
}

/// (Re)registers the global shortcuts from `settings`, replacing any registered before.
pub fn register_hotkeys(app: &AppHandle, settings: &Settings) -> Result<(), String> {
    let shortcuts = app.global_shortcut();
    shortcuts.unregister_all().map_err(|e| e.to_string())?;

    let mut hotkeys = vec![(settings.hotkey.clone(), grammar::Engine::Llm)];
    if settings.enable_gector {
        hotkeys.push((settings.hotkey_gector.clone(), grammar::Engine::Gector));
    }
    for (key, engine) in hotkeys {
        shortcuts
            .on_shortcut(key.as_str(), move |app, _shortcut, event| {
                // Act on release so the user's fingers are off the hotkey.
                if event.state() == ShortcutState::Released {
                    grammar::trigger(app.clone(), engine);
                }
            })
            .map_err(|e| {
                let why = e.to_string();
                if why.contains("recognize") {
                    format!("'{key}' is not a valid shortcut")
                } else {
                    format!("Could not register '{key}': {why}")
                }
            })?;
    }
    Ok(())
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_log::Builder::new().build())
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show_main_window(app)))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec!["--hidden"])))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::save_settings,
            commands::set_hotkeys_paused,
            commands::test_connection,
            commands::fix_text,
            commands::get_autostart,
            commands::set_autostart,
            commands::app_info,
            commands::open_config_folder,
            commands::default_prompt,
            commands::detect_app,
            commands::model_status,
            commands::download_model,
            commands::cancel_download,
            commands::delete_model,
        ])
        .on_window_event(|window, event| {
            // Closing the window keeps Gramdy running in the tray.
            if let (WindowEvent::CloseRequested { api, .. }, "main") = (event, window.label()) {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .setup(|app| {
            let handle = app.handle().clone();
            models::init(&handle);

            app.manage(input::EnigoState::new()?);
            let settings = settings::load(&handle);
            let gector_dir = settings::gector_path(&handle, &settings);
            let spell_dict = settings::spell_dict_path(&handle, &settings);
            let enable_gector = settings.enable_gector;
            let spellcheck = settings.spellcheck && enable_gector;
            app.manage(Mutex::new(settings.clone()));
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

            overlay::init(&handle);

            let (t_open, t_config, t_quit) = tray_labels(&settings.language);
            let open = MenuItem::with_id(app, "open", t_open, true, None::<&str>)?;
            let config = MenuItem::with_id(app, "config", t_config, true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", t_quit, true, None::<&str>)?;
            app.manage(TrayItems(open.clone(), config.clone(), quit.clone()));
            let menu = Menu::with_items(app, &[&open, &config, &quit])?;
            TrayIconBuilder::with_id("main")
                .icon(tauri::include_image!("icons/gramdy/32x32.png"))
                .tooltip("Gramdy")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                        show_main_window(tray.app_handle());
                    }
                })
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "open" => show_main_window(app),
                    "config" => commands::open_config_folder(app.clone()),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;

            // A big icon for the taskbar and Alt-Tab (the default is the 32 px one).
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_icon(tauri::include_image!("icons/gramdy/128x128@2x.png"));
            }

            // Started by "launch at login": stay in the tray.
            if std::env::args().any(|a| a == "--hidden") {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.hide();
                }
            }

            // Load the model into memory now so the first real fix is not a cold start.
            {
                let settings = settings.clone();
                let warm_handle = handle.clone();
                tauri::async_runtime::spawn(async move {
                    grammar::set_status(&warm_handle, "loading model...");
                    let msg = match llm::fix(&settings, "Hello.", None).await {
                        Ok(_) => format!("ready ({})", settings.hotkey),
                        Err(e) => format!("model server not reachable: {e:#}"),
                    };
                    grammar::set_status(&warm_handle, &msg);
                });
            }

            if let Err(e) = register_hotkeys(&handle, &settings) {
                grammar::set_status(&handle, &e);
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building Gramdy");

    // Tray app: keep running when every window is closed.
    app.run(|_app, event| {
        if let RunEvent::ExitRequested { api, code, .. } = event {
            if code.is_none() {
                api.prevent_exit();
            }
        }
    });
}
