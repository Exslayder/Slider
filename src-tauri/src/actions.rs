use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use serde_json::Value;
use windows::core::{BOOL, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    AttachThreadInput, GetCurrentThreadId, GetProcessId, OpenProcess,
    QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    keybd_event, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VK_MENU,
};
use windows::Win32::UI::Shell::{
    AssocQueryStringW, ShellExecuteExW, ASSOCF_NONE, ASSOCSTR_EXECUTABLE, SEE_MASK_FLAG_NO_UI,
    SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, EnumWindows, GetForegroundWindow, GetWindow, GetWindowLongW, GetWindowTextW,
    GetWindowTextLengthW, GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible,
    SetForegroundWindow, ShowWindow, SwitchToThisWindow, GWL_EXSTYLE, GW_OWNER, SW_RESTORE, SW_SHOW,
    SW_SHOWNORMAL, WS_EX_TOOLWINDOW,
};

use crate::sys;

static FOCUS_GEN: AtomicU64 = AtomicU64::new(0);
/// Windows found by previous invocations: target key -> HWND. Turns a repeated
/// selection into a plain focus instead of another process scan or launch.
static WINDOWS: Mutex<Vec<(String, isize)>> = Mutex::new(Vec::new());

fn s<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(|x| x.as_str()).unwrap_or("")
}

fn eligible(hwnd: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() {
            return false;
        }
        if let Ok(owner) = GetWindow(hwnd, GW_OWNER) {
            if !owner.0.is_null() {
                return false;
            }
        }
        let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if style & WS_EX_TOOLWINDOW.0 != 0 {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        pid != std::process::id()
    }
}

fn window_title(hwnd: HWND) -> String {
    let mut buf = [0u16; 512];
    let n = unsafe { GetWindowTextW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn normalize(path: &str) -> String {
    path.trim()
        .trim_start_matches("\\\\?\\")
        .replace('/', "\\")
        .to_ascii_lowercase()
}

fn action_key(kind: &str, target: &str) -> String {
    format!("{kind}|{}", normalize(target))
}

fn process_exe_name(entry: &PROCESSENTRY32W) -> String {
    let end = entry
        .szExeFile
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(entry.szExeFile.len());
    String::from_utf16_lossy(&entry.szExeFile[..end])
}

fn process_image_path(pid: u32) -> Option<String> {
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
        Some(normalize(&String::from_utf16_lossy(&buf[..size as usize])))
    }
}

#[derive(Clone)]
struct ExeTarget {
    name: String,
    full: Option<String>,
}

/// `strict` compares the full path; the loose pass matches by executable name
/// only, so an app started from another copy/path is still recognised.
fn matches_process(
    target: &ExeTarget,
    name: Option<&str>,
    full: Option<&str>,
    strict: bool,
) -> bool {
    match name {
        Some(n) if n.eq_ignore_ascii_case(&target.name) => {}
        _ => return false,
    }
    match (&target.full, strict) {
        (Some(want), true) => full.map(|p| p.eq_ignore_ascii_case(want)).unwrap_or(false),
        _ => true,
    }
}

fn matching_pids(target: &ExeTarget, strict: bool) -> HashSet<u32> {
    let mut pids = HashSet::new();
    let Ok(snapshot) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return pids;
    };
    let mut entry = PROCESSENTRY32W::default();
    entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;

    if unsafe { Process32FirstW(snapshot, &mut entry) }.is_ok() {
        loop {
            if process_exe_name(&entry).eq_ignore_ascii_case(&target.name) {
                let pid = entry.th32ProcessID;
                if pid != 0 && pid != std::process::id() {
                    let same = if strict && target.full.is_some() {
                        process_image_path(pid)
                            .map(|p| matches_process(target, Some(&target.name), Some(&p), true))
                            .unwrap_or(false)
                    } else {
                        true
                    };
                    if same {
                        pids.insert(pid);
                    }
                }
            }
            if unsafe { Process32NextW(snapshot, &mut entry) }.is_err() {
                break;
            }
        }
    }
    let _ = unsafe { CloseHandle(snapshot) };
    pids
}

