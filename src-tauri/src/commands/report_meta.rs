use crate::commands::AppRuntime;
use crate::models::{AppStateSnapshot, ReportStyleConfig};
use tauri::State;

#[tauri::command]
pub async fn save_report_meta(
    report_title: Option<String>,
    spins_subtitle: Option<String>,
    report_period: String,
    issue_date: String,
    total_school_days: String,
    runtime: State<'_, AppRuntime>,
) -> Result<AppStateSnapshot, String> {
    let sync = runtime.sync.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut mgr = sync.lock().map_err(|e| e.to_string())?;
        Ok(mgr.save_report_meta(
            report_title.as_deref(),
            spins_subtitle.as_deref(),
            &report_period,
            &issue_date,
            &total_school_days,
        ))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn save_grade_promotion(
    grade_code: String,
    enabled: bool,
    text: Option<String>,
    runtime: State<'_, AppRuntime>,
) -> Result<AppStateSnapshot, String> {
    let sync = runtime.sync.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut mgr = sync.lock().map_err(|e| e.to_string())?;
        Ok(mgr.save_grade_promotion(&grade_code, enabled, text.as_deref()))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn save_all_promotions(
    enabled: bool,
    runtime: State<'_, AppRuntime>,
) -> Result<AppStateSnapshot, String> {
    let sync = runtime.sync.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut mgr = sync.lock().map_err(|e| e.to_string())?;
        Ok(mgr.save_all_promotions(enabled))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn save_global_report_style(
    style: ReportStyleConfig,
    clear_overrides: Option<bool>,
    runtime: State<'_, AppRuntime>,
) -> Result<AppStateSnapshot, String> {
    let sync = runtime.sync.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut mgr = sync.lock().map_err(|e| e.to_string())?;
        Ok(mgr.save_global_report_style(style, clear_overrides.unwrap_or(false)))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn save_class_report_style(
    grade_code: String,
    style: Option<ReportStyleConfig>,
    runtime: State<'_, AppRuntime>,
) -> Result<AppStateSnapshot, String> {
    let sync = runtime.sync.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut mgr = sync.lock().map_err(|e| e.to_string())?;
        Ok(mgr.save_class_report_style(&grade_code, style))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn reset_report_style(
    grade_code: Option<String>,
    runtime: State<'_, AppRuntime>,
) -> Result<AppStateSnapshot, String> {
    let sync = runtime.sync.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut mgr = sync.lock().map_err(|e| e.to_string())?;
        Ok(mgr.reset_report_style(grade_code.as_deref()))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn save_class_subject_mode(
    grade_code: String,
    subject_name: String,
    mode: String,
    runtime: State<'_, AppRuntime>,
) -> Result<AppStateSnapshot, String> {
    let sync = runtime.sync.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut mgr = sync.lock().map_err(|e| e.to_string())?;
        Ok(mgr.save_class_subject_mode(&grade_code, &subject_name, &mode))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn save_class_subject_label(
    grade_code: String,
    subject_name: String,
    custom_label: String,
    runtime: State<'_, AppRuntime>,
) -> Result<AppStateSnapshot, String> {
    let sync = runtime.sync.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut mgr = sync.lock().map_err(|e| e.to_string())?;
        Ok(mgr.save_class_subject_label(&grade_code, &subject_name, &custom_label))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn reset_class_subject_modes(
    grade_code: String,
    runtime: State<'_, AppRuntime>,
) -> Result<AppStateSnapshot, String> {
    let sync = runtime.sync.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut mgr = sync.lock().map_err(|e| e.to_string())?;
        Ok(mgr.reset_class_subject_modes(&grade_code))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn set_include_drive_on_sync(
    enabled: bool,
    runtime: State<'_, AppRuntime>,
) -> Result<AppStateSnapshot, String> {
    let sync = runtime.sync.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut mgr = sync.lock().map_err(|e| e.to_string())?;
        Ok(mgr.set_include_drive_on_sync(enabled))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn remove_drive_source(
    id: String,
    runtime: State<'_, AppRuntime>,
) -> Result<AppStateSnapshot, String> {
    let sync = runtime.sync.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut mgr = sync.lock().map_err(|e| e.to_string())?;
        Ok(mgr.remove_drive_source(&id))
    })
    .await
    .map_err(|e| e.to_string())?
}
