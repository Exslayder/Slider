use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use tauri::AppHandle;
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    keybd_event, mouse_event, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, MOUSEEVENTF_LEFTDOWN,
    MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN,
    MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, VK_ESCAPE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, SetWindowsHookExW, TranslateMessage,
    KBDLLHOOKSTRUCT, LLKHF_INJECTED, LLMHF_INJECTED, MSG, MSLLHOOKSTRUCT, WH_KEYBOARD_LL,
    WH_MOUSE_LL, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN,
    WM_MBUTTONUP, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_XBUTTONDOWN,
    WM_XBUTTONUP,
};

use crate::{config, overlay, sys};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trig {
    Left,
    Right,
    Middle,
    X1,
    X2,
    Vk(u32),
}

static TRIG: Mutex<Trig> = Mutex::new(Trig::Right);
static HOLD_MS: AtomicU64 = AtomicU64::new(150);
static SWALLOW: AtomicBool = AtomicBool::new(true);
static ENABLED: AtomicBool = AtomicBool::new(true);
static BLOCK_FULLSCREEN: AtomicBool = AtomicBool::new(true);
static DOWN: AtomicBool = AtomicBool::new(false);
static TOKEN: AtomicU64 = AtomicU64::new(0);
static APP: OnceLock<AppHandle> = OnceLock::new();
static HOOKS: Mutex<Option<(isize, isize)>> = Mutex::new(None);

fn parse(code: &str) -> Trig {
    match code {
        "left" => Trig::Left,
        "right" => Trig::Right,
        "middle" => Trig::Middle,
        "x1" => Trig::X1,
        "x2" => Trig::X2,
        other => {
            if let Some(v) = other.strip_prefix("vk:") {
                if let Ok(n) = v.parse::<u32>() {
                    return Trig::Vk(n);
                }
            }
            Trig::Right
        }
    }
}

/// A poisoned lock must never panic inside a global input hook.
fn trigger() -> Trig {
    TRIG.lock().map(|g| *g).unwrap_or(Trig::Right)
}

pub fn apply_config(cfg: &serde_json::Value) {
    ENABLED.store(cfg["enabled"].as_bool().unwrap_or(true), Ordering::Relaxed);
    BLOCK_FULLSCREEN.store(
        cfg["behavior"]["disableInFullscreen"]
            .as_bool()
            .unwrap_or(true),
        Ordering::Relaxed,
    );
    let t = &cfg["trigger"];
    HOLD_MS.store(
        t["holdMs"].as_u64().unwrap_or(150).clamp(50, 2000),
        Ordering::Relaxed,
    );
    SWALLOW.store(t["swallow"].as_bool().unwrap_or(true), Ordering::Relaxed);
    if let Some(code) = t["code"].as_str() {
        if let Ok(mut g) = TRIG.lock() {
            *g = parse(code);
        }
    }
}

fn arm() {
    if DOWN.swap(true, Ordering::SeqCst) {
        return;
    }
    let token = TOKEN.fetch_add(1, Ordering::SeqCst) + 1;
    let hold = HOLD_MS.load(Ordering::Relaxed);
    let app = match APP.get() {
        Some(a) => a.clone(),
        None => return,
    };    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(hold));
        if TOKEN.load(Ordering::SeqCst) != token || !DOWN.load(Ordering::SeqCst) {
            return;
        }
        if !ENABLED.load(Ordering::Relaxed) || overlay::is_open() {
            return;
        }
        if overlay::open(&app, false) {
            config::log("menu opened");
        }
    });
}

fn release(trig: Trig) {
    DOWN.store(false, Ordering::SeqCst);
    TOKEN.fetch_add(1, Ordering::SeqCst);
    let was_open = overlay::is_open();
    if let Some(app) = APP.get() {
        if was_open {
            overlay::release(app);
        } else if SWALLOW.load(Ordering::Relaxed) {
            replay(trig);
        }
    }
}

fn replay(trig: Trig) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(3));
        unsafe {
            match trig {
                Trig::Left => {
                    mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
                    mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
                }
                Trig::Right => {
                    mouse_event(MOUSEEVENTF_RIGHTDOWN, 0, 0, 0, 0);
                    mouse_event(MOUSEEVENTF_RIGHTUP, 0, 0, 0, 0);
                }
                Trig::Middle => {
                    mouse_event(MOUSEEVENTF_MIDDLEDOWN, 0, 0, 0, 0);
                    mouse_event(MOUSEEVENTF_MIDDLEUP, 0, 0, 0, 0);
                }
                Trig::X1 => {
                    mouse_event(MOUSEEVENTF_XDOWN, 0, 0, 1, 0);
                    mouse_event(MOUSEEVENTF_XUP, 0, 0, 1, 0);
                }
                Trig::X2 => {
                    mouse_event(MOUSEEVENTF_XDOWN, 0, 0, 2, 0);
                    mouse_event(MOUSEEVENTF_XUP, 0, 0, 2, 0);
                }
                Trig::Vk(vk) => {
                    keybd_event(vk as u8, 0, KEYBD_EVENT_FLAGS(0), 0);
                    std::thread::sleep(Duration::from_millis(12));
                    keybd_event(vk as u8, 0, KEYEVENTF_KEYUP, 0);
                }
            }
        }
    });
}