struct PidCtx<'a> {
    pids: &'a HashSet<u32>,
    found: Option<HWND>,
}

unsafe extern "system" fn pid_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam.0 as *mut PidCtx);
    if ctx.found.is_some() || !eligible(hwnd) {
        return BOOL(1);
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if !ctx.pids.contains(&pid) {
        return BOOL(1);
    }
    // Prefer a real titled window over splash/helper windows.
    if unsafe { GetWindowTextLengthW(hwnd) } > 0 {
        ctx.found = Some(hwnd);
        return BOOL(0);
    }
    BOOL(1)
}

fn first_window_with_pid(pids: &HashSet<u32>) -> Option<HWND> {
    if pids.is_empty() {
        return None;
    }
    let mut ctx = PidCtx { pids, found: None };
    unsafe {
        let _ = EnumWindows(Some(pid_proc), LPARAM(&mut ctx as *mut PidCtx as isize));
    }
    ctx.found
}

/// One Toolhelp pass + one window pass, instead of a window scan per process.
fn window_for_target(target: &ExeTarget) -> Option<HWND> {
    let strict = matching_pids(target, true);
    if let Some(hwnd) = first_window_with_pid(&strict) {
        return Some(hwnd);
    }
    let loose = matching_pids(target, false);
    first_window_with_pid(&loose)
}

fn remember(key: &str, hwnd: HWND) {
    if let Ok(mut list) = WINDOWS.lock() {
        list.retain(|(k, _)| k != key);
        if list.len() >= 64 {
            list.remove(0);
        }
        list.push((key.to_string(), hwnd.0 as isize));
    }
}

fn forget(key: &str) {
    if let Ok(mut list) = WINDOWS.lock() {
        list.retain(|(k, _)| k != key);
    }
}

fn remembered_raw(key: &str) -> Option<isize> {
    let list = WINDOWS.lock().ok()?;
    list.iter()
        .rev()
        .find(|(k, _)| k == key)
        .map(|(_, hwnd)| *hwnd)
}

fn remembered_window(
    key: &str,
    target: Option<&ExeTarget>,
    folder: Option<&str>,
) -> Option<HWND> {
    let raw = remembered_raw(key)?;
    let hwnd = HWND(raw as *mut _);
    let valid = unsafe {
        IsWindow(Some(hwnd)).as_bool()
            && IsWindowVisible(hwnd).as_bool()
            && {
                let mut pid = 0u32;
                GetWindowThreadProcessId(hwnd, Some(&mut pid));
                if let Some(t) = target {
                    let full = process_image_path(pid);
                    let name = full
                        .as_deref()
                        .and_then(|p| Path::new(p).file_name())
                        .map(|n| n.to_string_lossy().to_string());
                    matches_process(t, name.as_deref(), full.as_deref(), false)
                } else if let Some(needle) = folder {
                    let exe = process_image_path(pid)
                        .and_then(|p| {
                            Path::new(&p)
                                .file_name()
                                .map(|n| n.to_string_lossy().to_lowercase())
                        })
                        .unwrap_or_default();
                    exe == "explorer.exe"
                        && window_title(hwnd)
                            .to_lowercase()
                            .contains(&needle.to_lowercase())
                } else {
                    true
                }
            }
    };
    if !valid {
        forget(key);
        return None;
    }
    Some(hwnd)
}

struct FindCtx {
    pid: u32,
    best: Option<HWND>,
}

unsafe extern "system" fn find_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam.0 as *mut FindCtx);
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pid != ctx.pid || !eligible(hwnd) {
        return BOOL(1);
    }
    let titled = unsafe { GetWindowTextLengthW(hwnd) } > 0;
    if ctx.best.is_none() || titled {
        ctx.best = Some(hwnd);
    }
    BOOL(1)
}

