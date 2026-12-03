use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde_json::Value;
use windows::core::{BOOL, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
use windows::Win32::System::Threading::{
    GetProcessId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    keybd_event, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VK_MENU,
};
use windows::Win32::UI::Shell::{
    ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetForegroundWindow, GetWindow, GetWindowLongW,
    GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    SetForegroundWindow, ShowWindow, GWL_EXSTYLE, GW_OWNER, SW_RESTORE, SW_SHOWNORMAL,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

use crate::sys;

/// How long a fresh launch is watched for its window, and how often.
const HANDOFF_STEP: Duration = Duration::from_millis(120);
const HANDOFF_TICKS: u32 = 30;
/// A launch that has not produced a window yet blocks a second launch of the
/// same item for this long, so rapid clicks cannot spawn clones.
const PENDING_TTL: Duration = Duration::from_secs(5);

struct State {
    /// Key of the newest action: older handoff threads must stop raising windows.
    last: String,
    /// Items that were just launched and are still waiting for a window.
    pending: Vec<(String, Instant)>,
}

static STATE: Mutex<State> = Mutex::new(State {
    last: String::new(),
    pending: Vec::new(),
});

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

fn s<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(|x| x.as_str()).unwrap_or("")
}

fn normalize(path: &str) -> String {
    path.trim()
        .trim_start_matches(r"\\?\")
        .replace('/', "\\")
        .to_ascii_lowercase()
}

/// ASCII-only case folding: executable names are ASCII in practice and this
/// keeps the window scan allocation-free.
fn ascii_lower(c: u16) -> u16 {
    if (b'A' as u16..=b'Z' as u16).contains(&c) {
        c + 32
    } else {
        c
    }
}

fn lower_wide(s: &str) -> Vec<u16> {
    s.chars().map(|c| ascii_lower(c as u16)).collect()
}

/// Compares a NUL-terminated UTF-16 executable name with a lowercased one.
fn name_matches(buf: &[u16], want: &[u16]) -> bool {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    end == want.len() && buf[..end].iter().zip(want).all(|(&c, &w)| ascii_lower(c) == w)
}

/// Executable name for an app target. A target without an extension is treated
/// as a bare executable name (`notepad` -> `notepad.exe`).
fn exe_name(target: &str) -> Option<String> {
    let name = Path::new(target.trim())
        .file_name()?
        .to_string_lossy()
        .to_string();
    if Path::new(&name).extension().is_none() {
        return Some(format!("{name}.exe"));
    }
    Some(name)
}

/// Last path component of a folder, which is what Explorer puts in its title.
/// Drive roots use the drive letter, matching "Local Disk (C:)".
fn folder_title(target: &str) -> Option<String> {
    let trimmed = target.trim().trim_end_matches(['\\', '/']);
    let trimmed = if trimmed.is_empty() {
        target.trim()
    } else {
        trimmed
    };
    if trimmed.len() == 2 && trimmed.ends_with(':') {
        return Some(trimmed.to_lowercase());
    }
    if let Some(name) = Path::new(trimmed).file_name() {
        return Some(name.to_string_lossy().to_string());
    }
    // Prefix-only paths such as a bare UNC share (`\\server\share`): the last
    // segment is what Explorer shows as the window title.
    trimmed
        .rsplit(['\\', '/'])
        .find(|part| !part.is_empty())
        .map(|part| part.to_string())
}

/// 2 = title is exactly the folder name, 1 = contains it, 0 = unrelated.
fn title_rank(needle: &str, title: &str) -> u8 {
    let needle = needle.trim().to_lowercase();
    let title = title.trim().to_lowercase();
    if needle.is_empty() || title.is_empty() {
        return 0;
    }
    if title == needle {
        2
    } else if title.contains(&needle) {
        1
    } else {
        0
    }
}

fn window_title(hwnd: HWND) -> String {
    let mut buf = [0u16; 512];
    let n = unsafe { GetWindowTextW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

/// A top-level window the user can actually switch to: visible, titled, not a
/// helper/popup and not owned by this app.
fn is_app_window(hwnd: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() || GetWindowTextLengthW(hwnd) == 0 {
            return false;
        }
        if let Ok(owner) = GetWindow(hwnd, GW_OWNER) {
            if !owner.0.is_null() {
                return false;
            }
        }
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0 {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        pid != 0 && pid != std::process::id()
    }
}

/// File name of a process executable. Opens the process with the least
/// privileged access right, so elevated apps are still readable.
fn process_exe_name(pid: u32) -> Option<Vec<u16>> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut size,
        )
        .is_ok();
        let _ = CloseHandle(handle);
        if !ok {
            return None;
        }
        let path = &buf[..size as usize];
        let start = path.iter().rposition(|&c| c == b'\\' as u16)?;
        Some(path[start + 1..].to_vec())
    }
}

struct ExeCtx {
    /// Lowercased executable name to look for.
    want: Vec<u16>,
    /// pid -> "is this the app we want", memoised for one scan.
    seen: HashMap<u32, bool>,
    found: Option<HWND>,
}

unsafe extern "system" fn exe_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam.0 as *mut ExeCtx);
    if ctx.found.is_some() {
        return BOOL(0);
    }
    if !is_app_window(hwnd) {
        return BOOL(1);
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    let matches = match ctx.seen.get(&pid) {
        Some(v) => *v,
        None => {
            let v = process_exe_name(pid)
                .map(|n| name_matches(&n, &ctx.want))
                .unwrap_or(false);
            ctx.seen.insert(pid, v);
            v
        }
    };
    if matches {
        ctx.found = Some(hwnd);
        return BOOL(0);
    }
    BOOL(1)
}

