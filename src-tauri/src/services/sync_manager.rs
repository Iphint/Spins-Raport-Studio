//! SyncManager (Fully JSX A5 3-Paper Architecture):
//! Orchestrates Managed Consolidation Workspace (<OutputDir>/Consolidation/),
//! incremental SHA-256 Excel sync, SQLite storage, JSX report data serving,
//! headless Chromium/Edge A5 PDF rendering, `notify` Auto-Watch, and native ZIP export.

use crate::core::database::SpinsDatabase;
use crate::core::excel_parser::parse_workbook;
use crate::formatters::{
    default_promotion_text, detect_level_from_filename, detect_level_from_folder,
    infer_total_school_days, safe_filename,
};
use crate::models::{
    AppAssetsDTO, AppStateSnapshot, ArchiveEntryDTO, ArchiveInspectDTO, AuditIssue, AuditTotals,
    ClassReportDataDTO, ClassSummaryDTO, ClassWorkbookData, DriveSourceRecord, ExportProgressEvent,
    HtmlWriteEntry, PdfRenderJobDTO, ReportStyleConfig, ResolvedReportOptions, SchoolLevel,
    Severity, StoredFileRecord, StudentSummaryDTO, SyncRunRecord,
};
use crate::renderers::assets::{
    corsiva_font_face_css, logo_cambridge_dark_data_uri, logo_it_staff_data_uri,
    logo_seal_data_uri,
};
use crate::renderers::pdf_browser::render_html_to_pdf_file;
use crate::services::archive_service::{
    delete_archive as delete_archive_dir, inspect_archive_db, list_archives, normalize_year_label,
    restore_consolidation_from_archive, save_term_archive,
};
use crate::services::drive_sync::{
    parse_google_drive_url, pull_drive_source_to_consolidation, ParsedDriveUrl,
};
use crate::services::workspace_files::{
    canonical_bucket_name, clean_canonical_path, clear_workspace_output, copy_folder_xlsx,
    is_inside_dir, list_open_excel_locks, list_xlsx_in_dir, natural_grade_sort,
    remove_class_output_files, sha256_file,
};
use crate::services::zip_service::create_class_zip_archive;
use chrono::Utc;
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, UNIX_EPOCH};

pub const A5_TEMPLATE_VERSION: &str = "jsx_a5_v2_subject_modes";

pub type StateCallback = Arc<dyn Fn(&AppStateSnapshot) + Send + Sync>;
pub type ProgressCallback = Arc<dyn Fn(&ExportProgressEvent) + Send + Sync>;

pub struct SyncManager {
    db: SpinsDatabase,
    workbook_cache: HashMap<String, ClassWorkbookData>,
    last_updated_grades: Vec<String>,
    is_syncing: bool,
    on_state_changed: Option<StateCallback>,
    on_progress: Option<ProgressCallback>,
}

impl SyncManager {
    pub fn new(
        db: SpinsDatabase,
        on_state_changed: Option<StateCallback>,
        on_progress: Option<ProgressCallback>,
    ) -> Self {
        Self {
            db,
            workbook_cache: HashMap::new(),
            last_updated_grades: Vec::new(),
            is_syncing: false,
            on_state_changed,
            on_progress,
        }
    }

    pub fn set_callbacks(&mut self, on_state: StateCallback, on_progress: ProgressCallback) {
        self.on_state_changed = Some(on_state);
        self.on_progress = Some(on_progress);
    }

    fn emit_state(&self) {
        if let Some(cb) = &self.on_state_changed {
            // Omit ~326 KB static base64 assets on incremental broadcasts (cached on frontend)
            let snap = self.build_state_snapshot(false);
            cb(&snap);
        }
    }

    fn emit_progress(&self, stage: &str, current: usize, total: usize, message: impl Into<String>) {
        if let Some(cb) = &self.on_progress {
            cb(&ExportProgressEvent {
                stage: stage.to_string(),
                current,
                total,
                message: message.into(),
            });
        }
    }

    pub fn get_output_dir(&self) -> Option<PathBuf> {
        self.db
            .get_setting("output_dir")
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
    }

    pub fn set_output_dir(&mut self, dir_path: &Path) -> Result<PathBuf, String> {
        let prev_out = self.get_output_dir();
        fs::create_dir_all(dir_path)
            .map_err(|e| format!("Failed creating output dir '{}': {e}", dir_path.display()))?;
        let abs = clean_canonical_path(dir_path);
        fs::create_dir_all(abs.join("Consolidation"))
            .map_err(|e| format!("Failed creating Consolidation dir: {e}"))?;

        if let Some(prev) = prev_out {
            let prev_abs = clean_canonical_path(&prev);
            if prev_abs != abs {
                let prev_cons_root = prev_abs.join("Consolidation");
                for sf in self.db.list_source_folders() {
                    let sf_path = PathBuf::from(&sf.folder_path);
                    if is_inside_dir(&sf_path, &prev_cons_root) && sf_path.exists() {
                        let rel_sub = sf_path
                            .strip_prefix(&prev_cons_root)
                            .ok()
                            .filter(|p| !p.as_os_str().is_empty())
                            .map(|p| p.to_path_buf())
                            .unwrap_or_else(|| PathBuf::from(&sf.label));
                        let next_folder = abs.join("Consolidation").join(rel_sub);
                        let _ = copy_folder_xlsx(&sf_path, &next_folder);
                        self.db.update_source_folder_path(sf.id, &next_folder);
                    }
                }
                self.workbook_cache.clear();
            }
        }

        self.db.set_setting("output_dir", &abs.to_string_lossy());
        self.emit_state();
        Ok(abs)
    }

    pub fn get_auto_watch(&self) -> bool {
        match self.db.get_setting("auto_watch") {
            None => true,
            Some(v) => v == "true",
        }
    }

    pub fn get_auto_pdf_on_sync(&self) -> bool {
        self.db.get_setting("auto_pdf_on_sync").as_deref() == Some("true")
    }

    pub fn set_preferences(&mut self, auto_watch: Option<bool>, auto_pdf_on_sync: Option<bool>) {
        if let Some(aw) = auto_watch {
            self.db
                .set_setting("auto_watch", if aw { "true" } else { "false" });
        }
        if let Some(ap) = auto_pdf_on_sync {
            self.db
                .set_setting("auto_pdf_on_sync", if ap { "true" } else { "false" });
        }
        self.emit_state();
    }

    fn compute_inferred_school_days(&self) -> Option<i64> {
        let cached: Vec<&ClassWorkbookData> = self.workbook_cache.values().collect();
        if let Some(d) = infer_total_school_days(&cached) {
            return Some(d);
        }
        let mut max_days: i64 = 0;
        for r in self.db.list_file_records() {
            for s in &r.class_summary.students {
                if let Some(d) = s.attendance_days {
                    if d > max_days {
                        max_days = d;
                    }
                }
            }
        }
        if max_days > 0 {
            Some(max_days)
        } else {
            None
        }
    }

