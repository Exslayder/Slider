use std::collections::HashSet;
use std::path::Path;
use std::time::Duration;

use serde_json::Value;
use windows::core::{BOOL, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId, GetProcessId};
use windows::Win32::UI::Shell::{
    AssocQueryStringW, ShellExecuteExW, ASSOCF_NONE, ASSOCSTR_EXECUTABLE, SEE_MASK_FLAG_NO_UI,
    SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, EnumWindows, GetForegroundWindow, GetWindow, GetWindowLongW,
    GetWindowTextLengthW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetForegroundWindow,
    ShowWindow, SwitchToThisWindow, GWL_EXSTYLE, GW_OWNER, SW_RESTORE, SW_SHOW, SW_SHOWNORMAL,
    WS_EX_TOOLWINDOW,
};

use crate::sys;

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
    // A brand-new top-level window with a title is the thing the user asked for.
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

fn process_exe_name(entry: &PROCESSENTRY32W) -> String {
    let end = entry
        .szExeFile
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(entry.szExeFile.len());
    String::from_utf16_lossy(&entry.szExeFile[..end])
}

fn windows_for_exe(name: &str) -> Option<HWND> {
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }.ok()?;
    let mut entry = PROCESSENTRY32W::default();
    entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;

    let mut found = None;
    if unsafe { Process32FirstW(snapshot, &mut entry) }.is_ok() {
        loop {
            if process_exe_name(&entry).eq_ignore_ascii_case(name) {
                let pid = entry.th32ProcessID;
                if pid != 0 && pid != std::process::id() {
                    if let Some(hwnd) = unsafe { find_window(pid) } {
                        found = Some(hwnd);
                        break;
                    }
                }
            }
            if unsafe { Process32NextW(snapshot, &mut entry) }.is_err() {
                break;
            }
        }
    }
    let _ = unsafe { CloseHandle(snapshot) };
    found
}

/// The executable that opens this file (for "focus the app that is already open").
fn associated_exe(target: &str) -> Option<String> {
    let ext = Path::new(target).extension()?.to_str()?;
    let assoc = sys::wide(&format!(".{ext}"));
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
    let path = String::from_utf16_lossy(&buf[..end]);
    Path::new(&path)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
}

fn app_exe_name(target: &str) -> Option<String> {
    Path::new(target)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
}

unsafe fn force_foreground(hwnd: HWND) {
    unsafe {
        // Only un-minimize; a maximized window must stay maximized.
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        } else {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
        let fg = GetForegroundWindow();
        let fg_thread = GetWindowThreadProcessId(fg, None);
        let my_thread = GetCurrentThreadId();
        if fg_thread != 0 && fg_thread != my_thread {
            // Temporary input attach lifts the foreground lock for this call.
            let _ = AttachThreadInput(my_thread, fg_thread, true.into());
            let _ = BringWindowToTop(hwnd);
            let _ = SetForegroundWindow(hwnd);
            let _ = AttachThreadInput(my_thread, fg_thread, false.into());
        } else {
            let _ = SetForegroundWindow(hwnd);
        }
        let _ = SwitchToThisWindow(hwnd, true.into());
    }
}

/// ShellExecute returns immediately; the window usually appears a moment later.
/// Packaged apps (Notepad, Settings) create their window in another process, so
/// a brand-new top-level window is used as a fallback.
fn focus_when_ready(pid: u32, before: HashSet<isize>, exe: Option<String>) {
    std::thread::spawn(move || {
        for tick in 0..30 {
            std::thread::sleep(Duration::from_millis(100));

            if pid != 0 {
                if let Some(hwnd) = unsafe { find_window(pid) } {
                    unsafe { force_foreground(hwnd) };
                    return;
                }
            }

            // The file is open, the app may already own a window (Notepad tab):
            // raise the app itself.
            if tick == 4 {
                if let Some(name) = &exe {
                    if let Some(hwnd) = windows_for_exe(name) {
                        unsafe { force_foreground(hwnd) };
                        return;
                    }
                }
            }

            if tick >= 2 {
                if let Some(hwnd) = new_window_since(&before) {
                    unsafe { force_foreground(hwnd) };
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
        return Err("пустой путь действия".into());
    }
    if kind == "url" && !target.contains("://") && !target.contains(':') {
        target = format!("https://{target}");
    }
    let args = sys::expand(s(action, "args").trim());
    let workdir = sys::expand(s(action, "workdir").trim());

    // A running app is simply raised instead of being started again.
    if kind == "app" {
        if let Some(name) = app_exe_name(&target) {
            if let Some(hwnd) = windows_for_exe(&name) {
                unsafe { force_foreground(hwnd) };
                return Ok(());
            }
        }
    }

    let focus_exe = match kind {
        "app" => app_exe_name(&target),
        "file" => associated_exe(&target),
        _ => None,
    };

    let op = sys::wide("open");
    let file = sys::wide(&target);
    let params = sys::wide(&args);
    let dir = sys::wide(&workdir);
    let before = snapshot_windows();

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
            return Err(format!("не удалось выполнить: {target}"));
        }

        let handle = info.hProcess;
        if !handle.is_invalid() {
            let pid = GetProcessId(handle);
            let _ = CloseHandle(handle);
            focus_when_ready(pid, before, focus_exe);
        } else {
            focus_when_ready(0, before, focus_exe);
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
}