/// EnumWindows walks the top-level windows in Z-order, so the first match is
/// the most recently used window of that app - exactly what a taskbar click
/// would bring up.
fn window_of_exe(name: &str) -> Option<HWND> {
    let mut ctx = ExeCtx {
        want: lower_wide(name),
        seen: HashMap::new(),
        found: None,
    };
    unsafe {
        let _ = EnumWindows(Some(exe_proc), LPARAM(&mut ctx as *mut ExeCtx as isize));
    }
    ctx.found
}

struct PidCtx<'a> {
    pids: &'a HashSet<u32>,
    found: Option<HWND>,
}

unsafe extern "system" fn pid_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam.0 as *mut PidCtx);
    if ctx.found.is_some() {
        return BOOL(0);
    }
    // The pid check is one call; only matching windows pay for the rest.
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if !ctx.pids.contains(&pid) || !is_app_window(hwnd) {
        return BOOL(1);
    }
    ctx.found = Some(hwnd);
    BOOL(0)
}

fn window_of_pid(pid: u32) -> Option<HWND> {
    if pid == 0 {
        return None;
    }
    let pids: HashSet<u32> = std::iter::once(pid).collect();
    let mut ctx = PidCtx {
        pids: &pids,
        found: None,
    };
    unsafe {
        let _ = EnumWindows(Some(pid_proc), LPARAM(&mut ctx as *mut PidCtx as isize));
    }
    ctx.found
}

struct TitleCtx {
    needle: String,
    exact: Option<HWND>,
    loose: Option<HWND>,
}

unsafe extern "system" fn explorer_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam.0 as *mut TitleCtx);
    if ctx.exact.is_some() {
        return BOOL(0);
    }
    // Class name is the cheapest and most selective filter: one call rejects
    // every window that is not an Explorer folder.
    let class = class_name(hwnd);
    if !class.eq_ignore_ascii_case("CabinetWClass") && !class.eq_ignore_ascii_case("ExploreWClass") {
        return BOOL(1);
    }
    if !is_app_window(hwnd) {
        return BOOL(1);
    }
    match title_rank(&ctx.needle, &window_title(hwnd)) {
        2 => {
            ctx.exact = Some(hwnd);
            BOOL(0)
        }
        1 => {
            if ctx.loose.is_none() {
                ctx.loose = Some(hwnd);
            }
            BOOL(1)
        }
        _ => BOOL(1),
    }
}

fn explorer_window(needle: &str) -> Option<HWND> {
    let mut ctx = TitleCtx {
        needle: needle.to_string(),
        exact: None,
        loose: None,
    };
    unsafe {
        let _ = EnumWindows(
            Some(explorer_proc),
            LPARAM(&mut ctx as *mut TitleCtx as isize),
        );
    }
    ctx.exact.or(ctx.loose)
}

