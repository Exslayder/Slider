use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::UpdaterExt;

/// Public release page: used for portable builds, which cannot run the NSIS
/// updater in place and must download the installer by hand.
const RELEASE_PAGE: &str = "https://github.com/Exslayder/Slider/releases/latest";

#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateReport {
    pub current: String,
    pub latest: Option<String>,
    pub notes: Option<String>,
    pub error: Option<String>,
    pub portable: bool,
    pub url: String,
}

#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatus {
    pub phase: String,
    pub version: Option<String>,
    pub percent: Option<f64>,
    pub error: Option<String>,
}

fn emit(app: &AppHandle, status: UpdateStatus) {
    let _ = app.emit_to("settings", "update-status", status);
}

/// The NSIS installer places the app in LocalAppData (current-user mode).
/// Anything launched from another folder is a portable copy: it must not run
/// the installer updater, which would update a different copy than the one
/// the user is running.
fn is_portable() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return true;
    };
    let exe = exe.to_string_lossy().to_lowercase();
    let mut dirs = Vec::new();
    for var in ["LOCALAPPDATA", "PROGRAMFILES", "PROGRAMFILES(X86)"] {
        if let Ok(base) = std::env::var(var) {
            let base = base.trim_end_matches(['\\', '/']).to_lowercase();
            dirs.push(format!("{base}\\slider\\"));
            dirs.push(format!("{base}\\programs\\slider\\"));
        }
    }
    !dirs.iter().any(|dir| exe.starts_with(dir.as_str()))
}

fn fail(app: &AppHandle, message: String) -> Result<(), String> {
    emit(
        app,
        UpdateStatus {
            phase: "error".into(),
            error: Some(message.clone()),
            ..Default::default()
        },
    );
    Err(message)
}

pub async fn check(app: &AppHandle) -> UpdateReport {
    let mut report = UpdateReport {
        current: app.package_info().version.to_string(),
        url: RELEASE_PAGE.into(),
        portable: is_portable(),
        ..Default::default()
    };

    match app.updater() {
        Ok(updater) => match updater.check().await {
            Ok(Some(update)) => {
                report.latest = Some(update.version.clone());
                report.notes = update.body.clone();
            }
            Ok(None) => {}
            Err(error) => report.error = Some(error.to_string()),
        },
        Err(error) => report.error = Some(error.to_string()),
    }

    report
}

pub async fn install(app: &AppHandle) -> Result<(), String> {
    if is_portable() {
        return Err("portable".into());
    }

    emit(
        app,
        UpdateStatus {
            phase: "checking".into(),
            ..Default::default()
        },
    );

    let updater = match app.updater() {
        Ok(updater) => updater,
        Err(error) => return fail(app, error.to_string()),
    };

    let update = match updater.check().await {
        Ok(Some(update)) => update,
        Ok(None) => {
            emit(
                app,
                UpdateStatus {
                    phase: "none".into(),
                    ..Default::default()
                },
            );
            return Err("no_update".into());
        }
        Err(error) => return fail(app, error.to_string()),
    };

    let version = update.version.clone();
    let downloaded = Arc::new(AtomicU64::new(0));
    let total = Arc::new(AtomicU64::new(0));

    emit(
        app,
        UpdateStatus {
            phase: "downloading".into(),
            version: Some(version.clone()),
            percent: Some(0.0),
            error: None,
        },
    );

    let status_app = app.clone();
    let status_version = version.clone();
    let counter = downloaded.clone();
    let total_counter = total.clone();
    let mut last_emit = Instant::now();

    let result = update
        .download_and_install(
            move |chunk_length, content_length| {
                let done = counter.fetch_add(chunk_length as u64, Ordering::SeqCst)
                    + chunk_length as u64;
                if let Some(length) = content_length {
                    total_counter.store(length, Ordering::SeqCst);
                }
                if last_emit.elapsed() < Duration::from_millis(150) {
                    return;
                }
                last_emit = Instant::now();
                let all = total_counter.load(Ordering::SeqCst);
                let percent = if all > 0 {
                    Some((done as f64 / all as f64 * 100.0).min(100.0))
                } else {
                    None
                };
                emit(
                    &status_app,
                    UpdateStatus {
                        phase: "downloading".into(),
                        version: Some(status_version.clone()),
                        percent,
                        error: None,
                    },
                );
            },
            move || {},
        )
        .await;

    if let Err(error) = result {
        return fail(app, error.to_string());
    }

    emit(
        app,
        UpdateStatus {
            phase: "installing".into(),
            version: Some(version),
            percent: Some(100.0),
            error: None,
        },
    );

    // On Windows the updater launches the NSIS installer in passive mode and
    // the app exits by itself; other platforms would need a restart here.
    #[cfg(not(windows))]
    app.restart();

    Ok(())
}