unsafe fn find_window(pid: u32) -> Option<HWND> {
    let mut ctx = FindCtx { pid, best: None };
    unsafe {
        let _ = EnumWindows(Some(find_proc), LPARAM(&mut ctx as *mut FindCtx as isize));
    }
    ctx.best
}

struct SnapCtx {
    set: HashSet<isize>,
}

unsafe extern "system" fn snap_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam.0 as *mut SnapCtx);
    if eligible(hwnd) {
        ctx.set.insert(hwnd.0 as isize);
    }
    BOOL(1)
}

fn snapshot_windows() -> HashSet<isize> {
    let mut ctx = SnapCtx {
        set: HashSet::new(),
    };
    unsafe {
        let _ = EnumWindows(Some(snap_proc), LPARAM(&mut ctx as *mut SnapCtx as isize));
    }
    ctx.set
}

struct NewCtx<'a> {
    before: &'a HashSet<isize>,
    found: Option<HWND>,
}

unsafe extern "system" fn new_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam.0 as *mut NewCtx);
    if ctx.found.is_some() {
        return BOOL(0);
    }
    if !eligible(hwnd) || ctx.before.contains(&(hwnd.0 as isize)) {
        return BOOL(1);
    }
    if unsafe { GetWindowTextLengthW(hwnd) } > 0 {
        ctx.found = Some(hwnd);
        return BOOL(0);
    }
    BOOL(1)
}

fn new_window_since(before: &HashSet<isize>) -> Option<HWND> {
    let mut ctx = NewCtx {
        before,
        found: None,
    };
    unsafe {
        let _ = EnumWindows(Some(new_proc), LPARAM(&mut ctx as *mut NewCtx as isize));
    }
    ctx.found
}

/// The executable that opens this file (for "focus the app that is already open").
fn assoc_executable(assoc: &str) -> Option<String> {
    let assoc = sys::wide(assoc);
    let verb = sys::wide("open");
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    let ok = unsafe {
        AssocQueryStringW(
            ASSOCF_NONE,
            ASSOCSTR_EXECUTABLE,
            PCWSTR(assoc.as_ptr()),
            PCWSTR(verb.as_ptr()),
            Some(PWSTR(buf.as_mut_ptr())),
            &mut len,
        )
    };
    if ok.is_err() {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..end]))
}

fn associated_path(target: &str) -> Option<String> {
    let ext = Path::new(target).extension()?.to_str()?;
    assoc_executable(&format!(".{ext}"))
}

fn protocol_path(target: &str) -> Option<String> {
    let scheme = target.split(':').next().unwrap_or("http");
    assoc_executable(scheme)
}

fn app_exe_name(target: &str) -> Option<String> {
    Path::new(target)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
}

fn exe_from_path(path: String) -> Option<ExeTarget> {
    let name = Path::new(&path)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())?;
    // The shell itself is never the app we want to raise.
    if name.eq_ignore_ascii_case("explorer.exe") {
        return None;
    }
    Some(ExeTarget {
        name,
        full: Some(normalize(&path)),
    })
}

fn target_exe(kind: &str, target: &str) -> Option<ExeTarget> {
    match kind {
        "app" => {
            let name = app_exe_name(target)?;
            let path = Path::new(target);
            let full = std::fs::canonicalize(path)
                .ok()
                .map(|p| normalize(&p.to_string_lossy()))
                .or_else(|| {
                    if path.is_absolute() {
                        Some(normalize(&path.to_string_lossy()))
                    } else {
                        None
                    }
                });
            Some(ExeTarget { name, full })
        }
        "file" => exe_from_path(associated_path(target)?),
        "url" => {
            let scheme = target.split(':').next().unwrap_or("http").to_lowercase();
            // Only web links: other schemes may resolve to the shell/UWP hosts.
            if scheme != "http" && scheme != "https" {
                return None;
            }
            exe_from_path(protocol_path(target)?)
        }
        _ => None,
    }
}

