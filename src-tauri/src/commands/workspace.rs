use crate::commands::AppRuntime;
use crate::models::AppStateSnapshot;
use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputDirResult {
    pub ok: bool,
    pub output_dir: Option<String>,
    pub error: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddSourceResult {
    pub ok: bool,
    pub added: usize,
    pub state: AppStateSnapshot,
    pub error: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteClassResult {
    pub ok: bool,
    pub state: AppStateSnapshot,
    pub error: Option<String>,
}

#[tauri::command]
pub async fn get_state(runtime: State<'_, AppRuntime>) -> Result<AppStateSnapshot, String> {
    let sync = runtime.sync.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mgr = sync.lock().map_err(|e| e.to_string())?;
        Ok(mgr.get_state_snapshot())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn pick_output_dir(
    app: AppHandle,
    runtime: State<'_, AppRuntime>,
) -> Result<OutputDirResult, String> {
    let picked = app
        .dialog()
        .file()
        .set_title("Choose Output Directory for Generated Reports")
        .blocking_pick_folder();

    let Some(folder) = picked else {
        let out = runtime
            .sync
            .lock()
            .ok()
            .and_then(|m| m.get_output_dir())
            .map(|p| p.to_string_lossy().to_string());
        return Ok(OutputDirResult {
            ok: false,
            output_dir: out,
            error: None,
        });
    };

    let path = folder
        .into_path()
        .map_err(|e| format!("Invalid folder path: {e}"))?;
    let res = {
        let mut mgr = runtime.sync.lock().map_err(|e| e.to_string())?;
        mgr.set_output_dir(&path)
    };
    match res {
        Ok(abs) => {
            runtime.restart_watcher();
            Ok(OutputDirResult {
                ok: true,
                output_dir: Some(abs.to_string_lossy().to_string()),
                error: None,
            })
        }
        Err(e) => Ok(OutputDirResult {
            ok: false,
            output_dir: None,
            error: Some(e),
        }),
    }
}

#[tauri::command]
pub async fn set_output_dir(
    dir_path: String,
    runtime: State<'_, AppRuntime>,
) -> Result<OutputDirResult, String> {
    let res = {
        let mut mgr = runtime.sync.lock().map_err(|e| e.to_string())?;
        mgr.set_output_dir(&PathBuf::from(&dir_path))
    };
    match res {
        Ok(abs) => {
            runtime.restart_watcher();
            Ok(OutputDirResult {
                ok: true,
                output_dir: Some(abs.to_string_lossy().to_string()),
                error: None,
            })
        }
        Err(e) => Ok(OutputDirResult {
            ok: false,
            output_dir: None,
            error: Some(e),
        }),
    }
}

#[tauri::command]
pub async fn add_source_folder_dialog(
    app: AppHandle,
    runtime: State<'_, AppRuntime>,
) -> Result<AddSourceResult, String> {
    let picked = app
        .dialog()
        .file()
        .set_title("Select Consolidation Folder(s) (Primary / Lower / Higher)")
        .blocking_pick_folders();

    let Some(folders) = picked else {
        let snap = runtime
            .sync
            .lock()
            .map_err(|e| e.to_string())?
            .get_state_snapshot();
        return Ok(AddSourceResult {
            ok: false,
            added: 0,
            state: snap,
            error: None,
        });
    };

    let paths: Vec<String> = folders
        .into_iter()
        .filter_map(|fp| fp.into_path().ok())
        .map(|p| p.to_string_lossy().to_string())
        .collect();

    add_dropped_paths(paths, runtime).await
}

#[tauri::command]
pub async fn add_dropped_paths(
    paths: Vec<String>,
    runtime: State<'_, AppRuntime>,
) -> Result<AddSourceResult, String> {
    let sync = runtime.sync.clone();
    let watcher = runtime.watcher.clone();

    tauri::async_runtime::spawn_blocking(move || {
        let add_res = {
            let mut mgr = sync.lock().map_err(|e| e.to_string())?;
            mgr.add_input_paths(&paths)
        };
        match add_res {
            Ok(added) => {
                if added > 0 {
                    if let Ok(mut w) = watcher.lock() {
                        w.restart(sync.clone());
                    }
                    let snap = {
                        let mut mgr = sync.lock().map_err(|e| e.to_string())?;
                        mgr.sync_all("import", false, None)
                    };
                    Ok(AddSourceResult {
                        ok: true,
                        added,
                        state: snap,
                        error: None,
                    })
                } else {
                    let snap = sync.lock().map_err(|e| e.to_string())?.get_state_snapshot();
                    Ok(AddSourceResult {
                        ok: false,
                        added: 0,
                        state: snap,
                        error: None,
                    })
                }
            }
            Err(err) => {
                let snap = sync.lock().map_err(|e| e.to_string())?.get_state_snapshot();
                Ok(AddSourceResult {
                    ok: false,
                    added: 0,
                    state: snap,
                    error: Some(err),
                })
            }
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn remove_source_folder(
    id: i64,
    runtime: State<'_, AppRuntime>,
) -> Result<AppStateSnapshot, String> {
    let sync = runtime.sync.clone();
    let watcher = runtime.watcher.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let snap = {
            let mut mgr = sync.lock().map_err(|e| e.to_string())?;
            mgr.remove_source_folder(id);
            mgr.get_state_snapshot()
        };
        if let Ok(mut w) = watcher.lock() {
            w.restart(sync.clone());
        }
        Ok(snap)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn sync_now(
    force: Option<bool>,
    export_pdf: Option<bool>,
    runtime: State<'_, AppRuntime>,
) -> Result<AppStateSnapshot, String> {
    let sync = runtime.sync.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut mgr = sync.lock().map_err(|e| e.to_string())?;
        Ok(mgr.sync_all("manual", force.unwrap_or(false), export_pdf))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn set_preferences(
    auto_watch: Option<bool>,
    auto_pdf_on_sync: Option<bool>,
    runtime: State<'_, AppRuntime>,
) -> Result<AppStateSnapshot, String> {
    let snap = {
        let mut mgr = runtime.sync.lock().map_err(|e| e.to_string())?;
        mgr.set_preferences(auto_watch, auto_pdf_on_sync);
        mgr.get_state_snapshot()
    };
    if auto_watch.is_some() {
        runtime.restart_watcher();
    }
    Ok(snap)
}

#[tauri::command]
pub async fn delete_class(
    grade_code: String,
    delete_source_file: bool,
    runtime: State<'_, AppRuntime>,
) -> Result<DeleteClassResult, String> {
    let sync = runtime.sync.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut mgr = sync.lock().map_err(|e| e.to_string())?;
        match mgr.delete_class(&grade_code, delete_source_file) {
            Ok(state) => Ok(DeleteClassResult {
                ok: true,
                state,
                error: None,
            }),
            Err(e) => Ok(DeleteClassResult {
                ok: false,
                state: mgr.get_state_snapshot(),
                error: Some(e),
            }),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn reset_data(
    mode: String,
    runtime: State<'_, AppRuntime>,
) -> Result<AppStateSnapshot, String> {
    let sync = runtime.sync.clone();
    let watcher = runtime.watcher.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let snap = {
            let mut mgr = sync.lock().map_err(|e| e.to_string())?;
            mgr.reset_data(&mode)
        };
        if let Ok(mut w) = watcher.lock() {
            w.restart(sync.clone());
        }
        Ok(snap)
    })
    .await
    .map_err(|e| e.to_string())?
}
