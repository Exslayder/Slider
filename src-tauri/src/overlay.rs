use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use serde_json::json;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST};

use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetWindowLongPtrW, SetCursorPos, SetWindowLongPtrW, GWL_EXSTYLE,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

use crate::{config, sys};

static OPEN: AtomicBool = AtomicBool::new(false);
static READY: AtomicBool = AtomicBool::new(false);
static GEN: AtomicU64 = AtomicU64::new(0);
static STREAMING: AtomicBool = AtomicBool::new(false);
static DEMO: AtomicBool = AtomicBool::new(false);
static HOLD_OPEN: AtomicBool = AtomicBool::new(false);
static ORIGIN: Mutex<(i32, i32)> = Mutex::new((0, 0));
static PENDING: Mutex<Option<serde_json::Value>> = Mutex::new(None);

pub fn is_open() -> bool {
    OPEN.load(Ordering::SeqCst)
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let win = WebviewWindowBuilder::new(app, "overlay", WebviewUrl::App("overlay.html".into()))
        .title("SliderOverlay")
        .inner_size(320.0, 320.0)
        .position(-30000.0, -30000.0)
        .transparent(true)
        .decorations(false)
        .resizable(false)
        .shadow(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .focused(false)
        .visible(false)
        .build()?;

    let _ = win.set_ignore_cursor_events(true);

    if let Ok(hwnd) = win.hwnd() {
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let extra = WS_EX_NOACTIVATE.0 as isize | WS_EX_TOOLWINDOW.0 as isize;
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | extra);
        }
    }
    Ok(())
}

fn clamp(v: i32, lo: i32, hi: i32) -> i32 {
    if hi < lo {
        (lo + hi) / 2
    } else {
        v.max(lo).min(hi)
    }
}

fn has_actions(cfg: &serde_json::Value) -> bool {
    cfg.pointer("/ring/slots")
        .and_then(|v| v.as_array())
        .map(|slots| {
            slots.iter().any(|s| {
                !s.get("target")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .is_empty()
            })
        })
        .unwrap_or(false)
}

fn deliver(app: &AppHandle, payload: serde_json::Value) {
    if READY.load(Ordering::SeqCst) {
        let _ = app.emit_to("overlay", "menu", payload);
    } else if let Ok(mut slot) = PENDING.lock() {
        // The page is still loading; hand the payload over on "overlay_ready".
        *slot = Some(payload);
    }
}

/// Called by the overlay page once its event listeners are registered.
pub fn ready(app: &AppHandle) {
    READY.store(true, Ordering::SeqCst);
    let pending = PENDING.lock().ok().and_then(|mut p| p.take());
    if let Some(payload) = pending {
        let _ = app.emit_to("overlay", "menu", payload);
    }
}

pub fn open(app: &AppHandle, force: bool) -> bool {
    if OPEN.swap(true, Ordering::SeqCst) {
        return false;
    }
    let cfg = config::get();

    if !has_actions(&cfg) {
        OPEN.store(false, Ordering::SeqCst);
        return false;
    }

    if !force {
        if !cfg["enabled"].as_bool().unwrap_or(true) {
            OPEN.store(false, Ordering::SeqCst);
            return false;
        }
        if cfg["behavior"]["disableInFullscreen"].as_bool().unwrap_or(true)
            && sys::is_fullscreen_at(sys::cursor_point())
        {
            OPEN.store(false, Ordering::SeqCst);
            return false;
        }
    }

    let win = match app.get_webview_window("overlay") {
        Some(w) => w,
        None => {
            OPEN.store(false, Ordering::SeqCst);
            return false;
        }
    };

    let gen = GEN.fetch_add(1, Ordering::SeqCst) + 1;

    unsafe {
        let mut pt = POINT::default();
        if GetCursorPos(&mut pt).is_err() {
            pt = POINT { x: 0, y: 0 };
        }
        let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(mon, &mut mi).as_bool() {
            OPEN.store(false, Ordering::SeqCst);
            return false;
        }

        let left = mi.rcMonitor.left;
        let top = mi.rcMonitor.top;
        let mw = (mi.rcMonitor.right - left).max(64);
        let mh = (mi.rcMonitor.bottom - top).max(64);

        let scale = win.scale_factor().unwrap_or(1.0).max(0.5);
        let ring_scale = cfg["appearance"]["ringScale"]
            .as_f64()
            .unwrap_or(1.0)
            .clamp(0.5, 2.0);
        let radius = cfg["appearance"]["radius"]
            .as_f64()
            .unwrap_or(152.0)
            .max(80.0)
            * ring_scale;
        let icon = cfg["appearance"]["iconSize"]
            .as_f64()
            .unwrap_or(40.0)
            .clamp(26.0, 100.0)
            * ring_scale;
        // Tiles stick out half an icon size, the title adds some air above.
        let pad = ((radius + icon * 0.55 + 56.0) * scale) as i32;

        let cx = clamp(pt.x, left + pad, left + mw - pad);
        let cy = clamp(pt.y, top + pad, top + mh - pad);
        if let Ok(mut origin) = ORIGIN.lock() {
            *origin = (left, top);
        }

        let _ = win.set_position(PhysicalPosition::new(left, top));
        let _ = win.set_size(PhysicalSize::new(mw as u32, mh as u32));
        let _ = win.show();
        let _ = win.set_always_on_top(true);

        let payload = json!({
            "cx": cx - left,
            "cy": cy - top,
            "monW": mw,
            "monH": mh,
            "scale": scale,
            "config": cfg,
        });
        deliver(app, payload);
    }

    let _ = gen;
    start_stream(app.clone());
    true
}