    fn import_folder_into_workspace(
        &self,
        src_dir: &Path,
        folder_label: &str,
        level_hint: SchoolLevel,
        output_dir: &Path,
    ) -> Result<PathBuf, String> {
        let clean_label = if folder_label.trim().is_empty() {
            canonical_bucket_name(level_hint).to_string()
        } else {
            folder_label.trim().to_string()
        };
        let dest_dir = output_dir.join("Consolidation").join(&clean_label);
        copy_folder_xlsx(src_dir, &dest_dir)?;
        self.db
            .upsert_source_folder(&dest_dir, &clean_label, level_hint);
        Ok(dest_dir)
    }

    pub fn add_input_paths(&mut self, input_paths: &[String]) -> Result<usize, String> {
        let output_dir = self.get_output_dir().ok_or_else(|| {
            "Please choose an Output Directory first before adding Consolidation folders."
                .to_string()
        })?;

        let mut added = 0usize;
        let skip_names = [
            "output",
            "desktop_app",
            "rust-migration",
            "raport_generator",
            "skills",
            "agent",
            "node_modules",
        ];

        for raw in input_paths {
            let p = PathBuf::from(raw);
            if raw.is_empty() || !p.exists() {
                continue;
            }
            let abs = clean_canonical_path(&p);

            if abs.is_dir() {
                let direct_xlsx = list_xlsx_in_dir(&abs);
                if !direct_xlsx.is_empty() {
                    let base = abs
                        .file_name()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_else(|| "Consolidation".into());
                    let first_fname = direct_xlsx[0]
                        .file_name()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_default();
                    let lvl = detect_level_from_folder(&base)
                        .unwrap_or_else(|| detect_level_from_filename(&first_fname));
                    self.import_folder_into_workspace(&abs, &base, lvl, &output_dir)?;
                    added += 1;
                } else {
                    let mut found_child = false;
                    if let Ok(rd) = fs::read_dir(&abs) {
                        for entry in rd.filter_map(Result::ok) {
                            let child_name = entry.file_name().to_string_lossy().to_string();
                            if child_name.starts_with('.')
                                || skip_names.contains(&child_name.to_lowercase().as_str())
                            {
                                continue;
                            }
                            let cpath = entry.path();
                            if !cpath.is_dir() {
                                continue;
                            }
                            let child_xlsx = list_xlsx_in_dir(&cpath);
                            if !child_xlsx.is_empty()
                                || detect_level_from_folder(&child_name).is_some()
                                || child_name.to_lowercase().contains("consolidation")
                            {
                                let lvl = detect_level_from_folder(&child_name).unwrap_or_else(|| {
                                    child_xlsx
                                        .first()
                                        .and_then(|f| f.file_name())
                                        .map(|s| detect_level_from_filename(&s.to_string_lossy()))
                                        .unwrap_or(SchoolLevel::Other)
                                });
                                self.import_folder_into_workspace(
                                    &cpath,
                                    &child_name,
                                    lvl,
                                    &output_dir,
                                )?;
                                added += 1;
                                found_child = true;
                            }
                        }
                    }
                    if !found_child {
                        let base = abs
                            .file_name()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_else(|| "Consolidation".into());
                        let lvl = detect_level_from_folder(&base).unwrap_or(SchoolLevel::Other);
                        self.import_folder_into_workspace(&abs, &base, lvl, &output_dir)?;
                        added += 1;
                    }
                }
            } else if abs.is_file() {
                let fname = abs
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default();
                if fname.to_lowercase().ends_with(".xlsx") && !fname.starts_with("~$") {
                    let lvl = detect_level_from_filename(&fname);
                    let bucket = canonical_bucket_name(lvl);
                    let dest_dir = output_dir.join("Consolidation").join(bucket);
                    fs::create_dir_all(&dest_dir)
                        .map_err(|e| format!("Failed creating bucket dir: {e}"))?;
                    let dest_file = dest_dir.join(&fname);
                    let dest_canon = clean_canonical_path(&dest_file);
                    if abs != dest_canon {
                        fs::copy(&abs, &dest_file)
                            .map_err(|e| format!("Failed copying Excel file: {e}"))?;
                    }
                    self.db.upsert_source_folder(&dest_dir, bucket, lvl);
                    added += 1;
                }
            }
        }

        self.emit_state();
        Ok(added)
    }

    pub fn remove_source_folder(&mut self, id: i64) {
        if let Some(output_dir) = self.get_output_dir() {
            if let Some(target) = self
                .db
                .list_source_folders()
                .into_iter()
                .find(|f| f.id == id)
            {
                let managed_root = output_dir.join("Consolidation");
                let tp = PathBuf::from(&target.folder_path);
                if is_inside_dir(&tp, &managed_root) && tp.exists() {
                    let _ = fs::remove_dir_all(&tp);
                }
            }
        }
        self.db.remove_source_folder(id);
        self.workbook_cache.clear();
        self.emit_state();
    }

    fn build_class_summary(
        &self,
        wb: &ClassWorkbookData,
        output_dir: &Path,
        _inferred_days: Option<i64>,
    ) -> Result<ClassSummaryDTO, String> {
        let level_slug = safe_filename(wb.level.as_str());
        let grade_slug = safe_filename(&format!("Grade_{}", wb.grade_code));

        let html_dir = output_dir
            .join("Reports_A5")
            .join(&level_slug)
            .join(&grade_slug);
        fs::create_dir_all(&html_dir)
            .map_err(|e| format!("Failed creating A5 report directory: {e}"))?;
        let bundle_html_path = html_dir.join(format!("_ALL_{grade_slug}_A5.html"));

        let pdf_a5_dir = output_dir.join("PDF_A5").join(&level_slug).join(&grade_slug);
        let bundle_pdf_path = output_dir
            .join("PDF_A5")
            .join(&level_slug)
            .join(format!("{grade_slug}_ALL_A5.pdf"));

        let mut students_dto: Vec<StudentSummaryDTO> = Vec::with_capacity(wb.students.len());
        for s in &wb.students {
            let base = format!("{:02}_{}", s.no, safe_filename(&s.name));
            let html_path = html_dir.join(format!("{base}_A5.html"));
            let pdf_path = pdf_a5_dir.join(format!("{base}_A5.pdf"));
            let pdf_exists = pdf_path.is_file();

            students_dto.push(StudentSummaryDTO {
                no: s.no,
                name: s.name.clone(),
                assessed: s.subjects_assessed,
                total_subjects: s.total_subjects,
                avg: s.average_marks_display.clone(),
                grade: s.overall_grade.clone(),
                attendance: s.attendance.clone(),
                attendance_days: s.attendance_days,
                has_comment: !s.comment.is_empty(),
                html_path: html_path.to_string_lossy().to_string(),
                pdf_path: pdf_path.to_string_lossy().to_string(),
                pdf_exists,
            });
        }

        let err_count = wb
            .issues
            .iter()
            .filter(|i| i.severity == Severity::Error)
            .count();
        let warn_count = wb
            .issues
            .iter()
            .filter(|i| i.severity == Severity::Warning)
            .count();

        let mut subjects: Vec<String> = Vec::new();
        let mut seen_subj: HashSet<String> = HashSet::new();
        for s in &wb.students {
            for subj in &s.subjects {
                let k = subj.name.trim().to_lowercase();
                if !k.is_empty() && seen_subj.insert(k) {
                    subjects.push(subj.name.clone());
                }
            }
        }

        let meta = self.db.get_report_meta();
        let promo_cfg = meta.grade_promotions.get(&wb.grade_code);
        let def_promo = default_promotion_text(&wb.grade_code);

        Ok(ClassSummaryDTO {
            level: wb.level,
            level_slug,
            grade_code: wb.grade_code.clone(),
            grade_slug,
            grade_display: wb.grade_display.clone(),
            file_name: wb.file_name.clone(),
            source_file_path: wb.file_path.clone(),
            folder_path: html_dir.to_string_lossy().to_string(),
            bundle_html_path: bundle_html_path.to_string_lossy().to_string(),
            bundle_pdf_exists: bundle_pdf_path.is_file(),
            bundle_pdf_path: bundle_pdf_path.to_string_lossy().to_string(),
            promotion_enabled: promo_cfg.map(|p| p.enabled).unwrap_or(false),
            promotion_text: promo_cfg
                .map(|p| p.text.clone())
                .filter(|t| !t.trim().is_empty())
                .unwrap_or_else(|| def_promo.clone()),
            default_promotion_text: def_promo,
            error_count: err_count,
            warning_count: warn_count,
            subjects,
            students: students_dto,
        })
    }