struct TitleCtx {
    process: String,
    needle: String,
    found: Option<HWND>,
}

unsafe extern "system" fn title_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam.0 as *mut TitleCtx);
    if ctx.found.is_some() || !eligible(hwnd) {
        return BOOL(1);
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    let exe = match process_image_path(pid) {
        Some(path) => Path::new(&path)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default(),
        None => return BOOL(1),
    };
    if !exe.eq_ignore_ascii_case(&ctx.process) {
        return BOOL(1);
    }
    if window_title(hwnd).to_lowercase().contains(&ctx.needle) {
        ctx.found = Some(hwnd);
        return BOOL(0);
    }
    BOOL(1)
}

fn explorer_window(title: &str) -> Option<HWND> {
    let mut ctx = TitleCtx {
        process: "explorer.exe".to_string(),
        needle: title.to_lowercase(),
        found: None,
    };
    unsafe {
        let _ = EnumWindows(Some(title_proc), LPARAM(&mut ctx as *mut TitleCtx as isize));
    }
    ctx.found
}

fn folder_title(target: &str) -> Option<String> {
    Path::new(target.trim_end_matches(['\\', '/']))
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
}

unsafe fn force_foreground(hwnd: HWND) {
    unsafe {
        if GetForegroundWindow() == hwnd {
            return;
        }
        // Only un-minimize; a maximized window must stay maximized.
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        } else {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }

        // The taskbar's own activation path works without the foreground lock,
        // so no taskbar button flashes when the window is already open.
        let _ = SwitchToThisWindow(hwnd, true.into());
        if GetForegroundWindow() == hwnd {
            return;
        }

        let fg = GetForegroundWindow();
        let fg_thread = GetWindowThreadProcessId(fg, None);
        let my_thread = GetCurrentThreadId();
        let attached = fg_thread != 0 && fg_thread != my_thread;
        if attached {
            let _ = AttachThreadInput(my_thread, fg_thread, true.into());
            let _ = BringWindowToTop(hwnd);
        }
        let raised = SetForegroundWindow(hwnd).as_bool();
        if attached {
            let _ = AttachThreadInput(my_thread, fg_thread, false.into());
        }

        if !raised {
            // Last resort: a synthetic Alt tap releases the foreground lock.
            keybd_event(VK_MENU.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0);
            keybd_event(VK_MENU.0 as u8, 0, KEYEVENTF_KEYUP, 0);
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

fn focus_existing(key: &str, hwnd: HWND, what: &str) {
    remember(key, hwnd);
    unsafe { force_foreground(hwnd) };
    crate::config::log(&format!("action focus: {what}"));
}

/// ShellExecute returns immediately; the window usually appears a moment later.
/// Packaged apps (Notepad, Settings) create their window in another process, so
/// a brand-new top-level window is used as a fallback.
fn focus_when_ready(
    gen: u64,
    pid: u32,
    before: HashSet<isize>,
    exe: Option<ExeTarget>,
    title: Option<String>,
    key: String,
) {
    std::thread::spawn(move || {
        for tick in 0..30 {
            std::thread::sleep(Duration::from_millis(100));

            // A newer action owns the focus now; stop fighting with it.
            if FOCUS_GEN.load(Ordering::SeqCst) != gen {
                return;
            }

            if pid != 0 {
                if let Some(hwnd) = unsafe { find_window(pid) } {
                    focus_existing(&key, hwnd, &key);
                    return;
                }
            }

            // The app may already own a window (e.g. a Notepad tab): raise it.
            if tick == 4 {
                if let Some(target) = &exe {
                    if let Some(hwnd) = window_for_target(target) {
                        focus_existing(&key, hwnd, &key);
                        return;
                    }
                }
                if let Some(name) = &title {
                    if let Some(hwnd) = explorer_window(name) {
                        focus_existing(&key, hwnd, &key);
                        return;
                    }
                }
            }

            if tick >= 2 {
                if let Some(hwnd) = new_window_since(&before) {
                    focus_existing(&key, hwnd, &key);
                    return;
                }
            }
        }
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

    // Invalidate focus attempts from previously opened items.
    let gen = FOCUS_GEN.fetch_add(1, Ordering::SeqCst) + 1;
    let exe = target_exe(kind, &target);
    let focus_title = if kind == "folder" {
        folder_title(&target)
    } else {
        None
    };
    let key = action_key(kind, &target);

    // Already open: apps and folders are only raised, never restarted.
    if kind == "app" || kind == "folder" {
        if let Some(hwnd) = remembered_window(&key, exe.as_ref(), focus_title.as_deref()) {
            focus_existing(&key, hwnd, &target);
            return Ok(());
        }
        if let Some(target_exe) = &exe {
            if let Some(hwnd) = window_for_target(target_exe) {
                focus_existing(&key, hwnd, &target);
                return Ok(());
            }
        }
        if let Some(title) = &focus_title {
            if let Some(hwnd) = explorer_window(title) {
                focus_existing(&key, hwnd, &target);
                return Ok(());
            }
        }
    }

    let op = sys::wide("open");
    let file = sys::wide(&target);
    let params = sys::wide(&args);
    let dir = sys::wide(&workdir);
    let before = snapshot_windows();

    crate::config::log(&format!("action launch: {target}"));

    unsafe {
        let mut info = SHELLEXECUTEINFOW::default();
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        // Keep the process handle so the launched window can be raised.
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
        if !handle.is_invalid() {
            let pid = GetProcessId(handle);
            let _ = CloseHandle(handle);
            focus_when_ready(gen, pid, before, exe, focus_title, key);
        } else {
            focus_when_ready(gen, 0, before, exe, focus_title, key);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_app_exe_names() {
        assert_eq!(app_exe_name(r"C:\Tools\App.exe").as_deref(), Some("App.exe"));
        assert_eq!(app_exe_name("wt.exe").as_deref(), Some("wt.exe"));
        assert_eq!(app_exe_name(""), None);
    }

    #[test]
    fn normalizes_paths_for_comparison() {
        assert_eq!(normalize(r"\\?\C:\Tools\App.EXE"), r"c:\tools\app.exe");
        assert_eq!(normalize("C:/Tools/App.exe"), r"c:\tools\app.exe");
    }

    #[test]
    fn folder_titles_from_paths() {
        assert_eq!(folder_title(r"C:\Users\me\Projects\"), Some("Projects".into()));
        assert_eq!(folder_title("F:\\Python"), Some("Python".into()));
    }

    #[test]
    fn matches_process_strict_and_loose() {
        let target = ExeTarget {
            name: "App.exe".into(),
            full: Some(r"c:\tools\app.exe".into()),
        };
        assert!(matches_process(
            &target,
            Some("App.exe"),
            Some(r"c:\tools\app.exe"),
            true
        ));
        assert!(!matches_process(
            &target,
            Some("App.exe"),
            Some(r"d:\other\app.exe"),
            true
        ));
        // Loose pass still finds an app started from another copy.
        assert!(matches_process(
            &target,
            Some("App.exe"),
            Some(r"d:\other\app.exe"),
            false
        ));
        assert!(!matches_process(&target, Some("Other.exe"), None, false));

        let relative = ExeTarget {
            name: "wt.exe".into(),
            full: None,
        };
        assert!(matches_process(
            &relative,
            Some("wt.exe"),
            Some(r"c:\windows\wt.exe"),
            true
        ));
    }

    #[test]
    fn action_keys_ignore_path_style_and_case() {
        assert_eq!(
            action_key("app", r"C:\Tools\App.exe"),
            action_key("app", "c:/tools/app.exe")
        );
        assert_ne!(
            action_key("app", r"C:\Tools\App.exe"),
            action_key("file", r"C:\Tools\App.exe")
        );
    }
}