/// Brings a window to the front without touching another thread's input queue.
/// The overlay window is WS_EX_NOACTIVATE, so this process never owns the
/// foreground and Windows refuses a plain SetForegroundWindow (it would flash
/// the taskbar button instead). Two things work from the background: restoring
/// a minimized window, and a short ALT tap, the documented unlock for
/// SetForegroundWindow. AttachThreadInput is deliberately not used: sharing the
/// foreground thread's input queue can stall the shell.
unsafe fn activate(hwnd: HWND) -> &'static str {
    unsafe {
        if GetForegroundWindow() == hwnd {
            return "already";
        }
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            if GetForegroundWindow() == hwnd {
                return "restore";
            }
        }
        keybd_event(VK_MENU.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0);
        keybd_event(VK_MENU.0 as u8, 0, KEYEVENTF_KEYUP, 0);
        let _ = SetForegroundWindow(hwnd);
        if GetForegroundWindow() == hwnd {
            "raised"
        } else {
            // The switch can settle a moment later; the call itself succeeded.
            "sent"
        }
    }
}

fn shell_open(target: &str, args: &str, workdir: &str) -> Result<u32, String> {
    let op = sys::wide("open");
    let file = sys::wide(target);
    let params = sys::wide(args);
    let dir = sys::wide(workdir);

    unsafe {
        let mut info = SHELLEXECUTEINFOW::default();
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        // Keep the process handle only to learn its pid for the handoff.
        info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_FLAG_NO_UI;
        info.lpVerb = PCWSTR(op.as_ptr());
        info.lpFile = PCWSTR(file.as_ptr());
        info.lpParameters = PCWSTR(params.as_ptr());
        info.lpDirectory = PCWSTR(dir.as_ptr());
        info.nShow = SW_SHOWNORMAL.0;

        if ShellExecuteExW(&mut info).is_err() {
            return Err("exec_failed".into());
        }
        let handle = info.hProcess;
        if handle.is_invalid() {
            return Ok(0);
        }
        let pid = GetProcessId(handle);
        let _ = CloseHandle(handle);
        Ok(pid)
    }
}

/// Registers the newest action and claims its launch slot in one step.
/// Returns true when this item was already claimed: a previous click already
/// started it, so a second launch would create a clone.
fn claim(key: &str) -> bool {
    let mut st = state();
    st.pending.retain(|(_, t)| t.elapsed() < PENDING_TTL);
    st.last.clear();
    st.last.push_str(key);
    if st.pending.iter().any(|(k, _)| k == key) {
        return true;
    }
    st.pending.push((key.to_string(), Instant::now()));
    false
}

fn is_current(key: &str) -> bool {
    state().last == key
}

fn mark_done(key: &str) {
    state().pending.retain(|(k, _)| k != key);
}

/// Waits for the launched window and raises it once. One thread per launch,
/// 120 ms steps, one window walk per step - no process polling, no handle churn.
fn raise_when_ready(key: String, name: Option<String>, pid: u32) {
    std::thread::spawn(move || {
        for _ in 0..HANDOFF_TICKS {
            std::thread::sleep(HANDOFF_STEP);
            if !is_current(&key) {
                mark_done(&key);
                return;
            }
            // The exe name also covers single-instance handoffs, where the new
            // process exits and the already running instance shows its window.
            let found = match &name {
                Some(name) => window_of_exe(name),
                None => window_of_pid(pid),
            };
            if let Some(hwnd) = found {
                let how = unsafe { activate(hwnd) };
                crate::config::log(&format!("action ready: {key} ({how})"));
                mark_done(&key);
                return;
            }
        }
        mark_done(&key);
    });
}

