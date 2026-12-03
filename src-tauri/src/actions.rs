use serde_json::Value;
use windows::core::PCWSTR;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::sys;

fn s<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(|x| x.as_str()).unwrap_or("")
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

    let op = sys::wide("open");
    let file = sys::wide(&target);
    let params = sys::wide(&args);
    let dir = sys::wide(&workdir);

    crate::config::log(&format!("action: {target}"));

    unsafe {
        let r = ShellExecuteW(
            None,
            PCWSTR(op.as_ptr()),
            PCWSTR(file.as_ptr()),
            PCWSTR(params.as_ptr()),
            PCWSTR(dir.as_ptr()),
            SW_SHOWNORMAL,
        );
        if r.0 as isize > 32 {
            Ok(())
        } else {
            Err("exec_failed".into())
        }
    }
}