    pub fn sync_all(
        &mut self,
        trigger: &str,
        force: bool,
        export_pdf_override: Option<bool>,
    ) -> AppStateSnapshot {
        let Some(output_dir) = self.get_output_dir() else {
            return self.get_state_snapshot();
        };
        if self.is_syncing {
            return self.get_state_snapshot();
        }

        self.is_syncing = true;
        let template_outdated = self.db.get_setting("a5_template_version").as_deref()
            != Some(A5_TEMPLATE_VERSION);
        let effective_force = force || template_outdated;
        let _ = export_pdf_override;
        let started_at = Utc::now().to_rfc3339();
        self.emit_state();

        let folders = self.db.list_source_folders();
        let existing_by_path: HashMap<String, StoredFileRecord> = self
            .db
            .list_file_records()
            .into_iter()
            .map(|r| (r.file_path.clone(), r))
            .collect();
        let mut valid_paths: HashSet<String> = HashSet::new();

        let mut all_targets: Vec<(i64, SchoolLevel, PathBuf)> = Vec::new();
        for f in &folders {
            let fp_dir = PathBuf::from(&f.folder_path);
            if !fp_dir.exists() {
                continue;
            }
            for fp in list_xlsx_in_dir(&fp_dir) {
                all_targets.push((f.id, f.level_hint, fp));
            }
        }

        self.emit_progress(
            "sync-scan",
            0,
            all_targets.len(),
            format!(
                "Checking {} Excel workbook(s) for changes...",
                all_targets.len()
            ),
        );

        let mut files_checked = 0usize;
        let mut touched_folders: HashSet<i64> = HashSet::new();
        let mut to_parse: Vec<(i64, SchoolLevel, PathBuf, f64, i64, Option<String>)> = Vec::new();

        // Phase 1a: fast metadata & SHA-256 change detection
        for (folder_id, level_hint, fp) in &all_targets {
            files_checked += 1;
            let fp_str = fp.to_string_lossy().to_string();
            valid_paths.insert(fp_str.clone());
            touched_folders.insert(*folder_id);

            let meta = match fs::metadata(fp) {
                Ok(m) => m,
                Err(_) => continue,
            };
            let mtime_ms = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs_f64() * 1000.0)
                .unwrap_or(0.0);
            let size_bytes = meta.len() as i64;

            let mut needs_parse = effective_force;
            let mut hash_opt: Option<String> = None;

            if let Some(prev) = existing_by_path.get(&fp_str) {
                if !needs_parse
                    && ((prev.mtime_ms - mtime_ms).abs() > 1.0 || prev.size_bytes != size_bytes)
                {
                    if let Ok(h) = sha256_file(fp) {
                        if h != prev.sha256 {
                            needs_parse = true;
                        }
                        hash_opt = Some(h);
                    } else {
                        needs_parse = true;
                    }
                }
            } else {
                needs_parse = true;
            }

            if needs_parse {
                to_parse.push((*folder_id, *level_hint, fp.clone(), mtime_ms, size_bytes, hash_opt));
            }
        }

        // Phase 1b: parallel multi-core Excel workbook parsing via Rayon
        let parse_total = to_parse.len();
        let parse_done = AtomicUsize::new(0);
        let prog_cb = self.on_progress.clone();
        if parse_total > 0 {
            self.emit_progress(
                "sync-parse",
                0,
                parse_total,
                format!("Parsing {parse_total} updated workbook(s) in parallel..."),
            );
        } else {
            self.emit_progress(
                "sync-parse",
                files_checked.max(1),
                files_checked.max(1),
                format!("All {files_checked} workbook(s) unchanged — data already up to date."),
            );
        }
        let parsed_now: Vec<(i64, PathBuf, f64, i64, String, ClassWorkbookData)> = to_parse
            .into_par_iter()
            .filter_map(|(folder_id, level_hint, fp, mtime_ms, size_bytes, hash_opt)| {
                let sha = hash_opt.unwrap_or_else(|| sha256_file(&fp).unwrap_or_default());
                let res = parse_workbook(&fp, Some(level_hint));
                let c = parse_done.fetch_add(1, Ordering::Relaxed) + 1;
                if let Some(ref f) = prog_cb {
                    let fname = fp
                        .file_name()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_default();
                    f(&ExportProgressEvent {
                        stage: "sync-parse".to_string(),
                        current: c,
                        total: parse_total,
                        message: format!("Parsed {fname} ({c}/{parse_total})"),
                    });
                }
                match res {
                    Ok(wb) => Some((folder_id, fp, mtime_ms, size_bytes, sha, wb)),
                    Err(e) => {
                        eprintln!("Parse error on {}: {}", fp.display(), e);
                        None
                    }
                }
            })
            .collect();

        let files_updated = parsed_now.len();
        self.last_updated_grades = parsed_now
            .iter()
            .map(|(_, _, _, _, _, wb)| wb.grade_code.clone())
            .collect();
        for (_, fp, _, _, _, wb) in &parsed_now {
            self.workbook_cache
                .insert(fp.to_string_lossy().to_string(), wb.clone());
        }

        // Remove records for deleted files
        self.db.delete_file_records_not_in(&valid_paths);
        self.workbook_cache.retain(|k, _| valid_paths.contains(k));

        // Infer total school days across all parsed + cached records
        let inferred_days = self.compute_inferred_school_days();

        // Phase 2: upsert DB records (JSX frontend renders HTML & headless browser renders PDF)
        for (folder_id, fp, mtime_ms, size_bytes, sha, wb) in parsed_now {
            let fp_str = fp.to_string_lossy().to_string();

            if let Ok(summary) = self.build_class_summary(&wb, &output_dir, inferred_days) {
                let rec = StoredFileRecord {
                    file_path: fp_str,
                    folder_id,
                    file_name: wb.file_name.clone(),
                    level: wb.level,
                    grade_code: wb.grade_code.clone(),
                    grade_display: wb.grade_display.clone(),
                    mtime_ms,
                    size_bytes,
                    sha256: sha,
                    student_count: wb.students.len(),
                    error_count: summary.error_count,
                    warning_count: summary.warning_count,
                    class_summary: summary.clone(),
                    issues: wb.issues.clone(),
                    last_parsed_at: Utc::now().to_rfc3339(),
                };
                self.db.upsert_file_record(&rec);
            }
        }