pub fn execute(action: &Value) -> Result<(), String> {
    let kind = s(action, "kind");
    let mut target = sys::expand(s(action, "target").trim());
    if target.is_empty() {
        return Err("empty_target".into());
    }
    if kind == "url" && !target.contains("://") && !target.contains(':') {
        target = format!("https://{target}");
    }
    let args = sys::expand(s(action, "args").trim());
    let workdir = sys::expand(s(action, "workdir").trim());

    let key = format!("{kind}|{}", normalize(&target));
    let claimed = claim(&key);
    let name = if kind == "app" {
        exe_name(&target)
    } else {
        None
    };

    // Already open: raise the existing window and never start a second copy.
    if kind == "app" {
        if let Some(name) = &name {
            if let Some(hwnd) = window_of_exe(name) {
                let how = unsafe { activate(hwnd) };
                mark_done(&key);
                crate::config::log(&format!("action focus: {target} ({how})"));
                return Ok(());
            }
        }
    } else if kind == "folder" {
        if let Some(needle) = folder_title(&target) {
            if let Some(hwnd) = explorer_window(&needle) {
                let how = unsafe { activate(hwnd) };
                mark_done(&key);
                crate::config::log(&format!("action focus: {target} ({how})"));
                return Ok(());
            }
        }
    }

    // The previous click already launched this app and its window is not up
    // yet: the pending handoff will raise it, so do not spawn a clone.
    if claimed && kind == "app" {
        crate::config::log(&format!("action wait: {target}"));
        return Ok(());
    }

    let pid = match shell_open(&target, &args, &workdir) {
        Ok(pid) => pid,
        Err(e) => {
            mark_done(&key);
            return Err(e);
        }
    };
    crate::config::log(&format!("action launch: {target} (pid {pid})"));

    if kind == "app" && pid != 0 {
        crate::config::log(&format!("action watch: {key}"));
        raise_when_ready(key, name, pid);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_app_executable_names() {
        assert_eq!(exe_name(r"C:\Tools\App.exe").as_deref(), Some("App.exe"));
        assert_eq!(exe_name(r"C:\Tools\App").as_deref(), Some("App.exe"));
        assert_eq!(exe_name("wt.exe").as_deref(), Some("wt.exe"));
        assert_eq!(exe_name("notepad").as_deref(), Some("notepad.exe"));
        assert_eq!(exe_name("").as_deref(), None);
        assert_eq!(exe_name("C:").as_deref(), None);
    }

    #[test]
    fn folder_titles_cover_roots_and_unc() {
        assert_eq!(
            folder_title(r"C:\Users\me\Projects\").as_deref(),
            Some("Projects")
        );
        assert_eq!(folder_title("F:\\Python").as_deref(), Some("Python"));
        assert_eq!(folder_title("C:\\").as_deref(), Some("c:"));
        assert_eq!(folder_title("D:").as_deref(), Some("d:"));
        assert_eq!(
            folder_title(r"\\server\share\docs").as_deref(),
            Some("docs")
        );
        assert_eq!(folder_title(r"\\server\share").as_deref(), Some("share"));
    }

    #[test]
    fn titles_rank_exact_above_partial() {
        assert_eq!(title_rank("Projects", "Projects"), 2);
        assert_eq!(title_rank("projects", "Projects"), 2);
        assert_eq!(title_rank("Projects", "My Projects"), 1);
        assert_eq!(title_rank("Projects", "Documents"), 0);
        assert_eq!(title_rank("c:", "Local Disk (C:)"), 1);
        assert_eq!(title_rank("", "Projects"), 0);
    }

    #[test]
    fn exe_names_compare_case_insensitively() {
        let notepad = sys::wide("Notepad.exe");
        assert!(name_matches(&notepad, &lower_wide("notepad.exe")));
        assert!(name_matches(&notepad, &lower_wide("NOTEPAD.EXE")));
        assert!(!name_matches(&notepad, &lower_wide("notepad")));
        assert!(!name_matches(&notepad, &lower_wide("notepad.exe.bak")));
    }

    #[test]
    fn keys_ignore_path_style_and_case() {
        assert_eq!(
            format!("app|{}", normalize(r"C:\Tools\App.exe")),
            format!("app|{}", normalize("c:/tools/app.exe"))
        );
        assert_ne!(
            format!("app|{}", normalize(r"C:\Tools\App.exe")),
            format!("file|{}", normalize(r"C:\Tools\App.exe"))
        );
    }
}
