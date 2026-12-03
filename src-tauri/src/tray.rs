use std::sync::Mutex;

use tauri::menu::{Menu, MenuBuilder, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

const TRAY_ID: &str = "main";
static LAST_LANG: Mutex<Option<String>> = Mutex::new(None);

fn lang() -> String {
    crate::config::get()["language"]
        .as_str()
        .unwrap_or("ru")
        .to_string()
}

fn labels() -> (&'static str, &'static str, &'static str, &'static str) {
    if crate::config::get()["language"].as_str() == Some("en") {
        ("Settings", "Open menu", "Quit", "Slider — radial menu")
    } else {
        ("Настройки", "Открыть меню", "Выход", "Slider — круговое меню")
    }
}

pub fn show_settings(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("settings") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn build_menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let (settings_label, preview_label, quit_label, _) = labels();
    let settings = MenuItemBuilder::with_id("settings", settings_label).build(app)?;
    let preview = MenuItemBuilder::with_id("preview", preview_label).build(app)?;
    let quit = MenuItemBuilder::with_id("quit", quit_label).build(app)?;
    MenuBuilder::new(app)
        .items(&[&settings, &preview, &quit])
        .build()
}

/// The menu labels follow the interface language, so a language change in the
/// settings window has to rebuild them in place.
pub fn retitle(app: &AppHandle) {
    let current = lang();
    if let Ok(last) = LAST_LANG.lock() {
        if last.as_deref() == Some(current.as_str()) {
            return;
        }
    }
    let Ok(menu) = build_menu(app) else { return };
    let (_, _, _, tooltip) = labels();
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_menu(Some(menu));
        let _ = tray.set_tooltip(Some(tooltip));
        if let Ok(mut last) = LAST_LANG.lock() {
            *last = Some(current);
        }
    }
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let menu = build_menu(app)?;
    let (_, _, _, tooltip) = labels();

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .menu(&menu)
        .tooltip(tooltip)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "settings" => show_settings(app),
            "preview" => {
                crate::overlay::open(app, false);
            }
            "quit" => std::process::exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_settings(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    if let Ok(mut last) = LAST_LANG.lock() {
        *last = Some(lang());
    }
    Ok(())
}