        for fid in touched_folders {
            self.db.touch_source_folder_synced(fid);
        }

        // Phase 4: write audit_report.json & sync_runs log
        let records = self.db.list_file_records();
        let total_classes = records.len();
        let total_students: usize = records.iter().map(|r| r.student_count).sum();
        let errors_count: usize = records.iter().map(|r| r.error_count).sum();
        let warnings_count: usize = records.iter().map(|r| r.warning_count).sum();
        let all_issues: Vec<AuditIssue> = records.iter().flat_map(|r| r.issues.clone()).collect();

        let audit_payload = serde_json::json!({
            "generatedAt": Utc::now().to_rfc3339(),
            "totals": {
                "classes": total_classes,
                "students": total_students,
                "errors": errors_count,
                "warnings": warnings_count,
            },
            "issues": all_issues,
        });
        let _ = fs::write(
            output_dir.join("audit_report.json"),
            serde_json::to_string_pretty(&audit_payload).unwrap_or_default(),
        );

        let finished_at = Utc::now().to_rfc3339();
        let summary_text = if files_updated > 0 {
            format!(
                "Updated {files_updated}/{files_checked} workbooks · {total_classes} classes · {total_students} students"
            )
        } else {
            format!("All {files_checked} workbooks up to date · {total_classes} classes")
        };

        self.db.insert_sync_run(&SyncRunRecord {
            id: 0,
            trigger: trigger.to_string(),
            started_at,
            finished_at,
            files_checked,
            files_updated,
            total_classes,
            total_students,
            errors_count,
            warnings_count,
            status: "OK".to_string(),
            summary: summary_text.clone(),
        });