fn mouse_button(msg: u32, xbtn: u16) -> Option<(Trig, bool)> {
    Some(match msg {
        WM_LBUTTONDOWN => (Trig::Left, true),
        WM_LBUTTONUP => (Trig::Left, false),
        WM_RBUTTONDOWN => (Trig::Right, true),
        WM_RBUTTONUP => (Trig::Right, false),
        WM_MBUTTONDOWN => (Trig::Middle, true),
        WM_MBUTTONUP => (Trig::Middle, false),
        WM_XBUTTONDOWN => (if xbtn == 1 { Trig::X1 } else { Trig::X2 }, true),
        WM_XBUTTONUP => (if xbtn == 1 { Trig::X1 } else { Trig::X2 }, false),
        _ => return None,
    })
}

unsafe extern "system" fn mouse_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code < 0 {
        return CallNextHookEx(None, code, wp, lp);
    }
    let info = unsafe { &*(lp.0 as *const MSLLHOOKSTRUCT) };
    if info.flags & LLMHF_INJECTED != 0 {
        return CallNextHookEx(None, code, wp, lp);
    }

    let msg = wp.0 as u32;
    let xbtn = (info.mouseData >> 16) as u16;
    if let Some((btn, down)) = mouse_button(msg, xbtn) {
        if btn == trigger() {
            if down {
                // A second press while the ring is on screen must not count
                // as a new hold: let it reach the app untouched.
                if overlay::is_open() {
                    return CallNextHookEx(None, code, wp, lp);
                }
                // Never touch input while a fullscreen app owns the screen:
                // the button must reach the game unchanged. Only when the
                // "disable in fullscreen" option is on.
                if !ENABLED.load(Ordering::Relaxed)
                    || (BLOCK_FULLSCREEN.load(Ordering::Relaxed)
                        && sys::is_fullscreen_at(sys::cursor_point()))
                {
                    return CallNextHookEx(None, code, wp, lp);
                }
                arm();
            } else if DOWN.load(Ordering::SeqCst) || overlay::is_open() {
                release(btn);
            } else {
                return CallNextHookEx(None, code, wp, lp);
            }
            if SWALLOW.load(Ordering::Relaxed) {
                return LRESULT(1);
            }
        }
    }
    CallNextHookEx(None, code, wp, lp)
}

unsafe extern "system" fn kb_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code < 0 {
        return CallNextHookEx(None, code, wp, lp);
    }
    let info = unsafe { &*(lp.0 as *const KBDLLHOOKSTRUCT) };
    if info.flags.0 & LLKHF_INJECTED.0 != 0 {
        return CallNextHookEx(None, code, wp, lp);
    }

    let msg = wp.0 as u32;
    let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
    let up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
    if !down && !up {
        return CallNextHookEx(None, code, wp, lp);
    }

    if overlay::is_open() && info.vkCode == VK_ESCAPE.0 as u32 {
        if down {
            if let Some(app) = APP.get() {
                overlay::dismiss(app);
            }
        }
        return LRESULT(1);
    }

    if let Trig::Vk(v) = trigger() {
        if info.vkCode == v {
            if down {
                // Key auto-repeat while the ring is open must stay swallowed.
                if overlay::is_open() {
                    return LRESULT(1);
                }
                if !ENABLED.load(Ordering::Relaxed)
                    || (BLOCK_FULLSCREEN.load(Ordering::Relaxed)
                        && sys::is_fullscreen_at(sys::cursor_point()))
                {
                    return CallNextHookEx(None, code, wp, lp);
                }
                arm();
            } else if DOWN.load(Ordering::SeqCst) || overlay::is_open() {
                release(Trig::Vk(v));
            } else {
                return CallNextHookEx(None, code, wp, lp);
            }
            return LRESULT(1);
        }
    }

    CallNextHookEx(None, code, wp, lp)
}

pub fn install(app: AppHandle) {
    let _ = APP.set(app);
    std::thread::spawn(|| unsafe {
        let m = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), None, 0);
        let k = SetWindowsHookExW(WH_KEYBOARD_LL, Some(kb_proc), None, 0);
        match (&m, &k) {
            (Ok(a), Ok(b)) => {
                if let Ok(mut g) = HOOKS.lock() {
                    *g = Some((a.0 as isize, b.0 as isize));
                }
                config::log("hooks installed");
            }
            _ => {
                config::log(&format!(
                    "hook error: mouse={:?} keyboard={:?}",
                    m.err(),
                    k.err()
                ));
            }
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_trigger_codes() {
        assert_eq!(parse("right"), Trig::Right);
        assert_eq!(parse("middle"), Trig::Middle);
        assert_eq!(parse("x2"), Trig::X2);
        assert_eq!(parse("vk:65"), Trig::Vk(65));
        assert_eq!(parse("vk:oops"), Trig::Right);
        assert_eq!(parse("unknown"), Trig::Right);
    }
}