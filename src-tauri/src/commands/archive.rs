use crate::commands::AppRuntime;
use crate::models::{AppStateSnapshot, ArchiveEntryDTO, ArchiveInspectDTO};
use serde::Serialize;
use tauri::State;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveArchiveResult {
    pub ok: bool,
    pub entry: Option<ArchiveEntryDTO>,
    pub state: AppStateSnapshot,
    pub error: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreArchiveResult {
    pub ok: bool,
    pub restored_files: usize,
    pub state: AppStateSnapshot,
    pub error: Option<String>,
}

#[tauri::command]
pub async fn add_academic_year(
    year: String,
    runtime: State<'_, AppRuntime>,
) -> Result<AppStateSnapshot, String> {
    let sync = runtime.sync.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut mgr = sync.lock().map_err(|e| e.to_string())?;
        Ok(mgr.add_academic_year(&year))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn remove_academic_year(
    year: String,
    runtime: State<'_, AppRuntime>,
) -> Result<AppStateSnapshot, String> {
    let sync = runtime.sync.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut mgr = sync.lock().map_err(|e| e.to_string())?;
        Ok(mgr.remove_academic_year(&year))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn save_archive(
    academic_year: String,
    term: String,
    include_reports_copy: bool,
    runtime: State<'_, AppRuntime>,
) -> Result<SaveArchiveResult, String> {
    let sync = runtime.sync.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut mgr = sync.lock().map_err(|e| e.to_string())?;
        match mgr.save_archive(&academic_year, &term, include_reports_copy) {
            Ok((entry, state)) => Ok(SaveArchiveResult {
                ok: true,
                entry: Some(entry),
                state,
                error: None,
            }),
            Err(e) => Ok(SaveArchiveResult {
                ok: false,
                entry: None,
                state: mgr.get_state_snapshot(),
                error: Some(e),
            }),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn inspect_archive(
    db_path: String,
    runtime: State<'_, AppRuntime>,
) -> Result<ArchiveInspectDTO, String> {
    let sync = runtime.sync.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mgr = sync.lock().map_err(|e| e.to_string())?;
        mgr.inspect_archive(&db_path)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn restore_archive(
    folder_path: String,
    runtime: State<'_, AppRuntime>,
) -> Result<RestoreArchiveResult, String> {
    let sync = runtime.sync.clone();
    let watcher = runtime.watcher.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let res = {
            let mut mgr = sync.lock().map_err(|e| e.to_string())?;
            mgr.restore_archive(&folder_path)
        };
        if let Ok(mut w) = watcher.lock() {
            w.restart(sync.clone());
        }
        match res {
            Ok((restored_files, state)) => Ok(RestoreArchiveResult {
                ok: true,
                restored_files,
                state,
                error: None,
            }),
            Err(e) => {
                let state = sync.lock().map_err(|er| er.to_string())?.get_state_snapshot();
                Ok(RestoreArchiveResult {
                    ok: false,
                    restored_files: 0,
                    state,
                    error: Some(e),
                })
            }
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn delete_archive(
    folder_path: String,
    runtime: State<'_, AppRuntime>,
) -> Result<AppStateSnapshot, String> {
    let sync = runtime.sync.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut mgr = sync.lock().map_err(|e| e.to_string())?;
        mgr.delete_archive(&folder_path)
    })
    .await
    .map_err(|e| e.to_string())?
}