        self.db
            .set_setting("a5_template_version", A5_TEMPLATE_VERSION);
        self.is_syncing = false;
        self.emit_progress(
            "sync-done",
            total_classes.max(1),
            total_classes.max(1),
            summary_text,
        );
        let snap = self.get_state_snapshot();
        self.emit_state();
        snap
    }

    /// Runs JSX-generated HTML -> A5 PDF jobs via headless Chromium/Edge with bounded concurrency (max 4).
    pub fn export_rendered_pdf_jobs(
        &self,
        jobs: &[PdfRenderJobDTO],
        stage: &str,
    ) -> Result<(usize, usize), String> {
        if jobs.is_empty() {
            return Ok((0, 0));
        }
        let output_dir = self
            .get_output_dir()
            .ok_or_else(|| "Output directory not set".to_string())?;
        let total = jobs.len();
        let done = AtomicUsize::new(0);
        let cb = self.on_progress.clone();
        let stage_s = stage.to_string();

        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(4.min(total))
            .build()
            .map_err(|e| format!("Failed creating PDF thread pool: {e}"))?;

        let results: Vec<Result<usize, String>> = pool.install(|| {
            jobs.par_iter()
                .map(|job| {
                    let pdf_p = PathBuf::from(&job.pdf_path);
                    if !is_inside_dir(&pdf_p, &output_dir) {
                        return Err(format!(
                            "Refusing to write PDF outside workspace: {}",
                            pdf_p.display()
                        ));
                    }
                    if let Some(hp) = &job.html_path {
                        let html_p = PathBuf::from(hp);
                        if is_inside_dir(&html_p, &output_dir) {
                            if let Some(parent) = html_p.parent() {
                                let _ = fs::create_dir_all(parent);
                            }
                            let _ = fs::write(&html_p, &job.html);
                        }
                    }
                    let res = render_html_to_pdf_file(&job.html, &pdf_p);
                    let c = done.fetch_add(1, Ordering::Relaxed) + 1;
                    if let Some(ref f) = cb {
                        f(&ExportProgressEvent {
                            stage: stage_s.clone(),
                            current: c,
                            total,
                            message: format!("Exporting A5 PDF ({c}/{total}): {}", job.label),
                        });
                    }
                    res
                })
                .collect()
        });

        let mut ok_count = 0usize;
        let mut total_pages = 0usize;
        let mut first_err: Option<String> = None;
        for r in results {
            match r {
                Ok(pages) => {
                    ok_count += 1;
                    total_pages += pages;
                }
                Err(e) => {
                    if first_err.is_none() {
                        first_err = Some(e);
                    }
                }
            }
        }
        if let Some(e) = first_err {
            if ok_count == 0 {
                return Err(e);
            }
        }
        Ok((ok_count, total_pages))
    }

    pub fn write_rendered_html_files(&self, files: &[HtmlWriteEntry]) -> Result<usize, String> {
        let output_dir = self
            .get_output_dir()
            .ok_or_else(|| "Output directory not set".to_string())?;
        let mut written = 0usize;
        for entry in files {
            let p = PathBuf::from(&entry.file_path);
            if !is_inside_dir(&p, &output_dir) {
                return Err(format!(
                    "Refusing to write HTML outside workspace: {}",
                    p.display()
                ));
            }
            if let Some(parent) = p.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed creating HTML directory: {e}"))?;
            }
            fs::write(&p, &entry.html)
                .map_err(|e| format!("Failed writing HTML '{}': {e}", p.display()))?;
            written += 1;
        }
        Ok(written)
    }

    /// Returns full student records + resolved options + output paths for one class so React JSX can render it.
    pub fn get_class_report_data(&mut self, grade_code: &str) -> Result<ClassReportDataDTO, String> {
        let rec = self
            .db
            .list_file_records()
            .into_iter()
            .find(|r| r.grade_code == grade_code)
            .ok_or_else(|| format!("Class '{grade_code}' not found"))?;
        let wb = self
            .ensure_workbook_loaded(&rec.file_path, rec.level)
            .ok_or_else(|| format!("Source Excel workbook missing for '{grade_code}'"))?;
        let inferred_days = self.compute_inferred_school_days();
        let options = self.db.resolve_report_options(&wb.grade_code, inferred_days);

        Ok(ClassReportDataDTO {
            level: rec.level,
            level_slug: rec.class_summary.level_slug,
            grade_code: rec.grade_code,
            grade_slug: rec.class_summary.grade_slug,
            grade_display: rec.grade_display,
            bundle_html_path: rec.class_summary.bundle_html_path,
            bundle_pdf_path: rec.class_summary.bundle_pdf_path,
            student_html_paths: rec
                .class_summary
                .students
                .iter()
                .map(|s| s.html_path.clone())
                .collect(),
            student_pdf_paths: rec
                .class_summary
                .students
                .iter()
                .map(|s| s.pdf_path.clone())
                .collect(),
            students: wb.students,
            options,
        })
    }

    /// Returns ordered report data for all classes (Primary -> Lower -> Higher) or a specific level.
    pub fn get_all_report_data(
        &mut self,
        level_filter: Option<SchoolLevel>,
    ) -> Result<Vec<ClassReportDataDTO>, String> {
        let mut records = self.db.list_file_records();
        records.sort_by(|a, b| natural_grade_sort(&a.class_summary, &b.class_summary));
        let filtered: Vec<StoredFileRecord> = records
            .into_iter()
            .filter(|r| level_filter.map(|lvl| r.level == lvl).unwrap_or(true))
            .collect();
        let inferred_days = self.compute_inferred_school_days();

        let mut out = Vec::with_capacity(filtered.len());
        for rec in filtered {
            if let Some(wb) = self.ensure_workbook_loaded(&rec.file_path, rec.level) {
                let options = self.db.resolve_report_options(&wb.grade_code, inferred_days);
                out.push(ClassReportDataDTO {
                    level: rec.level,
                    level_slug: rec.class_summary.level_slug,
                    grade_code: rec.grade_code,
                    grade_slug: rec.class_summary.grade_slug,
                    grade_display: rec.grade_display,
                    bundle_html_path: rec.class_summary.bundle_html_path,
                    bundle_pdf_path: rec.class_summary.bundle_pdf_path,
                    student_html_paths: rec
                        .class_summary
                        .students
                        .iter()
                        .map(|s| s.html_path.clone())
                        .collect(),
                    student_pdf_paths: rec
                        .class_summary
                        .students
                        .iter()
                        .map(|s| s.pdf_path.clone())
                        .collect(),
                    students: wb.students,
                    options,
                });
            }
        }
        Ok(out)
    }

    pub fn resolve_ordered_pdf_path(
        &self,
        level_filter: Option<SchoolLevel>,
    ) -> Result<(PathBuf, PathBuf), String> {
        let output_dir = self
            .get_output_dir()
            .ok_or_else(|| "Output directory not set".to_string())?;
        let scope_slug = match level_filter {
            Some(lvl) => safe_filename(lvl.as_str()),
            None => "ALL_CLASSES".to_string(),
        };
        let pdf_path = output_dir
            .join("PDF_A5")
            .join(format!("_PRINT_ALL_{scope_slug}_A5.pdf"));
        let html_path = output_dir
            .join("Reports_A5")
            .join(format!("_PRINT_ALL_{scope_slug}_A5.html"));
        Ok((pdf_path, html_path))
    }

    pub fn notify_state_changed(&self) -> AppStateSnapshot {
        let snap = self.get_state_snapshot();
        self.emit_state();
        snap
    }

    fn ensure_workbook_loaded(
        &mut self,
        file_path: &str,
        level_hint: SchoolLevel,
    ) -> Option<ClassWorkbookData> {
        if let Some(wb) = self.workbook_cache.get(file_path) {
            return Some(wb.clone());
        }
        let p = Path::new(file_path);
        if !p.exists() {
            return None;
        }
        if let Ok(wb) = parse_workbook(p, Some(level_hint)) {
            self.workbook_cache
                .insert(file_path.to_string(), wb.clone());
            return Some(wb);
        }
        None
    }

    fn rerender_grades(&mut self, target_grade: Option<&str>) {
        let Some(output_dir) = self.get_output_dir() else {
            return;
        };
        let records = self.db.list_file_records();
        let inferred_days = self.compute_inferred_school_days();

        for rec in records {
            if let Some(gc) = target_grade {
                if rec.grade_code != gc {
                    continue;
                }
            }
            if let Some(wb) = self.ensure_workbook_loaded(&rec.file_path, rec.level) {
                if let Ok(summary) = self.build_class_summary(&wb, &output_dir, inferred_days) {
                    let mut updated = rec;
                    updated.class_summary = summary;
                    self.db.upsert_file_record(&updated);
                }
            }
        }
        self.emit_state();
    }

    pub fn save_report_meta(
        &mut self,
        report_title: Option<&str>,
        spins_subtitle: Option<&str>,
        report_period: &str,
        issue_date: &str,
        total_school_days: &str,
    ) -> AppStateSnapshot {
        self.db.set_report_meta(
            report_title,
            spins_subtitle,
            report_period,
            issue_date,
            total_school_days,
        );
        self.rerender_grades(None);
        self.get_state_snapshot()
    }

    pub fn save_grade_promotion(
        &mut self,
        grade_code: &str,
        enabled: bool,
        text: Option<&str>,
    ) -> AppStateSnapshot {
        self.db.set_grade_promotion(grade_code, enabled, text);
        self.rerender_grades(Some(grade_code));
        self.get_state_snapshot()
    }

    pub fn save_all_promotions(&mut self, enabled: bool) -> AppStateSnapshot {
        let grades: Vec<String> = self
            .db
            .list_file_records()
            .into_iter()
            .map(|r| r.grade_code)
            .collect();
        self.db.set_all_promotions(&grades, enabled);
        self.rerender_grades(None);
        self.get_state_snapshot()
    }

    pub fn save_global_report_style(
        &mut self,
        style: ReportStyleConfig,
        clear_overrides: bool,
    ) -> AppStateSnapshot {
        self.db.set_global_report_style(style, clear_overrides);
        self.emit_state();
        self.get_state_snapshot()
    }

    pub fn save_class_report_style(
        &mut self,
        grade_code: &str,
        style: Option<ReportStyleConfig>,
    ) -> AppStateSnapshot {
        self.db.set_class_report_style(grade_code, style);
        self.emit_state();
        self.get_state_snapshot()
    }

    pub fn reset_report_style(&mut self, grade_code: Option<&str>) -> AppStateSnapshot {
        self.db.reset_report_style(grade_code);
        self.emit_state();
        self.get_state_snapshot()
    }

    pub fn save_class_subject_mode(
        &mut self,
        grade_code: &str,
        subject_name: &str,
        mode: &str,
    ) -> AppStateSnapshot {
        self.db
            .set_class_subject_mode(grade_code, subject_name, mode);
        self.emit_state();
        self.get_state_snapshot()
    }

    pub fn save_class_subject_label(
        &mut self,
        grade_code: &str,
        subject_name: &str,
        custom_label: &str,
    ) -> AppStateSnapshot {
        self.db
            .set_class_subject_label(grade_code, subject_name, custom_label);
        self.emit_state();
        self.get_state_snapshot()
    }

    pub fn reset_class_subject_modes(&mut self, grade_code: &str) -> AppStateSnapshot {
        self.db.reset_class_subject_modes(grade_code);
        self.emit_state();
        self.get_state_snapshot()
    }

    pub fn add_drive_source(
        &mut self,
        url: &str,
        label: &str,
        level_hint: SchoolLevel,
    ) -> Result<DriveSourceRecord, String> {
        let parsed = parse_google_drive_url(url)?;
        let (kind, id_part) = match parsed {
            ParsedDriveUrl::Folder(id) => ("folder", id),
            ParsedDriveUrl::Spreadsheet(id) => ("spreadsheet", id),
            ParsedDriveUrl::File(id) => ("file", id),
        };
        let clean_label = if label.trim().is_empty() {
            match kind {
                "folder" => format!("Google Drive Folder ({})", &id_part[..id_part.len().min(8)]),
                "spreadsheet" => format!("Google Sheet ({})", &id_part[..id_part.len().min(8)]),
                _ => format!("Drive Excel ({})", &id_part[..id_part.len().min(8)]),
            }
        } else {
            label.trim().to_string()
        };
        let rec = DriveSourceRecord {
            id: format!("{kind}_{id_part}"),
            url: url.trim().to_string(),
            label: clean_label,
            kind: kind.to_string(),
            level_hint,
            added_at: Utc::now().to_rfc3339(),
            last_synced_at: None,
            last_file_count: 0,
            last_status: "Attached (not synced yet)".to_string(),
        };
        self.db.upsert_drive_source(rec.clone());
        self.emit_state();
        Ok(rec)
    }

    pub fn remove_drive_source(&mut self, id: &str) -> AppStateSnapshot {
        self.db.remove_drive_source(id);
        self.emit_state();
        self.get_state_snapshot()
    }

    pub fn set_include_drive_on_sync(&mut self, enabled: bool) -> AppStateSnapshot {
        self.db.set_include_drive_on_sync(enabled);
        self.emit_state();
        self.get_state_snapshot()
    }

    /// Attaches a local Google Drive Desktop folder directly as a live watched Consolidation source
    /// (zero copying; Auto-Watch automatically detects changes synced down by Google Drive Desktop).
    pub fn attach_live_local_folder(&mut self, folder_path: &Path) -> Result<usize, String> {
        let abs = clean_canonical_path(folder_path);
        if !abs.is_dir() {
            return Err(format!("Folder does not exist: {}", abs.display()));
        }
        let mut added = 0usize;
        let direct_xlsx = list_xlsx_in_dir(&abs);
        if !direct_xlsx.is_empty() {
            let base = abs
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "Google Drive Consolidation".into());
            let lvl = detect_level_from_folder(&base).unwrap_or_else(|| {
                direct_xlsx
                    .first()
                    .and_then(|f| f.file_name())
                    .map(|s| detect_level_from_filename(&s.to_string_lossy()))
                    .unwrap_or(SchoolLevel::Other)
            });
            self.db.upsert_source_folder(&abs, &format!("{base} (Drive Live)"), lvl);
            added += 1;
        } else if let Ok(rd) = fs::read_dir(&abs) {
            for entry in rd.filter_map(Result::ok) {
                let cpath = entry.path();
                if !cpath.is_dir() {
                    continue;
                }
                let cname = entry.file_name().to_string_lossy().to_string();
                if cname.starts_with('.') {
                    continue;
                }
                let child_xlsx = list_xlsx_in_dir(&cpath);
                if !child_xlsx.is_empty() || detect_level_from_folder(&cname).is_some() {
                    let lvl = detect_level_from_folder(&cname).unwrap_or_else(|| {
                        child_xlsx
                            .first()
                            .and_then(|f| f.file_name())
                            .map(|s| detect_level_from_filename(&s.to_string_lossy()))
                            .unwrap_or(SchoolLevel::Other)
                    });
                    self.db
                        .upsert_source_folder(&cpath, &format!("{cname} (Drive Live)"), lvl);
                    added += 1;
                }
            }
        }
        if added == 0 {
            let base = abs
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "Google Drive Consolidation".into());
            let lvl = detect_level_from_folder(&base).unwrap_or(SchoolLevel::Other);
            self.db.upsert_source_folder(&abs, &format!("{base} (Drive Live)"), lvl);
            added = 1;
        }
        self.sync_all("drive-local-attach", false, Some(false));
        Ok(added)
    }

    /// Pulls latest Excel/Sheets data from attached Google Drive links into `<OutputDir>/Consolidation/`
    /// as the primary data source (incremental delta sync by default — skips unchanged Drive files!),
    /// registers touched folders, and immediately runs `sync_all`.
    pub fn sync_drive_sources(
        &mut self,
        only_source_id: Option<&str>,
        force_full: bool,
    ) -> Result<(usize, usize, Vec<String>, AppStateSnapshot), String> {
        let output_dir = self
            .get_output_dir()
            .ok_or_else(|| "Output directory not set".to_string())?;
        let st = self.db.get_drive_sources_state();
        let targets: Vec<DriveSourceRecord> = st
            .sources
            .into_iter()
            .filter(|s| only_source_id.map(|id| s.id == id).unwrap_or(true))
            .collect();

        if targets.is_empty() {
            return Err("No Google Drive links attached yet.".into());
        }
        if self.is_syncing {
            return Err("A sync operation is already in progress.".into());
        }

        self.is_syncing = true;
        self.emit_state();

        let mut drive_cache = self.db.get_drive_file_cache();
        let mut total_downloaded = 0usize;
        let mut total_changed = 0usize;
        let mut total_unchanged = 0usize;
        let mut total_skipped = 0usize;
        let mut all_warnings: Vec<String> = Vec::new();
        let mut errors: Vec<String> = Vec::new();

        let prog_cb = self.on_progress.clone();
        let drive_cb = |stage: &str, current: usize, total: usize, message: String| {
            if let Some(ref f) = prog_cb {
                f(&ExportProgressEvent {
                    stage: stage.to_string(),
                    current,
                    total,
                    message,
                });
            }
        };

        for (idx, src) in targets.iter().enumerate() {
            self.emit_progress(
                "drive-scan",
                idx + 1,
                targets.len(),
                format!("Connecting to Google Drive: {}...", src.label),
            );
            match pull_drive_source_to_consolidation(
                src,
                &output_dir,
                &mut drive_cache,
                force_full,
                Some(&drive_cb),
            ) {
                Ok(summary) => {
                    for (dir_path, bucket_lbl, lvl) in &summary.touched_buckets {
                        self.db.upsert_source_folder(dir_path, bucket_lbl, *lvl);
                    }
                    total_downloaded += summary.files_downloaded;
                    total_changed += summary.files_changed;
                    total_unchanged += summary.files_unchanged;
                    total_skipped += summary.files_skipped;
                    let total_seen = summary.files_downloaded + summary.files_skipped;
                    let status = if summary.warnings.is_empty() {
                        if summary.files_downloaded == 0 && summary.files_skipped > 0 {
                            format!("Up to date ({} skipped)", summary.files_skipped)
                        } else if summary.files_skipped > 0 {
                            format!(
                                "{} updated · {} skipped",
                                summary.files_changed, summary.files_skipped
                            )
                        } else {
                            format!(
                                "Synced {} file(s) ({} updated)",
                                summary.files_downloaded, summary.files_changed
                            )
                        }
                    } else {
                        format!(
                            "Synced {} ({} skipped, {} warning)",
                            summary.files_downloaded,
                            summary.files_skipped,
                            summary.warnings.len()
                        )
                    };
                    self.db
                        .update_drive_source_status(&src.id, total_seen, &status);
                    all_warnings.extend(summary.warnings);
                }
                Err(e) => {
                    self.db
                        .update_drive_source_status(&src.id, 0, &format!("Error: {e}"));
                    errors.push(format!("{}: {e}", src.label));
                }
            }
        }

        self.db.save_drive_file_cache(&drive_cache);

        if total_downloaded == 0 && total_skipped == 0 && !errors.is_empty() {
            let err_msg = errors.join(" | ");
            self.db
                .set_drive_sync_summary(&format!("Drive sync failed: {err_msg}"));
            self.is_syncing = false;
            self.emit_state();
            return Err(err_msg);
        }

        let summary_txt = if total_downloaded == 0 && total_skipped > 0 {
            format!("All {total_skipped} Drive file(s) already up to date (0 downloaded)")
        } else if total_skipped > 0 {
            format!(
                "Delta sync: {total_changed} updated, {total_skipped} skipped ({total_downloaded} downloaded)"
            )
        } else {
            format!(
                "Pulled {total_downloaded} Excel file(s) ({total_changed} updated, {total_unchanged} unchanged) from {} Google Drive source(s)",
                targets.len()
            )
        };
        self.db.set_drive_sync_summary(&summary_txt);

        // Release guard so sync_all runs cleanly and emits parse/data progress
        self.is_syncing = false;
        let snap = self.sync_all("drive-sync", force_full, Some(false));
        all_warnings.extend(errors);
        Ok((total_downloaded, total_skipped, all_warnings, snap))
    }

    pub fn delete_class(
        &mut self,
        grade_code: &str,
        delete_source_file: bool,
    ) -> Result<AppStateSnapshot, String> {
        let output_dir = self
            .get_output_dir()
            .ok_or_else(|| "Output directory not set".to_string())?;
        let target = self
            .db
            .list_file_records()
            .into_iter()
            .find(|r| r.grade_code == grade_code)
            .ok_or_else(|| format!("Class '{grade_code}' not found"))?;

        remove_class_output_files(
            &output_dir,
            &target.class_summary.level_slug,
            &target.class_summary.grade_slug,
        );
        self.db.delete_file_record(&target.file_path);
        self.db.remove_drive_cache_by_local_path(&target.file_path);
        self.db.remove_grade_promotion(grade_code);
        self.db.reset_class_subject_modes(grade_code);
        self.workbook_cache.remove(&target.file_path);

        if delete_source_file {
            let src = PathBuf::from(&target.file_path);
            let managed_root = output_dir.join("Consolidation");
            if is_inside_dir(&src, &managed_root) && src.exists() {
                let _ = fs::remove_file(&src);
            }
        }

        let snap = self.get_state_snapshot();
        self.emit_state();
        Ok(snap)
    }

    pub fn reset_data(&mut self, mode: &str) -> AppStateSnapshot {
        let full = mode == "full";
        if let Some(output_dir) = self.get_output_dir() {
            clear_workspace_output(&output_dir, full);
            let _ = fs::create_dir_all(output_dir.join("Consolidation"));
        }
        self.db.clear_all_records(full);
        self.workbook_cache.clear();
        let snap = self.get_state_snapshot();
        self.emit_state();
        snap
    }

    pub fn export_class_zip(
        &self,
        level_slug: &str,
        grade_slug: &str,
    ) -> Result<PathBuf, String> {
        let output_dir = self
            .get_output_dir()
            .ok_or_else(|| "Output directory not set".to_string())?;
        create_class_zip_archive(&output_dir, level_slug, grade_slug)
    }

    // --- Archive & Backup ---

    pub fn save_archive(
        &mut self,
        academic_year: &str,
        term: &str,
        include_reports_copy: bool,
    ) -> Result<(ArchiveEntryDTO, AppStateSnapshot), String> {
        let output_dir = self
            .get_output_dir()
            .ok_or_else(|| "Output directory not set".to_string())?;
        let mut records = self.db.list_file_records();
        records.sort_by(|a, b| natural_grade_sort(&a.class_summary, &b.class_summary));
        if records.is_empty() {
            return Err("No synced classes to archive yet. Please sync first.".into());
        }

        let inferred_days = self.compute_inferred_school_days();
        let meta = self.db.get_report_meta();
        let mut wbs: Vec<(ClassWorkbookData, ResolvedReportOptions)> =
            Vec::with_capacity(records.len());

        for (idx, rec) in records.iter().enumerate() {
            self.emit_progress(
                "archive",
                idx + 1,
                records.len(),
                format!("Archiving {} ({}/{})...", rec.grade_display, idx + 1, records.len()),
            );
            if let Some(wb) = self.ensure_workbook_loaded(&rec.file_path, rec.level) {
                let opts = self.db.resolve_report_options(&wb.grade_code, inferred_days);
                wbs.push((wb, opts));
            }
        }

        let entry = save_term_archive(
            &output_dir,
            academic_year,
            term,
            &meta.report_period,
            &meta.issue_date,
            inferred_days,
            &wbs,
            include_reports_copy,
        )?;
        self.db.add_academic_year(&entry.academic_year);
        let snap = self.get_state_snapshot();
        self.emit_state();
        Ok((entry, snap))
    }

    pub fn add_academic_year(&mut self, year: &str) -> AppStateSnapshot {
        let norm = normalize_year_label(year);
        self.db.add_academic_year(&norm);
        let snap = self.get_state_snapshot();
        self.emit_state();
        snap
    }

    pub fn remove_academic_year(&mut self, year: &str) -> AppStateSnapshot {
        let norm = normalize_year_label(year);
        self.db.remove_academic_year(&norm);
        let snap = self.get_state_snapshot();
        self.emit_state();
        snap
    }

    pub fn inspect_archive(&self, db_path: &str) -> Result<ArchiveInspectDTO, String> {
        inspect_archive_db(Path::new(db_path))
    }

    pub fn restore_archive(
        &mut self,
        archive_folder: &str,
    ) -> Result<(usize, AppStateSnapshot), String> {
        let output_dir = self
            .get_output_dir()
            .ok_or_else(|| "Output directory not set".to_string())?;
        let restored = restore_consolidation_from_archive(&output_dir, Path::new(archive_folder))?;

        // Re-register Consolidation/ subfolders & rebuild workspace from restored archive
        let cons_dir = output_dir.join("Consolidation");
        let mut subdirs: Vec<String> = Vec::new();
        if let Ok(rd) = fs::read_dir(&cons_dir) {
            for e in rd.filter_map(Result::ok) {
                let p = e.path();
                if p.is_dir() && !list_xlsx_in_dir(&p).is_empty() {
                    subdirs.push(p.to_string_lossy().to_string());
                }
            }
        }
        self.db.clear_all_records(true);
        self.workbook_cache.clear();
        if !subdirs.is_empty() {
            let _ = self.add_input_paths(&subdirs);
            self.sync_all("archive-restore", true, Some(false));
        }

        let snap = self.get_state_snapshot();
        self.emit_state();
        Ok((restored, snap))
    }

    pub fn delete_archive(&mut self, folder_path: &str) -> Result<AppStateSnapshot, String> {
        let output_dir = self
            .get_output_dir()
            .ok_or_else(|| "Output directory not set".to_string())?;
        delete_archive_dir(&output_dir, Path::new(folder_path))?;
        let snap = self.get_state_snapshot();
        self.emit_state();
        Ok(snap)
    }

    fn detect_academic_year(&self) -> String {
        if let Some(wb) = self.workbook_cache.values().next() {
            if !wb.academic_year.trim().is_empty() {
                return normalize_year_label(&wb.academic_year);
            }
        }
        "2026 - 2027".to_string()
    }

    pub fn get_state_snapshot(&self) -> AppStateSnapshot {
        self.build_state_snapshot(true)
    }

    fn build_state_snapshot(&self, include_assets: bool) -> AppStateSnapshot {
        let source_folders = self.db.list_source_folders();
        let records = self.db.list_file_records();
        let sync_runs = self.db.list_sync_runs(20);
        let report_meta = self.db.get_report_meta();
        let report_style = self.db.get_report_style_store();
        let drive_sources = self.db.get_drive_sources_state();
        let inferred_school_days = self.compute_inferred_school_days();
        let detected_academic_year = self.detect_academic_year();
        let archives = match self.get_output_dir() {
            Some(ref out) => list_archives(out),
            None => Vec::new(),
        };

        // Merge registered years + detected Excel year + archived years (newest first)
        let mut year_set: std::collections::BTreeSet<String> =
            self.db.list_academic_years().into_iter().collect();
        year_set.insert(detected_academic_year.clone());
        for a in &archives {
            year_set.insert(a.academic_year.clone());
        }
        let academic_years: Vec<String> = year_set.into_iter().rev().collect();

        let mut open_excel_files: Vec<String> = Vec::new();
        for f in &source_folders {
            open_excel_files.extend(list_open_excel_locks(Path::new(&f.folder_path)));
        }
        open_excel_files.sort();
        open_excel_files.dedup();

        // Refresh live `pdf_exists` & `bundle_pdf_exists` from actual disk state
        let mut classes: Vec<ClassSummaryDTO> = records
            .iter()
            .map(|r| {
                let mut cs = r.class_summary.clone();
                cs.bundle_pdf_exists = Path::new(&cs.bundle_pdf_path).is_file();
                for s in &mut cs.students {
                    s.pdf_exists = Path::new(&s.pdf_path).is_file();
                }
                cs
            })
            .collect();
        classes.sort_by(natural_grade_sort);

        let all_issues: Vec<AuditIssue> = records.iter().flat_map(|r| r.issues.clone()).collect();
        let total_classes = classes.len();
        let total_students: usize = classes.iter().map(|c| c.students.len()).sum();
        let errors = all_issues
            .iter()
            .filter(|i| i.severity == Severity::Error)
            .count();
        let warnings = all_issues
            .iter()
            .filter(|i| i.severity == Severity::Warning)
            .count();
        let empty_marks = all_issues.iter().filter(|i| i.code == "EMPTY_MARK").count();
        let empty_comments = all_issues
            .iter()
            .filter(|i| i.code == "EMPTY_COMMENT")
            .count();
        let empty_attendance = all_issues
            .iter()
            .filter(|i| i.code == "EMPTY_ATTENDANCE")
            .count();

        let needs_template_refresh = self.get_output_dir().is_some()
            && !source_folders.is_empty()
            && self.db.get_setting("a5_template_version").as_deref()
                != Some(A5_TEMPLATE_VERSION);

        AppStateSnapshot {
            output_dir: self
                .get_output_dir()
                .map(|p| p.to_string_lossy().to_string()),
            auto_watch: self.get_auto_watch(),
            auto_pdf_on_sync: self.get_auto_pdf_on_sync(),
            is_syncing: self.is_syncing,
            needs_template_refresh,
            last_updated_grades: self.last_updated_grades.clone(),
            open_excel_files,
            inferred_school_days,
            detected_academic_year,
            academic_years,
            report_meta,
            report_style,
            drive_sources,
            source_folders,
            classes,
            sync_runs,
            archives,
            audit_totals: AuditTotals {
                total_classes,
                total_students,
                errors,
                warnings,
                empty_marks,
                empty_comments,
                empty_attendance,
            },
            issues: all_issues,
            assets: if include_assets {
                AppAssetsDTO {
                    logo_dark_data_uri: logo_cambridge_dark_data_uri().to_string(),
                    logo_seal_data_uri: logo_seal_data_uri().to_string(),
                    logo_it_staff_data_uri: logo_it_staff_data_uri().to_string(),
                    corsiva_font_face_css: corsiva_font_face_css().to_string(),
                }
            } else {
                AppAssetsDTO {
                    logo_dark_data_uri: String::new(),
                    logo_seal_data_uri: String::new(),
                    logo_it_staff_data_uri: String::new(),
                    corsiva_font_face_css: String::new(),
                }
            },
        }
    }
}

