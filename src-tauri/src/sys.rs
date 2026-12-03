use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, OpenEventW, OpenProcess, QueryFullProcessImageNameW,
    SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

static MUTEX: OnceLock<isize> = OnceLock::new();
static SHOW_EVENT: OnceLock<isize> = OnceLock::new();
static LAST_FULLSCREEN: AtomicBool = AtomicBool::new(false);
static AUTOSTART_STATE: Mutex<Option<bool>> = Mutex::new(None);

const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn expand(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '%' {
            if let Some(end) = chars[i + 1..].iter().position(|c| *c == '%') {
                let name: String = chars[i + 1..i + 1 + end].iter().collect();
                if let Ok(v) = std::env::var(&name) {
                    out.push_str(&v);
                    i = i + end + 2;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

pub fn already_running() -> bool {
    unsafe {
        let name = wide("Local\\Slider.SingleInstance");
        match CreateMutexW(None, true.into(), PCWSTR(name.as_ptr())) {
            Ok(h) => {
                let exists = GetLastError() == ERROR_ALREADY_EXISTS;
                if !exists {
                    let _ = MUTEX.set(h.0 as isize);
                }
                exists
            }
            Err(_) => false,
        }
    }
}

fn reg(args: &[&str]) -> bool {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("reg")
        .args(args)
        .creation_flags(0x0800_0000)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn autostart_enabled() -> bool {
    reg(&["query", RUN_KEY, "/v", "Slider"])
}

pub fn set_autostart(on: bool) -> Result<(), String> {
    if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let value = format!("\"{}\"", exe.display());
        if reg(&["add", RUN_KEY, "/v", "Slider", "/t", "REG_SZ", "/d", &value, "/f"]) {
            Ok(())
        } else {
            Err("не удалось записать автозапуск в реестр".into())
        }
    } else if reg(&["delete", RUN_KEY, "/v", "Slider", "/f"]) || !autostart_enabled() {
        Ok(())
    } else {
        Err("не удалось удалить автозапуск".into())
    }
}

pub fn apply_autostart(desired: bool) -> Result<(), String> {
    // Settings are saved on every edit; skip the registry query when nothing
    // changed since the last apply.
    if let Ok(last) = AUTOSTART_STATE.lock() {
        if *last == Some(desired) {
            return Ok(());
        }
    }
    let result = if autostart_enabled() != desired {
        set_autostart(desired)
    } else {
        Ok(())
    };
    if result.is_ok() {
        if let Ok(mut last) = AUTOSTART_STATE.lock() {
            *last = Some(desired);
        }
    }
    result
}

pub fn open_path(path: &str) -> Result<(), String> {
    let op = wide("open");
    let file = wide(path);
    unsafe {
        let r = ShellExecuteW(
            None,
            PCWSTR(op.as_ptr()),
            PCWSTR(file.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
        if r.0 as isize > 32 {
            Ok(())
        } else {
            Err(format!("не удалось открыть: {path}"))
        }
    }
}

fn class_of(hwnd: HWND) -> String {
    unsafe {
        let mut buf = [0u16; 128];
        let n = GetClassNameW(hwnd, &mut buf);
        String::from_utf16_lossy(&buf[..n.max(0) as usize]).to_lowercase()
    }
}

fn process_name(hwnd: HWND) -> String {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return String::new();
        }
        let process = match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            Ok(p) => p,
            Err(_) => return String::new(),
        };
        let mut buf = [0u16; 512];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut size,
        )
        .is_ok();
        let _ = CloseHandle(process);
        if !ok {
            return String::new();
        }
        let path = String::from_utf16_lossy(&buf[..size as usize]);
        path.rsplit('\\').next().unwrap_or("").to_lowercase()
    }
}

// Ported from wattpill: the shell itself is never a fullscreen app, our own
// windows never count, and a maximized window is not fullscreen even though its
// frame may reach the monitor edges.
unsafe fn foreground_covers(target: HMONITOR) -> bool {
    if target.0.is_null() {
        return false;
    }
    let fg = GetForegroundWindow();
    if fg.0.is_null() {
        return false;
    }
    let mut root = GetAncestor(fg, GA_ROOT);
    if root.0.is_null() {
        root = fg;
    }

    let mut pid = 0u32;
    GetWindowThreadProcessId(root, Some(&mut pid));
    if pid == std::process::id() {
        return false;
    }
    if !IsWindowVisible(root).as_bool() || IsIconic(root).as_bool() {
        return false;
    }

    let mut cloaked = 0u32;
    let _ = DwmGetWindowAttribute(
        root,
        DWMWA_CLOAKED,
        &mut cloaked as *mut _ as *mut _,
        std::mem::size_of::<u32>() as u32,
    );
    if cloaked != 0 {
        return false;
    }

    let class = class_of(root);
    if matches!(
        class.as_str(),
        "shell_traywnd"
            | "shell_secondarytraywnd"
            | "progman"
            | "workerw"
            | "windows.ui.core.corewindow"
            | "foregroundstaging"
    ) {
        return false;
    }

    if MonitorFromWindow(root, MONITOR_DEFAULTTONEAREST) != target {
        return false;
    }

    // Compare the *client* area, not the window frame: WoW's "Windowed
    // (Fullscreen)" is a maximized borderless window whose client covers the
    // monitor, while a maximized document still has a title bar above its
    // client area.
    let mut client = RECT::default();
    if GetClientRect(root, &mut client).is_err() {
        return false;
    }
    let mut origin = POINT::default();
    if !ClientToScreen(root, &mut origin).as_bool() {
        return false;
    }
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if !GetMonitorInfoW(target, &mut info).as_bool() {
        return false;
    }

    let screen = info.rcMonitor;
    let left = origin.x;
    let top = origin.y;
    let right = origin.x + client.right;
    let bottom = origin.y + client.bottom;

    left <= screen.left + 1
        && top <= screen.top + 1
        && right >= screen.right - 1
        && bottom >= screen.bottom - 1
}

fn start_menu_open() -> bool {
    let fg = unsafe { GetForegroundWindow() };
    if fg.0.is_null() {
        return false;
    }
    matches!(
        process_name(fg).as_str(),
        "startmenuexperiencehost.exe" | "searchhost.exe" | "shellhost.exe"
    )
}

pub fn cursor_point() -> POINT {
    unsafe {
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        pt
    }
}

pub fn is_fullscreen_at(pt: POINT) -> bool {
    unsafe {
        let target = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        if foreground_covers(target) {
            LAST_FULLSCREEN.store(true, Ordering::Relaxed);
            return true;
        }

        // Alt+Tab / Task View briefly take the foreground while a game is still
        // fullscreen; keep the menu suppressed until a real window shows up.
        if LAST_FULLSCREEN.load(Ordering::Relaxed) {
            if start_menu_open() {
                LAST_FULLSCREEN.store(false, Ordering::Relaxed);
                return false;
            }
            let fg = GetForegroundWindow();
            if !fg.0.is_null() {
                let class = class_of(fg);
                if matches!(
                    class.as_str(),
                    "xamlexplorerhostislandwindow"
                        | "windows.ui.core.corewindow"
                        | "foregroundstaging"
                        | "taskswitcherwnd"
                        | "multitaskingviewframe"
                ) {
                    return true;
                }
            }
        }

        LAST_FULLSCREEN.store(false, Ordering::Relaxed);
        false
    }
}

pub fn report() -> String {
    unsafe {
        let state = SHQueryUserNotificationState();
        let fg = GetForegroundWindow();
        let mut pts = POINT::default();
        let _ = GetCursorPos(&mut pts);
        let covers = if fg.0.is_null() {
            false
        } else {
            let target = MonitorFromPoint(pts, MONITOR_DEFAULTTONEAREST);
            foreground_covers(target)
        };
        format!(
            "QUNS={:?} cls={} zoomed={} covers={} fullscreen={} wrect={:?} mon={:?}",
            state,
            if fg.0.is_null() { "none".to_string() } else { class_of(fg) },
            if fg.0.is_null() { false } else { IsZoomed(fg).as_bool() },
            covers,
            is_fullscreen_at(pts),
            {
                let mut r = RECT::default();
                if !fg.0.is_null() { let _ = GetWindowRect(fg, &mut r); }
                (r.left, r.top, r.right, r.bottom)
            },
            {
                let mon = MonitorFromPoint(pts, MONITOR_DEFAULTTONEAREST);
                let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
                if GetMonitorInfoW(mon, &mut mi).as_bool() { (mi.rcMonitor.left, mi.rcMonitor.top, mi.rcMonitor.right, mi.rcMonitor.bottom) } else { (0,0,0,0) }
            }
        )
    }
}

const SHOW_NAME: &str = "Local\\Slider.ShowSettings";

pub fn notify_existing() -> bool {
    unsafe {
        let name = wide(SHOW_NAME);
        match OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(name.as_ptr())) {
            Ok(h) => {
                let _ = SetEvent(h);
                let _ = CloseHandle(h);
                true
            }
            Err(_) => false,
        }
    }
}

pub fn install_show_listener(app: tauri::AppHandle) {
    unsafe {
        let name = wide(SHOW_NAME);
        match CreateEventW(None, false, false, PCWSTR(name.as_ptr())) {
            Ok(h) => {
                let _ = SHOW_EVENT.set(h.0 as isize);
            }
            Err(_) => return,
        }
    }
    std::thread::spawn(move || unsafe {
        let raw = match SHOW_EVENT.get() {
            Some(v) => *v,
            None => return,
        };
        let handle = HANDLE(raw as *mut _);
        loop {
            if WaitForSingleObject(handle, 1000) == WAIT_OBJECT_0 {
                crate::tray::show_settings(&app);
            }
        }
    });
}
