use crate::commands::AppRuntime;
use crate::models::{AppStateSnapshot, SchoolLevel};
use serde::Serialize;
use std::fs;
use std::path::Path;
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrintAllResult {
    pub ok: bool,
    pub class_count: usize,
    pub page_count: usize,
    pub pdf_path: Option<String>,
    pub state: AppStateSnapshot,
    pub error: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchPdfResult {
    pub ok: bool,
    pub pdf_count: usize,
    pub pdf_path: Option<String>,
    pub state: AppStateSnapshot,
    pub error: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SinglePdfResult {
    pub ok: bool,
    pub pdf_path: Option<String>,
    pub state: Option<AppStateSnapshot>,
    pub error: Option<String>,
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
pub async fn export_class_pdf(
    grade_code: String,
    mode: String,
    open_after: Option<bool>,
    app: AppHandle,
    runtime: State<'_, AppRuntime>,
) -> Result<BatchPdfResult, String> {
    let sync = runtime.sync.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        let mut mgr = sync.lock().map_err(|e| e.to_string())?;
        Ok::<_, String>(mgr.export_class_pdf(&grade_code, &mode))
    })
    .await
    .map_err(|e| e.to_string())??;

    match res {
        Ok((pdf_count, bundle_pdf, state)) => {
            if open_after.unwrap_or(false) {
                let _ = open_path_native(&app, &bundle_pdf);
            }
            Ok(BatchPdfResult {
                ok: true,
                pdf_count,
                pdf_path: Some(bundle_pdf.to_string_lossy().to_string()),
                state,
                error: None,
            })
        }
        Err(e) => {
            let state = runtime
                .sync
                .lock()
                .map_err(|er| er.to_string())?
                .get_state_snapshot();
            Ok(BatchPdfResult {
                ok: false,
                pdf_count: 0,
                pdf_path: None,
                state,
                error: Some(e),
            })
        }
    }
}

#[tauri::command]
pub async fn export_all_class_pdfs(
    runtime: State<'_, AppRuntime>,
) -> Result<BatchPdfResult, String> {
    let sync = runtime.sync.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut mgr = sync.lock().map_err(|e| e.to_string())?;
        match mgr.export_all_class_pdfs() {
            Ok((pdf_count, state)) => Ok(BatchPdfResult {
                ok: true,
                pdf_count,
                pdf_path: None,
                state,
                error: None,
            }),
            Err(e) => Ok(BatchPdfResult {
                ok: false,
                pdf_count: 0,
                pdf_path: None,
                state: mgr.get_state_snapshot(),
                error: Some(e),
            }),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Generates a fresh A5 3-Paper PDF for a student (`student_no = Some`) or whole class (`None`),
/// and optionally opens it immediately in the OS PDF viewer (macOS Preview / Windows Edge).
#[tauri::command]
pub async fn export_target_pdf(
    grade_code: String,
    student_no: Option<usize>,
    open_after: Option<bool>,
    app: AppHandle,
    runtime: State<'_, AppRuntime>,
) -> Result<SinglePdfResult, String> {
    let sync = runtime.sync.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        let mut mgr = sync.lock().map_err(|e| e.to_string())?;
        Ok::<_, String>(mgr.export_target_a5_pdf(&grade_code, student_no))
    })
    .await
    .map_err(|e| e.to_string())??;

    match res {
        Ok((pdf_path, state)) => {
            if open_after.unwrap_or(true) {
                if let Err(open_err) = open_path_native(&app, &pdf_path) {
                    return Ok(SinglePdfResult {
                        ok: true,
                        pdf_path: Some(pdf_path.to_string_lossy().to_string()),
                        state: Some(state),
                        error: Some(format!(
                            "PDF saved at {}, but failed to auto-open: {open_err}",
                            pdf_path.display()
                        )),
                    });
                }
            }
            Ok(SinglePdfResult {
                ok: true,
                pdf_path: Some(pdf_path.to_string_lossy().to_string()),
                state: Some(state),
                error: None,
            })
        }
        Err(e) => Ok(SinglePdfResult {
            ok: false,
            pdf_path: None,
            state: None,
            error: Some(e),
        }),
    }
}

/// Generates ONE ordered A5 3-Paper PDF for ALL classes (or a specific school level)
/// in strict order Primary -> Lower -> Higher, students #01..#N, and opens it ready to print!
#[tauri::command]
pub async fn print_all_classes(
    level_filter: Option<String>,
    app: AppHandle,
    runtime: State<'_, AppRuntime>,
) -> Result<PrintAllResult, String> {
    let parsed_level = level_filter
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("all"))
        .map(SchoolLevel::from_str_lossy);

    let sync = runtime.sync.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        let mut mgr = sync.lock().map_err(|e| e.to_string())?;
        Ok::<_, String>(mgr.export_all_classes_ordered_pdf(parsed_level))
    })
    .await
    .map_err(|e| e.to_string())??;

    match res {
        Ok((pdf_path, class_count, page_count, state)) => {
            if let Err(open_err) = open_path_native(&app, &pdf_path) {
                return Ok(PrintAllResult {
                    ok: true,
                    class_count,
                    page_count,
                    pdf_path: Some(pdf_path.to_string_lossy().to_string()),
                    state,
                    error: Some(format!(
                        "Ordered PDF saved at {}, but failed to auto-open: {open_err}",
                        pdf_path.display()
                    )),
                });
            }
            Ok(PrintAllResult {
                ok: true,
                class_count,
                page_count,
                pdf_path: Some(pdf_path.to_string_lossy().to_string()),
                state,
                error: None,
            })
        }
        Err(e) => {
            let state = runtime
                .sync
                .lock()
                .map_err(|er| er.to_string())?
                .get_state_snapshot();
            Ok(PrintAllResult {
                ok: false,
                class_count: 0,
                page_count: 0,
                pdf_path: None,
                state,
                error: Some(e),
            })
        }
    }
}

/// Generates a fresh exact-size A5 3-Paper PDF via native Typst and opens it for crisp OS printing.
#[tauri::command]
pub async fn print_report(
    grade_code: String,
    student_no: Option<usize>,
    app: AppHandle,
    runtime: State<'_, AppRuntime>,
) -> Result<SinglePdfResult, String> {
    export_target_pdf(grade_code, student_no, Some(true), app, runtime).await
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
pub async fn read_report_html(
    file_path: String,
    hide_toolbar: Option<bool>,
) -> Result<String, String> {
    let mut html = fs::read_to_string(&file_path)
        .map_err(|e| format!("Failed reading report HTML '{file_path}': {e}"))?;
    if hide_toolbar.unwrap_or(false) {
        html = html.replace(
            "</head>",
            "<style>.screen-bar{display:none!important;}</style></head>",
        );
    }
    Ok(html)
}
