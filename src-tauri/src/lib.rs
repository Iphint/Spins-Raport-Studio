pub mod commands;
pub mod core;
pub mod formatters;
pub mod models;
pub mod renderers;
pub mod services;

use crate::commands::AppRuntime;
use crate::core::database::SpinsDatabase;
use crate::services::sync_manager::{SyncManager, WatcherController};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{Emitter, Manager};

fn default_db_path(app: &tauri::App) -> PathBuf {
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| {
            dirs::data_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join("spins-report-studio")
        })
        .join("spins_report_studio.sqlite")
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let db_path = default_db_path(app);
            let db = SpinsDatabase::open(&db_path)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;

            let app_handle_state = app.handle().clone();
            let app_handle_prog = app.handle().clone();

            let on_state = Arc::new(move |snap: &crate::models::AppStateSnapshot| {
                let _ = app_handle_state.emit("spins:state-updated", snap);
            });
            let on_prog = Arc::new(move |ev: &crate::models::ExportProgressEvent| {
                let _ = app_handle_prog.emit("spins:progress", ev);
            });

            let sync = Arc::new(Mutex::new(SyncManager::new(
                db,
                Some(on_state),
                Some(on_prog),
            )));
            let watcher = Arc::new(Mutex::new(WatcherController::new()));

            let runtime = AppRuntime {
                sync: sync.clone(),
                watcher: watcher.clone(),
            };
            runtime.restart_watcher();
            app.manage(runtime);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::workspace::get_state,
            commands::workspace::pick_output_dir,
            commands::workspace::set_output_dir,
            commands::workspace::add_source_folder_dialog,
            commands::workspace::add_dropped_paths,
            commands::workspace::remove_source_folder,
            commands::workspace::sync_now,
            commands::workspace::set_preferences,
            commands::workspace::delete_class,
            commands::workspace::reset_data,
            commands::report_meta::save_report_meta,
            commands::report_meta::save_grade_promotion,
            commands::report_meta::save_all_promotions,
            commands::report_meta::save_global_report_style,
            commands::report_meta::save_class_report_style,
            commands::report_meta::reset_report_style,
            commands::report_meta::save_class_subject_mode,
            commands::report_meta::save_class_subject_label,
            commands::report_meta::reset_class_subject_modes,
            commands::report_meta::set_include_drive_on_sync,
            commands::report_meta::remove_drive_source,
            commands::export::get_class_report_data,
            commands::export::get_all_report_data,
            commands::export::resolve_ordered_pdf_path,
            commands::export::write_rendered_html_files,
            commands::export::export_rendered_pdf,
            commands::export::export_rendered_pdf_batch,
            commands::export::export_class_zip,
            commands::export::open_path,
            commands::export::open_external_url,
            commands::export::add_drive_source,
            commands::export::sync_drive_sources,
            commands::export::attach_live_drive_folder_dialog,
            commands::export::read_report_html,
            commands::archive::add_academic_year,
            commands::archive::remove_academic_year,
            commands::archive::save_archive,
            commands::archive::inspect_archive,
            commands::archive::restore_archive,
            commands::archive::delete_archive,
        ])
        .run(tauri::generate_context!())
        .expect("error while running SpInS Report Studio");
}
