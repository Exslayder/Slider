use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

static CFG: OnceLock<Mutex<Value>> = OnceLock::new();
static SAVE_LOCK: Mutex<()> = Mutex::new(());
const LOG_LIMIT: u64 = 512 * 1024;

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

fn backup_file() -> PathBuf {
    dir().join("config.json.bak")
}

fn read_json(path: &Path) -> Option<Value> {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
}

pub fn log(msg: &str) {
    let _ = fs::create_dir_all(dir());
    let path = dir().join("slider.log");
    // Keep the log bounded: one previous file, then start over.
    if fs::metadata(&path).map(|m| m.len() > LOG_LIMIT).unwrap_or(false) {
        let old = dir().join("slider.log.1");
        let _ = fs::remove_file(&old);
        let _ = fs::rename(&path, &old);
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let line = format!("[{stamp}] {msg}\n");
    let _ = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));
}

pub fn init() -> bool {
    let path = file();
    let first = !path.exists();
    let mut loaded = read_json(&path);
    if loaded.is_none() && path.exists() {
        if let Some(v) = read_json(&backup_file()) {
            log("config unreadable, restored from backup");
            loaded = Some(v);
        }
    }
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
    match CFG.get() {
        Some(m) => match m.lock() {
            Ok(v) => v.clone(),
            Err(poison) => poison.into_inner().clone(),
        },
        None => defaults(),
    }
}

pub fn set(v: Value) -> Result<(), String> {
    save(&v)?;
    if let Some(m) = CFG.get() {
        match m.lock() {
            Ok(mut guard) => *guard = v,
            Err(poison) => *poison.into_inner() = v,
        }
    }
    Ok(())
}

/// Writes through a temp file and keeps the previous config as `.bak`, so a
/// crash or a failed write never leaves a half-written config behind.
pub fn save(v: &Value) -> Result<(), String> {
    let _guard = SAVE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(v).map_err(|e| e.to_string())?;
    let path = file();
    let tmp = dir().join("config.json.tmp");
    fs::write(&tmp, text).map_err(|e| e.to_string())?;
    if path.exists() {
        let _ = fs::copy(&path, backup_file());
    }
    fs::rename(&tmp, &path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        e.to_string()
    })
}

pub fn reset() -> Result<Value, String> {
    let d = defaults();
    set(d.clone())?;
    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_v3_and_empty() {
        let d = defaults();
        assert_eq!(d["version"], 3);
        assert!(d["ring"]["slots"].as_array().unwrap().is_empty());
        assert!(d["appearance"]["ringScale"].as_f64().unwrap_or(0.0) > 0.0);
    }

    #[test]
    fn saves_atomically_with_backup() {
        let tmp = std::env::temp_dir().join(format!("slider-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();
        let prev = std::env::var("APPDATA").ok();
        std::env::set_var("APPDATA", &tmp);

        save(&json!({"version": 3, "value": 1})).unwrap();
        save(&json!({"version": 3, "value": 2})).unwrap();

        assert!(file().exists());
        assert!(backup_file().exists());
        assert_eq!(read_json(&file()).unwrap()["value"], 2);
        assert_eq!(read_json(&backup_file()).unwrap()["value"], 1);

        match prev {
            Some(v) => std::env::set_var("APPDATA", v),
            None => std::env::remove_var("APPDATA"),
        }
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn merge_keeps_nested_defaults_and_replaces_arrays() {
        let mut base = json!({"a": {"b": 1, "c": 2}, "ring": {"slots": [1, 2]}});
        merge(&mut base, json!({"a": {"c": 9}, "ring": {"slots": [3]}}));
        assert_eq!(base["a"]["b"], 1);
        assert_eq!(base["a"]["c"], 9);
        assert_eq!(base["ring"]["slots"], json!([3]));
    }
}