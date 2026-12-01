#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod config;
mod hooks;
mod icons;
mod overlay;
mod sys;
mod tray;

use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager, WindowEvent};

#[tauri::command]
fn get_config() -> Value {
    config::get()
}

#[tauri::command]
fn save_config(app: AppHandle, cfg: Value) -> Result<(), String> {
    config::set(cfg.clone())?;
    hooks::apply_config(&cfg);
    let auto = cfg["behavior"]["autostart"].as_bool().unwrap_or(false);
    sys::apply_autostart(auto)?;
    let _ = app.emit_to("overlay", "config-changed", cfg);
    Ok(())
}

#[tauri::command]
fn reset_config(app: AppHandle) -> Result<Value, String> {
    let value = config::reset()?;
    hooks::apply_config(&value);
    sys::apply_autostart(value["behavior"]["autostart"].as_bool().unwrap_or(false))?;
    let _ = app.emit_to("overlay", "config-changed", value.clone());
    Ok(value)
}

#[tauri::command]
fn get_status() -> Value {
    json!({
        "version": env!("CARGO_PKG_VERSION"),
        "autostart": sys::autostart_enabled(),
        "configPath": config::file().to_string_lossy(),
        "fullscreen": sys::is_fullscreen(),
        "enabled": config::get()["enabled"].as_bool().unwrap_or(true),
    })
}

#[tauri::command]
fn preview_menu(app: AppHandle) {
    overlay::open(&app, true);
}

#[tauri::command]
fn menu_closed(app: AppHandle) {
    overlay::hide_now(&app);
}

#[tauri::command]
fn execute_action(action: Value) -> Result<(), String> {
    actions::execute(&action)
}

#[tauri::command]
fn icon_data_url(path: String) -> Option<String> {
    icons::for_path(&path)
}

#[tauri::command]
async fn pick_path(app: AppHandle, kind: String) -> Option<String> {
    use tauri_plugin_dialog::DialogExt;
    let builder = app.dialog().file();
    let picked = if kind == "folder" {
        builder.blocking_pick_folder()
    } else {
        builder.blocking_pick_file()
    };
    picked
        .and_then(|p| p.into_path().ok())
        .map(|p| p.to_string_lossy().to_string())
}

#[tauri::command]
fn open_config_dir() -> Result<(), String> {
    let dir = config::dir();
    let _ = std::fs::create_dir_all(&dir);
    sys::open_path(&dir.to_string_lossy())
}

#[tauri::command]
fn quit_app() {
    std::process::exit(0);
}

#[tauri::command]
fn log_js(msg: String) {
    config::log(&format!("js: {msg}"));
}

fn run() {
    if std::env::args().any(|a| a == "--fsreport") {
        config::log(&format!("fsreport: {}", sys::report()));
        return;
    }

    if sys::already_running() {
        sys::notify_existing();
        return;
    }

    let first_run = config::init();
    let cfg = config::get();
    hooks::apply_config(&cfg);
    let _ = sys::apply_autostart(cfg["behavior"]["autostart"].as_bool().unwrap_or(false));
    let hidden = std::env::args().any(|a| a == "--hidden");

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            get_config,
            save_config,
            reset_config,
            get_status,
            preview_menu,
            menu_closed,
            execute_action,
            icon_data_url,
            pick_path,
            open_config_dir,
            quit_app,
            log_js
        ])
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "settings" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .setup(move |app| {
            let handle = app.handle().clone();
            if let Err(e) = overlay::create(&handle) {
                config::log(&format!("overlay create: {e}"));
            }
            if let Err(e) = tray::create(&handle) {
                config::log(&format!("tray: {e}"));
            }
            hooks::install(handle.clone());
            sys::install_show_listener(handle.clone());

            if std::env::args().any(|a| a == "--demo") {
                overlay::demo(&handle);
            }

            if first_run || !hidden {
                if let Some(w) = app.get_webview_window("settings") {
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("slider failed to start");
}

fn main() {
    run();
}
