//! SyncManager (A5 3-Paper Only): orchestrates Managed Consolidation Workspace
//! (<OutputDir>/Consolidation/), incremental SHA-256 sync, A5 HTML rendering,
//! parallel native Typst A5 PDF export, `notify` Auto-Watch, and native ZIP export.

use crate::core::database::SpinsDatabase;
use crate::core::excel_parser::parse_workbook;
use crate::formatters::{
    default_promotion_text, detect_level_from_filename, detect_level_from_folder,
    infer_total_school_days, safe_filename,
};
use crate::models::{
    AppAssetsDTO, AppStateSnapshot, ArchiveEntryDTO, ArchiveInspectDTO, AuditIssue, AuditTotals,
    ClassSummaryDTO, ClassWorkbookData, ExportProgressEvent, ResolvedReportOptions, SchoolLevel,
    Severity, StoredFileRecord, StudentRecord, StudentSummaryDTO, SyncRunRecord,
};
use crate::renderers::assets::logo_cambridge_dark_data_uri;
use crate::renderers::html_a5::write_class_a5_reports_to_output;
use crate::renderers::pdf_typst::{
    export_multi_class_a5_pdf_to_file, export_students_a5_pdf_to_file,
};
use crate::services::archive_service::{
    delete_archive as delete_archive_dir, inspect_archive_db, list_archives, normalize_year_label,
    restore_consolidation_from_archive, save_term_archive,
};
use crate::services::workspace_files::{
    canonical_bucket_name, clear_workspace_output, copy_folder_xlsx, is_inside_dir,
    list_open_excel_locks, list_xlsx_in_dir, natural_grade_sort, remove_class_output_files,
    sha256_file,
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

pub const A5_TEMPLATE_VERSION: &str = "a5_v4_padding_period_gap";

pub type StateCallback = Arc<dyn Fn(&AppStateSnapshot) + Send + Sync>;
pub type ProgressCallback = Arc<dyn Fn(&ExportProgressEvent) + Send + Sync>;

struct PdfExportJob {
    students: Vec<StudentRecord>,
    opts: ResolvedReportOptions,
    pdf_path: PathBuf,
    label: String,
}

pub struct SyncManager {
    db: SpinsDatabase,
    workbook_cache: HashMap<String, ClassWorkbookData>,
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
            let snap = self.get_state_snapshot();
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
        let raw_abs = fs::canonicalize(dir_path).unwrap_or_else(|_| dir_path.to_path_buf());
        let abs_str = raw_abs.to_string_lossy();
        let abs = PathBuf::from(abs_str.strip_prefix(r"\\?\").unwrap_or(&abs_str));
        fs::create_dir_all(abs.join("Consolidation"))
            .map_err(|e| format!("Failed creating Consolidation dir: {e}"))?;

        if let Some(prev) = prev_out {
            let prev_abs = fs::canonicalize(&prev).unwrap_or(prev);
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
            let abs = fs::canonicalize(&p).unwrap_or(p);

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
                    let dest_canon =
                        fs::canonicalize(&dest_file).unwrap_or_else(|_| dest_file.clone());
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
        inferred_days: Option<i64>,
    ) -> Result<ClassSummaryDTO, String> {
        let opts = self.db.resolve_report_options(&wb.grade_code, inferred_days);
        let written_a5 = write_class_a5_reports_to_output(wb, output_dir, &opts)?;

        let level_slug = written_a5.level_slug;
        let grade_slug = written_a5.grade_slug;

        let pdf_a5_dir = output_dir.join("PDF_A5").join(&level_slug).join(&grade_slug);
        let bundle_pdf_path = output_dir
            .join("PDF_A5")
            .join(&level_slug)
            .join(format!("{grade_slug}_ALL_A5.pdf"));

        let mut students_dto: Vec<StudentSummaryDTO> = Vec::with_capacity(wb.students.len());
        for (i, s) in wb.students.iter().enumerate() {
            let html_path = written_a5
                .student_html_paths
                .get(i)
                .map(|(_, _, p)| p.clone())
                .unwrap_or_default();
            let base = format!("{:02}_{}", s.no, safe_filename(&s.name));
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
            folder_path: written_a5.folder_path.to_string_lossy().to_string(),
            bundle_html_path: written_a5.bundle_html_path.to_string_lossy().to_string(),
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
        let should_pdf = export_pdf_override.unwrap_or_else(|| self.get_auto_pdf_on_sync());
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

        let mut files_checked = 0usize;
        let mut files_updated = 0usize;
        let mut parsed_now: Vec<(i64, PathBuf, f64, i64, String, ClassWorkbookData)> = Vec::new();
        let mut touched_folders: HashSet<i64> = HashSet::new();

        // Phase 1: check hashes & parse changed workbooks
        for (idx, (folder_id, level_hint, fp)) in all_targets.iter().enumerate() {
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
                let html_ok = Path::new(&prev.class_summary.bundle_html_path).exists();
                if !needs_parse && !html_ok {
                    needs_parse = true;
                }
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

            if !needs_parse {
                continue;
            }

            let fname = fp
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            self.emit_progress(
                "sync",
                idx + 1,
                all_targets.len(),
                format!("Parsing {fname}..."),
            );

            let sha = hash_opt.unwrap_or_else(|| sha256_file(fp).unwrap_or_default());
            match parse_workbook(fp, Some(*level_hint)) {
                Ok(wb) => {
                    self.workbook_cache.insert(fp_str.clone(), wb.clone());
                    parsed_now.push((*folder_id, fp.clone(), mtime_ms, size_bytes, sha, wb));
                    files_updated += 1;
                }
                Err(e) => {
                    eprintln!("Parse error on {}: {}", fp.display(), e);
                }
            }
        }

        // Remove records for deleted files
        self.db.delete_file_records_not_in(&valid_paths);
        self.workbook_cache.retain(|k, _| valid_paths.contains(k));

        // Infer total school days across all parsed + cached records
        let inferred_days = self.compute_inferred_school_days();

        // Phase 2: write A5 HTML reports & upsert DB records & schedule PDF reconciliation
        let mut pdf_jobs: Vec<PdfExportJob> = Vec::new();
        for (folder_id, fp, mtime_ms, size_bytes, sha, wb) in parsed_now {
            let fp_str = fp.to_string_lossy().to_string();
            let opts = self.db.resolve_report_options(&wb.grade_code, inferred_days);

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

                let bundle_p = PathBuf::from(&summary.bundle_pdf_path);
                if should_pdf || bundle_p.exists() {
                    pdf_jobs.push(PdfExportJob {
                        students: wb.students.clone(),
                        opts: opts.clone(),
                        pdf_path: bundle_p,
                        label: format!("{} (A5)", wb.grade_display),
                    });
                }
                for (i, s_dto) in summary.students.iter().enumerate() {
                    if let Some(stu) = wb.students.get(i) {
                        let stu_p = PathBuf::from(&s_dto.pdf_path);
                        if stu_p.exists() {
                            pdf_jobs.push(PdfExportJob {
                                students: vec![stu.clone()],
                                opts: opts.clone(),
                                pdf_path: stu_p,
                                label: format!("{} (A5)", stu.name),
                            });
                        }
                    }
                }
            }
        }

        for fid in touched_folders {
            self.db.touch_source_folder_synced(fid);
        }

        // Phase 3: parallel native Typst PDF execution
        if !pdf_jobs.is_empty() {
            let _ = self.run_pdf_jobs(&pdf_jobs, "pdf");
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
            summary: summary_text,
        });

        self.db
            .set_setting("a5_template_version", A5_TEMPLATE_VERSION);
        self.is_syncing = false;
        let snap = self.get_state_snapshot();
        self.emit_state();
        snap
    }

    fn run_pdf_jobs(&self, jobs: &[PdfExportJob], stage: &str) -> Result<usize, String> {
        let total = jobs.len();
        let done = AtomicUsize::new(0);
        let cb = self.on_progress.clone();
        let stage_s = stage.to_string();

        let results: Vec<Result<(), String>> = jobs
            .par_iter()
            .map(|job| {
                let res =
                    export_students_a5_pdf_to_file(&job.students, &job.opts, &job.pdf_path)
                        .map(|_| ());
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
            .collect();

        let mut ok_count = 0usize;
        let mut first_err: Option<String> = None;
        for r in results {
            match r {
                Ok(()) => ok_count += 1,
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
        Ok(ok_count)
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
        report_period: &str,
        issue_date: &str,
        total_school_days: &str,
    ) -> AppStateSnapshot {
        self.db
            .set_report_meta(report_period, issue_date, total_school_days);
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
        self.db.remove_grade_promotion(grade_code);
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

    /// Generate fresh A5 3-Paper PDF for either a single student (`student_no = Some(n)`)
    /// or the entire class bundle (`student_no = None`). Path-independent & reliable!
    pub fn export_target_a5_pdf(
        &mut self,
        grade_code: &str,
        student_no: Option<usize>,
    ) -> Result<(PathBuf, AppStateSnapshot), String> {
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
        let opts = self.db.resolve_report_options(&wb.grade_code, inferred_days);

        let pdf_path = if let Some(no) = student_no {
            let stu_idx = wb
                .students
                .iter()
                .position(|s| s.no == no)
                .ok_or_else(|| format!("Student #{no} not found in {grade_code}"))?;
            let stu = &wb.students[stu_idx];
            let s_dto = rec
                .class_summary
                .students
                .get(stu_idx)
                .ok_or_else(|| format!("Student summary #{no} missing"))?;
            let out_pdf = PathBuf::from(&s_dto.pdf_path);
            export_students_a5_pdf_to_file(&[stu.clone()], &opts, &out_pdf)?;
            out_pdf
        } else {
            let out_pdf = PathBuf::from(&rec.class_summary.bundle_pdf_path);
            export_students_a5_pdf_to_file(&wb.students, &opts, &out_pdf)?;
            out_pdf
        };

        let snap = self.get_state_snapshot();
        self.emit_state();
        Ok((pdf_path, snap))
    }

    pub fn export_class_pdf(
        &mut self,
        grade_code: &str,
        mode: &str,
    ) -> Result<(usize, PathBuf, AppStateSnapshot), String> {
        let rec = self
            .db
            .list_file_records()
            .into_iter()
            .find(|r| r.grade_code == grade_code)
            .ok_or_else(|| format!("Class '{grade_code}' not found"))?;
        let wb = self
            .ensure_workbook_loaded(&rec.file_path, rec.level)
            .ok_or_else(|| format!("Source workbook missing for '{grade_code}'"))?;
        let inferred_days = self.compute_inferred_school_days();
        let opts = self.db.resolve_report_options(&wb.grade_code, inferred_days);

        let bundle_pdf = PathBuf::from(&rec.class_summary.bundle_pdf_path);
        let mut jobs = vec![PdfExportJob {
            students: wb.students.clone(),
            opts: opts.clone(),
            pdf_path: bundle_pdf.clone(),
            label: format!("{} (Class Bundle)", wb.grade_display),
        }];

        if mode == "both" {
            for (i, s_dto) in rec.class_summary.students.iter().enumerate() {
                if let Some(stu) = wb.students.get(i) {
                    jobs.push(PdfExportJob {
                        students: vec![stu.clone()],
                        opts: opts.clone(),
                        pdf_path: PathBuf::from(&s_dto.pdf_path),
                        label: stu.name.clone(),
                    });
                }
            }
        }

        let count = self.run_pdf_jobs(&jobs, "pdf")?;
        let snap = self.get_state_snapshot();
        self.emit_state();
        Ok((count, bundle_pdf, snap))
    }

    pub fn export_all_class_pdfs(&mut self) -> Result<(usize, AppStateSnapshot), String> {
        let records = self.db.list_file_records();
        let inferred_days = self.compute_inferred_school_days();
        let mut jobs: Vec<PdfExportJob> = Vec::new();

        for rec in records {
            if let Some(wb) = self.ensure_workbook_loaded(&rec.file_path, rec.level) {
                let opts = self.db.resolve_report_options(&wb.grade_code, inferred_days);
                jobs.push(PdfExportJob {
                    students: wb.students,
                    opts,
                    pdf_path: PathBuf::from(&rec.class_summary.bundle_pdf_path),
                    label: wb.grade_display,
                });
            }
        }

        let count = self.run_pdf_jobs(&jobs, "pdf")?;
        let snap = self.get_state_snapshot();
        self.emit_state();
        Ok((count, snap))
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

    /// Generates ONE ordered A5 3-Paper PDF containing ALL classes (or a specific school level)
    /// in strict order: Primary (1P..6S) -> Lower (7P..9S) -> Higher (10P..12), students #01..#N.
    pub fn export_all_classes_ordered_pdf(
        &mut self,
        level_filter: Option<SchoolLevel>,
    ) -> Result<(PathBuf, usize, usize, AppStateSnapshot), String> {
        let output_dir = self
            .get_output_dir()
            .ok_or_else(|| "Output directory not set".to_string())?;

        let mut records = self.db.list_file_records();
        records.sort_by(|a, b| natural_grade_sort(&a.class_summary, &b.class_summary));

        let filtered: Vec<StoredFileRecord> = records
            .into_iter()
            .filter(|r| level_filter.map(|lvl| r.level == lvl).unwrap_or(true))
            .collect();

        if filtered.is_empty() {
            return Err("No synced classes found for Print All.".to_string());
        }

        let inferred_days = self.compute_inferred_school_days();
        let mut groups: Vec<(Vec<StudentRecord>, ResolvedReportOptions)> =
            Vec::with_capacity(filtered.len());

        for (idx, rec) in filtered.iter().enumerate() {
            self.emit_progress(
                "print-all",
                idx + 1,
                filtered.len(),
                format!("Loading {} ({}/{})...", rec.grade_display, idx + 1, filtered.len()),
            );
            if let Some(wb) = self.ensure_workbook_loaded(&rec.file_path, rec.level) {
                let opts = self.db.resolve_report_options(&wb.grade_code, inferred_days);
                groups.push((wb.students, opts));
            }
        }

        let class_count = groups.len();
        let scope_slug = match level_filter {
            Some(lvl) => safe_filename(lvl.as_str()),
            None => "ALL_CLASSES".to_string(),
        };
        let out_pdf = output_dir
            .join("PDF_A5")
            .join(format!("_PRINT_ALL_{scope_slug}_A5.pdf"));

        self.emit_progress(
            "print-all",
            class_count,
            class_count,
            format!("Compiling ordered A5 PDF for {class_count} class(es)..."),
        );
        let page_count = export_multi_class_a5_pdf_to_file(&groups, &out_pdf)?;
        let snap = self.get_state_snapshot();
        self.emit_state();
        Ok((out_pdf, class_count, page_count, snap))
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
        let source_folders = self.db.list_source_folders();
        let records = self.db.list_file_records();
        let sync_runs = self.db.list_sync_runs(20);
        let report_meta = self.db.get_report_meta();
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
            open_excel_files,
            inferred_school_days,
            detected_academic_year,
            academic_years,
            report_meta,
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
            assets: AppAssetsDTO {
                logo_dark_data_uri: logo_cambridge_dark_data_uri().to_string(),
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