/// Manages a background `notify` watcher on `<OutputDir>/Consolidation/` with 650ms debounce.
pub struct WatcherController {
    watcher: Option<RecommendedWatcher>,
    stop_flag: Arc<AtomicBool>,
}

impl WatcherController {
    pub fn new() -> Self {
        Self {
            watcher: None,
            stop_flag: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        self.watcher = None;
    }

    pub fn restart(&mut self, manager: Arc<Mutex<SyncManager>>) {
        self.stop();

        let (enabled, watch_dirs) = {
            let mgr = manager.lock().unwrap();
            let en = mgr.get_auto_watch();
            let mut dirs: Vec<PathBuf> = Vec::new();
            if let Some(out) = mgr.get_output_dir() {
                let cons = out.join("Consolidation");
                if cons.exists() {
                    dirs.push(cons);
                }
            }
            for sf in mgr.get_state_snapshot().source_folders {
                let p = PathBuf::from(&sf.folder_path);
                if p.exists() && !dirs.iter().any(|d| is_inside_dir(&p, d)) {
                    dirs.push(p);
                }
            }
            (en, dirs)
        };

        if !enabled || watch_dirs.is_empty() {
            return;
        }

        let stop_flag = Arc::new(AtomicBool::new(false));
        self.stop_flag = stop_flag.clone();
        let last_event: Arc<Mutex<Option<Instant>>> = Arc::new(Mutex::new(None));
        let last_ev_cb = last_event.clone();

        let watcher_res = notify::recommended_watcher(move |res: Result<Event, notify::Error>| {
            if let Ok(ev) = res {
                let relevant = ev.paths.iter().any(|p| {
                    p.file_name()
                        .map(|n| n.to_string_lossy().to_lowercase().ends_with(".xlsx"))
                        .unwrap_or(false)
                });
                if relevant {
                    if let Ok(mut guard) = last_ev_cb.lock() {
                        *guard = Some(Instant::now());
                    }
                }
            }
        });

        let Ok(mut w) = watcher_res else {
            return;
        };

        for d in watch_dirs {
            let _ = w.watch(&d, RecursiveMode::Recursive);
        }
        self.watcher = Some(w);

        std::thread::spawn(move || {
            while !stop_flag.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(250));
                let should_fire = {
                    let mut guard = last_event.lock().unwrap();
                    if let Some(t) = *guard {
                        if t.elapsed() >= Duration::from_millis(650) {
                            *guard = None;
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    }
                };
                if should_fire {
                    if let Ok(mut mgr) = manager.lock() {
                        mgr.sync_all("watch", false, None);
                    }
                }
            }
        });
    }
}