pub fn hide_now(app: &AppHandle) {
    OPEN.store(false, Ordering::SeqCst);
    if let Some(w) = app.get_webview_window("overlay") {
        let _ = w.hide();
    }
}

fn fallback_hide(app: &AppHandle) {
    let gen = GEN.load(Ordering::SeqCst);
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(450));
        if is_open() && GEN.load(Ordering::SeqCst) == gen {
            hide_now(&app);
        }
    });
}

pub fn release(app: &AppHandle) {
    if !is_open() || HOLD_OPEN.load(Ordering::Relaxed) {
        return;
    }
    let _ = app.emit_to("overlay", "release", ());
    fallback_hide(app);
}

pub fn dismiss(app: &AppHandle) {
    if !is_open() || HOLD_OPEN.load(Ordering::Relaxed) {
        return;
    }
    let _ = app.emit_to("overlay", "dismiss", ());
    fallback_hide(app);
}

fn start_stream(app: AppHandle) {
    if STREAMING.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        let mut last = (i32::MIN, i32::MIN);
        let mut tick = 0u32;
        while is_open() {
            let (ox, oy) = ORIGIN.lock().map(|g| *g).unwrap_or((0, 0));
            unsafe {
                let mut p = POINT::default();
                if GetCursorPos(&mut p).is_ok() && (p.x, p.y) != last {
                    last = (p.x, p.y);
                    let _ = app.emit_to(
                        "overlay",
                        "cursor",
                        json!({ "x": p.x - ox, "y": p.y - oy }),
                    );
                }
            }
            tick = tick.wrapping_add(1);
            if tick % 40 == 0 {
                let cfg = config::get();
                if cfg["behavior"]["disableInFullscreen"].as_bool().unwrap_or(true)
                    && !DEMO.load(Ordering::Relaxed)
                    && sys::is_fullscreen_at(sys::cursor_point())
                {
                    let _ = app.emit_to("overlay", "dismiss", ());
                    hide_now(&app);
                }
            }
            std::thread::sleep(Duration::from_millis(6));
        }
        STREAMING.store(false, Ordering::SeqCst);
    });
}

/// Test hook: `slider.exe --demo` opens the menu and moves the cursor to the
/// upper-right sector, so the animation can be inspected without user input.
pub fn demo(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(1500));
        DEMO.store(true, Ordering::SeqCst);
        HOLD_OPEN.store(true, Ordering::SeqCst);
        if !open(&app, true) {
            DEMO.store(false, Ordering::SeqCst);
            HOLD_OPEN.store(false, Ordering::SeqCst);
            return;
        }
        std::thread::sleep(Duration::from_millis(700));
        unsafe {
            let mut p = POINT::default();
            if GetCursorPos(&mut p).is_ok() {
                let _ = SetCursorPos(p.x + 96, p.y - 118);
            }
        }
        std::thread::sleep(Duration::from_secs(8));
        HOLD_OPEN.store(false, Ordering::SeqCst);
        DEMO.store(false, Ordering::SeqCst);
        dismiss(&app);
    });
}
