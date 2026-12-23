use crate::commands::AppRuntime;
use crate::models::{
    AppStateSnapshot, ClassReportDataDTO, HtmlWriteEntry, PdfRenderJobDTO, SchoolLevel,
};
use serde::Serialize;
use std::fs;
use std::path::Path;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderedPdfResult {
    pub ok: bool,
    pub pdf_path: Option<String>,
    pub page_count: usize,
    pub used_html_fallback: bool,
    pub state: AppStateSnapshot,
    pub error: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchPdfResult {
    pub ok: bool,
    pub pdf_count: usize,
    pub page_count: usize,
    pub pdf_path: Option<String>,
    pub state: AppStateSnapshot,
    pub error: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderedPathResult {
    pub pdf_path: String,
    pub html_path: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ZipExportResult {
    pub ok: bool,
    pub zip_path: Option<String>,
    pub error: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SimpleOkResult {
    pub ok: bool,
    pub error: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DriveSyncResult {
    pub ok: bool,
    pub files_downloaded: usize,
    pub files_skipped: usize,
    pub updated_grades: Vec<String>,
    pub warnings: Vec<String>,
    pub state: AppStateSnapshot,
    pub error: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachLiveFolderResult {
    pub ok: bool,
    pub added: usize,
    pub state: AppStateSnapshot,
    pub error: Option<String>,
}

fn strip_win_unc(p: &Path) -> String {
    let s = p.to_string_lossy().to_string();
    s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
}

fn open_path_native(app: &AppHandle, target: &Path) -> Result<(), String> {
    if !target.exists() {
        return Err(format!("Path does not exist: {}", target.display()));
    }
    let path_str = strip_win_unc(target);
    if app.opener().open_path(&path_str, None::<&str>).is_ok() {
        return Ok(());
    }
    open::that(&path_str).map_err(|e| format!("Could not open '{path_str}': {e}"))
}

#[tauri::command]
pub async fn get_class_report_data(
    grade_code: String,
    runtime: State<'_, AppRuntime>,
) -> Result<ClassReportDataDTO, String> {
    let sync = runtime.sync.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut mgr = sync.lock().map_err(|e| e.to_string())?;
        mgr.get_class_report_data(&grade_code)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn get_all_report_data(
    level_filter: Option<String>,
    runtime: State<'_, AppRuntime>,
) -> Result<Vec<ClassReportDataDTO>, String> {
    let lvl = level_filter
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("all"))
        .map(SchoolLevel::from_str_lossy);
    let sync = runtime.sync.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut mgr = sync.lock().map_err(|e| e.to_string())?;
        mgr.get_all_report_data(lvl)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn resolve_ordered_pdf_path(
    level_filter: Option<String>,
    runtime: State<'_, AppRuntime>,
) -> Result<OrderedPathResult, String> {
    let lvl = level_filter
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("all"))
        .map(SchoolLevel::from_str_lossy);
    let sync = runtime.sync.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mgr = sync.lock().map_err(|e| e.to_string())?;
        let (pdf_p, html_p) = mgr.resolve_ordered_pdf_path(lvl)?;
        Ok(OrderedPathResult {
            pdf_path: pdf_p.to_string_lossy().to_string(),
            html_path: html_p.to_string_lossy().to_string(),
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn write_rendered_html_files(
    files: Vec<HtmlWriteEntry>,
    runtime: State<'_, AppRuntime>,
) -> Result<usize, String> {
    let sync = runtime.sync.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mgr = sync.lock().map_err(|e| e.to_string())?;
        mgr.write_rendered_html_files(&files)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Converts a single JSX-rendered HTML document to exact A5 PDF via headless Edge/Chrome/Brave.
/// If no headless Chromium browser is available on the host, gracefully falls back to opening
/// the saved print-ready HTML file in the OS default browser.
#[tauri::command]
pub async fn export_rendered_pdf(
    html: String,
    pdf_path: String,
    html_path: Option<String>,
    label: String,
    open_after: Option<bool>,
    app: AppHandle,
    runtime: State<'_, AppRuntime>,
) -> Result<RenderedPdfResult, String> {
    let sync = runtime.sync.clone();
    let job = PdfRenderJobDTO {
        html,
        pdf_path: pdf_path.clone(),
        html_path: html_path.clone(),
        label,
    };
    let res = tauri::async_runtime::spawn_blocking(move || {
        let mgr = sync.lock().map_err(|e| e.to_string())?;
        let r = mgr.export_rendered_pdf_jobs(&[job], "pdf");
        let state = mgr.notify_state_changed();
        Ok::<_, String>((r, state))
    })
    .await
    .map_err(|e| e.to_string())??;

    match res.0 {
        Ok((_cnt, page_count)) => {
            if open_after.unwrap_or(false) {
                let _ = open_path_native(&app, Path::new(&pdf_path));
            }
            Ok(RenderedPdfResult {
                ok: true,
                pdf_path: Some(pdf_path),
                page_count,
                used_html_fallback: false,
                state: res.1,
                error: None,
            })
        }
        Err(e) => {
            // Graceful fallback: if headless browser is absent and we wrote HTML, open HTML for browser print
            if open_after.unwrap_or(false) {
                if let Some(hp) = html_path {
                    if Path::new(&hp).is_file() && open_path_native(&app, Path::new(&hp)).is_ok() {
                        return Ok(RenderedPdfResult {
                            ok: true,
                            pdf_path: Some(hp),
                            page_count: 0,
                            used_html_fallback: true,
                            state: res.1,
                            error: None,
                        });
                    }
                }
            }
            Ok(RenderedPdfResult {
                ok: false,
                pdf_path: None,
                page_count: 0,
                used_html_fallback: false,
                state: res.1,
                error: Some(e),
            })
        }
    }
}

#[tauri::command]
pub async fn export_rendered_pdf_batch(
    jobs: Vec<PdfRenderJobDTO>,
    open_first_path: Option<String>,
    app: AppHandle,
    runtime: State<'_, AppRuntime>,
) -> Result<BatchPdfResult, String> {
    let sync = runtime.sync.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        let mgr = sync.lock().map_err(|e| e.to_string())?;
        let r = mgr.export_rendered_pdf_jobs(&jobs, "pdf");
        let state = mgr.notify_state_changed();
        Ok::<_, String>((r, state))
    })
    .await
    .map_err(|e| e.to_string())??;

    match res.0 {
        Ok((pdf_count, page_count)) => {
            if let Some(ref p) = open_first_path {
                let _ = open_path_native(&app, Path::new(p));
            }
            Ok(BatchPdfResult {
                ok: true,
                pdf_count,
                page_count,
                pdf_path: open_first_path,
                state: res.1,
                error: None,
            })
        }
        Err(e) => Ok(BatchPdfResult {
            ok: false,
            pdf_count: 0,
            page_count: 0,
            pdf_path: None,
            state: res.1,
            error: Some(e),
        }),
    }
}

#[tauri::command]
pub async fn export_class_zip(
    level_slug: String,
    grade_slug: String,
    runtime: State<'_, AppRuntime>,
) -> Result<ZipExportResult, String> {
    let sync = runtime.sync.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mgr = sync.lock().map_err(|e| e.to_string())?;
        match mgr.export_class_zip(&level_slug, &grade_slug) {
            Ok(p) => Ok(ZipExportResult {
                ok: true,
                zip_path: Some(p.to_string_lossy().to_string()),
                error: None,
            }),
            Err(e) => Ok(ZipExportResult {
                ok: false,
                zip_path: None,
                error: Some(e),
            }),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn open_path(target_path: String, app: AppHandle) -> Result<SimpleOkResult, String> {
    match open_path_native(&app, Path::new(&target_path)) {
        Ok(()) => Ok(SimpleOkResult {
            ok: true,
            error: None,
        }),
        Err(e) => Ok(SimpleOkResult {
            ok: false,
            error: Some(e),
        }),
    }
}

#[tauri::command]
pub async fn open_external_url(url: String, app: AppHandle) -> Result<SimpleOkResult, String> {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://") && !trimmed.starts_with("http://") {
        return Ok(SimpleOkResult {
            ok: false,
            error: Some("URL must start with https:// or http://".into()),
        });
    }
    if app.opener().open_url(trimmed, None::<&str>).is_ok() || open::that(trimmed).is_ok() {
        Ok(SimpleOkResult {
            ok: true,
            error: None,
        })
    } else {
        Ok(SimpleOkResult {
            ok: false,
            error: Some(format!("Could not open URL '{trimmed}'")),
        })
    }
}

#[tauri::command]
pub async fn add_drive_source(
    url: String,
    label: String,
    level_hint: Option<String>,
    sync_immediately: Option<bool>,
    runtime: State<'_, AppRuntime>,
) -> Result<DriveSyncResult, String> {
    let lvl = level_hint
        .as_deref()
        .map(SchoolLevel::from_str_lossy)
        .unwrap_or(SchoolLevel::Other);
    let sync = runtime.sync.clone();
    let do_sync = sync_immediately.unwrap_or(true);

    let res = tauri::async_runtime::spawn_blocking(move || {
        let mut mgr = sync.lock().map_err(|e| e.to_string())?;
        let rec = match mgr.add_drive_source(&url, &label, lvl) {
            Ok(r) => r,
            Err(e) => {
                let snap = mgr.get_state_snapshot();
                return Ok::<_, String>(DriveSyncResult {
                    ok: false,
                    files_downloaded: 0,
                    files_skipped: 0,
                    updated_grades: Vec::new(),
                    warnings: Vec::new(),
                    state: snap,
                    error: Some(e),
                });
            }
        };
        if !do_sync {
            let snap = mgr.get_state_snapshot();
            return Ok(DriveSyncResult {
                ok: true,
                files_downloaded: 0,
                files_skipped: 0,
                updated_grades: Vec::new(),
                warnings: Vec::new(),
                state: snap,
                error: None,
            });
        }
        match mgr.sync_drive_sources(Some(&rec.id), false) {
            Ok((cnt, skipped, warnings, snap)) => {
                let updated_grades = snap.last_updated_grades.clone();
                Ok(DriveSyncResult {
                    ok: true,
                    files_downloaded: cnt,
                    files_skipped: skipped,
                    updated_grades,
                    warnings,
                    state: snap,
                    error: None,
                })
            }
            Err(e) => {
                let snap = mgr.get_state_snapshot();
                Ok(DriveSyncResult {
                    ok: false,
                    files_downloaded: 0,
                    files_skipped: 0,
                    updated_grades: Vec::new(),
                    warnings: Vec::new(),
                    state: snap,
                    error: Some(e),
                })
            }
        }
    })
    .await
    .map_err(|e| e.to_string())??;

    runtime.restart_watcher();
    Ok(res)
}

#[tauri::command]
pub async fn sync_drive_sources(
    source_id: Option<String>,
    force: Option<bool>,
    runtime: State<'_, AppRuntime>,
) -> Result<DriveSyncResult, String> {
    let sync = runtime.sync.clone();
    let force_full = force.unwrap_or(false);
    let res = tauri::async_runtime::spawn_blocking(move || {
        let mut mgr = sync.lock().map_err(|e| e.to_string())?;
        match mgr.sync_drive_sources(source_id.as_deref(), force_full) {
            Ok((cnt, skipped, warnings, snap)) => {
                let updated_grades = snap.last_updated_grades.clone();
                Ok::<_, String>(DriveSyncResult {
                    ok: true,
                    files_downloaded: cnt,
                    files_skipped: skipped,
                    updated_grades,
                    warnings,
                    state: snap,
                    error: None,
                })
            }
            Err(e) => {
                let snap = mgr.get_state_snapshot();
                Ok(DriveSyncResult {
                    ok: false,
                    files_downloaded: 0,
                    files_skipped: 0,
                    updated_grades: Vec::new(),
                    warnings: Vec::new(),
                    state: snap,
                    error: Some(e),
                })
            }
        }
    })
    .await
    .map_err(|e| e.to_string())??;

    runtime.restart_watcher();
    Ok(res)
}

#[tauri::command]
pub async fn attach_live_drive_folder_dialog(
    app: AppHandle,
    runtime: State<'_, AppRuntime>,
) -> Result<AttachLiveFolderResult, String> {
    let picked = app
        .dialog()
        .file()
        .set_title("Attach Local Google Drive Desktop Consolidation Folder")
        .blocking_pick_folder();
    let Some(folder) = picked else {
        let snap = runtime
            .sync
            .lock()
            .map_err(|e| e.to_string())?
            .get_state_snapshot();
        return Ok(AttachLiveFolderResult {
            ok: false,
            added: 0,
            state: snap,
            error: None,
        });
    };
    let path = folder
        .into_path()
        .map_err(|e| format!("Invalid folder path: {e}"))?;
    let sync = runtime.sync.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        let mut mgr = sync.lock().map_err(|e| e.to_string())?;
        match mgr.attach_live_local_folder(&path) {
            Ok(added) => {
                let snap = mgr.get_state_snapshot();
                Ok::<_, String>(AttachLiveFolderResult {
                    ok: true,
                    added,
                    state: snap,
                    error: None,
                })
            }
            Err(e) => {
                let snap = mgr.get_state_snapshot();
                Ok(AttachLiveFolderResult {
                    ok: false,
                    added: 0,
                    state: snap,
                    error: Some(e),
                })
            }
        }
    })
    .await
    .map_err(|e| e.to_string())??;

    runtime.restart_watcher();
    Ok(res)
}

#[tauri::command]
pub async fn read_report_html(
    file_path: String,
    hide_toolbar: Option<bool>,
) -> Result<String, String> {
    let mut html = fs::read_to_string(&file_path)
        .map_err(|e| format!("Failed reading report HTML '{file_path}': {e}"))?;
    if hide_toolbar.unwrap_or(false) {
        html = html.replace(
            "</head>",
            "<style>.a5-screen-bar,.screen-bar{display:none!important;}</style></head>",
        );
    }
    Ok(html)
}
