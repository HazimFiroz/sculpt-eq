//! In-app updates: check GitHub releases for a newer signed build, then download and install it.
//! The updater plugin refuses anything not signed with the private key matching the public key in
//! tauri.conf.json. On Windows the new installer runs silently and Sculpt EQ reopens on the new version.

use serde::Serialize;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

#[derive(Default)]
pub struct Pending(pub Mutex<Option<Update>>);

#[derive(Serialize)]
pub struct Info {
    version: String,
    current: String,
    notes: Option<String>,
    date: Option<String>,
}

#[derive(Serialize, Clone)]
struct Progress {
    downloaded: u64,
    total: Option<u64>,
}

/// `None` when this is the newest version (or when GitHub can't be reached: updates are optional).
#[tauri::command]
pub async fn update_check(app: AppHandle, pending: State<'_, Pending>) -> Result<Option<Info>, String> {
    let update = app.updater().map_err(|e| e.to_string())?.check().await.map_err(|e| e.to_string())?;
    let info = update.as_ref().map(|u| Info {
        version: u.version.clone(),
        current: u.current_version.clone(),
        notes: u.body.clone(),
        date: u.date.map(|d| d.to_string()),
    });
    *pending.0.lock().unwrap() = update;
    Ok(info)
}

/// Download (reporting `update-progress` events), verify the signature and install. On Windows the
/// installer takes over and this process exits; Sculpt EQ is reopened when it finishes.
#[tauri::command]
pub async fn update_install(app: AppHandle) -> Result<(), String> {
    let update = app.state::<Pending>().0.lock().unwrap().take().ok_or("No update has been found yet")?;
    let mut downloaded = 0u64;
    let (a, b) = (app.clone(), app.clone());
    update
        .download_and_install(
            move |chunk, total| {
                downloaded += chunk as u64;
                let _ = a.emit("update-progress", Progress { downloaded, total });
            },
            move || {
                let _ = b.emit("update-installing", ());
            },
        )
        .await
        .map_err(|e| e.to_string())
}
