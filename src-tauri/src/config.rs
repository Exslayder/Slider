use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

static CFG: OnceLock<Mutex<Value>> = OnceLock::new();

pub fn defaults() -> Value {
    serde_json::from_str(include_str!("../default_config.json")).unwrap_or_else(|_| json!({}))
}

pub fn dir() -> PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(base).join("Slider")
}

pub fn file() -> PathBuf {
    dir().join("config.json")
}

pub fn log(msg: &str) {
    let _ = fs::create_dir_all(dir());
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let line = format!("[{stamp}] {msg}\n");
    let path = dir().join("slider.log");
    let _ = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));
}

pub fn init() -> bool {
    let path = file();
    let first = !path.exists();
    let loaded = fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok());
    let defaults = defaults();
    let mut merged = defaults.clone();
    if let Some(v) = loaded {
        merge(&mut merged, v);
    }
    // v2: the ring is a flat two-action menu (Terminal + CMD), no sub-rings.
    if merged["version"].as_u64().unwrap_or(0) < 2 {
        merged["ring"] = defaults["ring"].clone();
        merged["version"] = json!(2);
        let _ = save(&merged);
    }
    // v3: a fresh ring is empty. Drop the untouched Terminal + CMD pair once,
    // keeping any ring the user actually edited.
    if merged["version"].as_u64().unwrap_or(0) < 3 {
        let legacy = merged["ring"]["slots"]
            .as_array()
            .map(|slots| {
                let ids: Vec<&str> = slots.iter().filter_map(|s| s["id"].as_str()).collect();
                let targets: Vec<&str> = slots.iter().filter_map(|s| s["target"].as_str()).collect();
                ids == ["terminal", "cmd"] && targets == ["wt.exe", "cmd.exe"]
            })
            .unwrap_or(false);
        if legacy {
            merged["ring"] = json!({ "slots": [] });
        }
        merged["version"] = json!(3);
        let _ = save(&merged);
    }
    let _ = CFG.set(Mutex::new(merged.clone()));
    if first {
        let _ = save(&merged);
    }
    first
}

fn merge(base: &mut Value, over: Value) {
    match (base, over) {
        (Value::Object(b), Value::Object(o)) => {
            for (k, v) in o {
                if let Some(slot) = b.get_mut(&k) {
                    merge(slot, v);
                } else {
                    b.insert(k, v);
                }
            }
        }
        (b, o) => *b = o,
    }
}

pub fn get() -> Value {
    CFG.get()
        .map(|m| m.lock().unwrap().clone())
        .unwrap_or_else(defaults)
}

pub fn set(v: Value) -> Result<(), String> {
    save(&v)?;
    if let Some(m) = CFG.get() {
        *m.lock().unwrap() = v;
    }
    Ok(())
}

pub fn save(v: &Value) -> Result<(), String> {
    fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(v).map_err(|e| e.to_string())?;
    fs::write(file(), text).map_err(|e| e.to_string())
}

pub fn reset() -> Result<Value, String> {
    let d = defaults();
    set(d.clone())?;
    Ok(d)
}
