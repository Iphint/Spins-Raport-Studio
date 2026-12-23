//! Native SQLite persistence layer powered by rusqlite (bundled SQLite).

use crate::formatters::default_promotion_text;
use crate::models::{
    AuditIssue, ClassSummaryDTO, DriveCachedFile, DriveSourceRecord, DriveSourcesStateDTO,
    GradePromotionConfig, ReportMetaConfig, ReportStyleConfig, ReportStyleStore,
    ResolvedReportOptions, SchoolLevel, SourceFolderRecord, StoredFileRecord, SyncRunRecord,
};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

pub struct SpinsDatabase {
    conn: Connection,
}

impl SpinsDatabase {
    pub fn open(db_path: &Path) -> Result<Self, String> {
        if let Some(parent) = db_path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Failed creating db dir: {e}"))?;
        }
        let conn = Connection::open(db_path).map_err(|e| format!("Failed opening SQLite: {e}"))?;
        let db = Self { conn };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&self) -> Result<(), String> {
        self.conn
            .execute_batch(
                "
                PRAGMA journal_mode = WAL;
                CREATE TABLE IF NOT EXISTS app_settings (
                  key TEXT PRIMARY KEY,
                  value TEXT NOT NULL
                );
                CREATE TABLE IF NOT EXISTS source_folders (
                  id INTEGER PRIMARY KEY AUTOINCREMENT,
                  folder_path TEXT NOT NULL UNIQUE,
                  label TEXT NOT NULL,
                  level_hint TEXT NOT NULL,
                  added_at TEXT NOT NULL,
                  last_synced_at TEXT
                );
                CREATE TABLE IF NOT EXISTS file_records (
                  file_path TEXT PRIMARY KEY,
                  folder_id INTEGER NOT NULL,
                  file_name TEXT NOT NULL,
                  level TEXT NOT NULL,
                  grade_code TEXT NOT NULL,
                  grade_display TEXT NOT NULL,
                  mtime_ms REAL NOT NULL,
                  size_bytes INTEGER NOT NULL,
                  sha256 TEXT NOT NULL,
                  student_count INTEGER NOT NULL,
                  error_count INTEGER NOT NULL,
                  warning_count INTEGER NOT NULL,
                  class_json TEXT NOT NULL,
                  issues_json TEXT NOT NULL,
                  last_parsed_at TEXT NOT NULL
                );
                CREATE TABLE IF NOT EXISTS sync_runs (
                  id INTEGER PRIMARY KEY AUTOINCREMENT,
                  trigger TEXT NOT NULL,
                  started_at TEXT NOT NULL,
                  finished_at TEXT NOT NULL,
                  files_checked INTEGER NOT NULL,
                  files_updated INTEGER NOT NULL,
                  total_classes INTEGER NOT NULL,
                  total_students INTEGER NOT NULL,
                  errors_count INTEGER NOT NULL,
                  warnings_count INTEGER NOT NULL,
                  status TEXT NOT NULL,
                  summary TEXT NOT NULL
                );
                ",
            )
            .map_err(|e| format!("SQLite migrate failed: {e}"))?;

        // One-time cleanup when migrating from dual A4+A5 cache to A5-only schema
        if self.get_setting("schema_version").as_deref() != Some("a5_only_v2") {
            let _ = self.conn.execute("DELETE FROM file_records", []);
            self.set_setting("schema_version", "a5_only_v2");
        }
        Ok(())
    }

    // --- Settings ---
    pub fn get_setting(&self, key: &str) -> Option<String> {
        self.conn
            .query_row(
                "SELECT value FROM app_settings WHERE key = ?1",
                params![key],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .ok()
            .flatten()
    }

    pub fn set_setting(&self, key: &str, value: &str) {
        let _ = self.conn.execute(
            "INSERT OR REPLACE INTO app_settings (key, value) VALUES (?1, ?2)",
            params![key, value],
        );
    }

    // --- Academic Years Registry ---
    pub fn list_academic_years(&self) -> Vec<String> {
        self.get_setting("academic_years")
            .and_then(|raw| serde_json::from_str::<Vec<String>>(&raw).ok())
            .unwrap_or_default()
    }

    pub fn add_academic_year(&self, year: &str) -> Vec<String> {
        let cleaned = year.trim().to_string();
        let mut list = self.list_academic_years();
        if !cleaned.is_empty() && !list.iter().any(|y| y == &cleaned) {
            list.push(cleaned);
            list.sort_by(|a, b| b.cmp(a));
            if let Ok(json) = serde_json::to_string(&list) {
                self.set_setting("academic_years", &json);
            }
        }
        list
    }

    pub fn remove_academic_year(&self, year: &str) -> Vec<String> {
        let cleaned = year.trim();
        let mut list = self.list_academic_years();
        list.retain(|y| y != cleaned);
        if let Ok(json) = serde_json::to_string(&list) {
            self.set_setting("academic_years", &json);
        }
        list
    }

    // --- Report Metadata ---
    pub fn get_report_meta(&self) -> ReportMetaConfig {
        let report_title = self
            .get_setting("report_title")
            .unwrap_or_default()
            .trim()
            .to_string();
        let spins_subtitle = self
            .get_setting("spins_subtitle")
            .unwrap_or_default()
            .trim()
            .to_string();
        let report_period = self.get_setting("report_period").unwrap_or_default().trim().to_string();
        let issue_date = self.get_setting("issue_date").unwrap_or_default().trim().to_string();
        let total_school_days = self
            .get_setting("total_school_days")
            .unwrap_or_default()
            .trim()
            .to_string();
        let grade_promotions = self
            .get_setting("grade_promotions")
            .and_then(|raw| serde_json::from_str::<BTreeMap<String, GradePromotionConfig>>(&raw).ok())
            .unwrap_or_default();
        let class_subject_modes = self
            .get_setting("class_subject_modes")
            .and_then(|raw| {
                serde_json::from_str::<BTreeMap<String, BTreeMap<String, String>>>(&raw).ok()
            })
            .unwrap_or_default();
        let class_subject_labels = self
            .get_setting("class_subject_labels")
            .and_then(|raw| {
                serde_json::from_str::<BTreeMap<String, BTreeMap<String, String>>>(&raw).ok()
            })
            .unwrap_or_default();

        ReportMetaConfig {
            report_title,
            spins_subtitle,
            report_period,
            issue_date,
            total_school_days,
            grade_promotions,
            class_subject_modes,
            class_subject_labels,
        }
    }

    pub fn set_report_meta(
        &self,
        report_title: Option<&str>,
        spins_subtitle: Option<&str>,
        report_period: &str,
        issue_date: &str,
        total_school_days: &str,
    ) {
        let cleaned_days: String = total_school_days.chars().filter(|c| c.is_ascii_digit()).collect();
        if let Some(t) = report_title {
            self.set_setting("report_title", t.trim());
        }
        if let Some(sub) = spins_subtitle {
            self.set_setting("spins_subtitle", sub.trim());
        }
        self.set_setting("report_period", report_period.trim());
        self.set_setting("issue_date", issue_date.trim());
        self.set_setting("total_school_days", cleaned_days.trim());
    }

    pub fn set_grade_promotion(&self, grade_code: &str, enabled: bool, text: Option<&str>) {
        let mut meta = self.get_report_meta();
        let gc = grade_code.trim().to_string();
        let existing_text = meta
            .grade_promotions
            .get(&gc)
            .map(|p| p.text.trim().to_string())
            .unwrap_or_default();
        let candidate = match text {
            Some(t) => t.trim().to_string(),
            None => existing_text,
        };
        let final_text = if candidate.is_empty() {
            default_promotion_text(&gc)
        } else {
            candidate
        };
        meta.grade_promotions.insert(
            gc,
            GradePromotionConfig {
                enabled,
                text: final_text,
            },
        );
        if let Ok(json) = serde_json::to_string(&meta.grade_promotions) {
            self.set_setting("grade_promotions", &json);
        }
    }

    pub fn set_all_promotions(&self, grade_codes: &[String], enabled: bool) {
        let mut meta = self.get_report_meta();
        for raw_gc in grade_codes {
            let gc = raw_gc.trim().to_string();
            if gc.is_empty() {
                continue;
            }
            let existing = meta
                .grade_promotions
                .get(&gc)
                .map(|p| p.text.trim().to_string())
                .unwrap_or_default();
            let txt = if existing.is_empty() {
                default_promotion_text(&gc)
            } else {
                existing
            };
            meta.grade_promotions
                .insert(gc, GradePromotionConfig { enabled, text: txt });
        }
        if let Ok(json) = serde_json::to_string(&meta.grade_promotions) {
            self.set_setting("grade_promotions", &json);
        }
    }

    pub fn remove_grade_promotion(&self, grade_code: &str) {
        let mut meta = self.get_report_meta();
        if meta.grade_promotions.remove(grade_code).is_some() {
            if let Ok(json) = serde_json::to_string(&meta.grade_promotions) {
                self.set_setting("grade_promotions", &json);
            }
        }
    }

    pub fn reset_report_meta(&self) {
        self.set_setting("report_title", "");
        self.set_setting("spins_subtitle", "");
        self.set_setting("report_period", "");
        self.set_setting("issue_date", "");
        self.set_setting("total_school_days", "");
        self.set_setting("grade_promotions", "{}");
        self.set_setting("class_subject_modes", "{}");
        self.set_setting("class_subject_labels", "{}");
        self.set_setting("report_style_store", "");
    }

    // --- Per-Class Core vs Non-Core Subject Modes & Custom Subject Labels ---
    pub fn set_class_subject_mode(&self, grade_code: &str, subject_name: &str, mode: &str) {
        let gc = grade_code.trim().to_string();
        let subj_key = subject_name.trim().to_lowercase();
        if gc.is_empty() || subj_key.is_empty() {
            return;
        }
        let normalized_mode = match mode.trim().to_lowercase().as_str() {
            "non_core" | "non-core" | "grade" | "letter" => "non_core".to_string(),
            _ => "core".to_string(),
        };
        let mut meta = self.get_report_meta();
        meta.class_subject_modes
            .entry(gc)
            .or_default()
            .insert(subj_key, normalized_mode);
        if let Ok(json) = serde_json::to_string(&meta.class_subject_modes) {
            self.set_setting("class_subject_modes", &json);
        }
    }

    pub fn set_class_subject_label(&self, grade_code: &str, subject_name: &str, custom_label: &str) {
        let gc = grade_code.trim().to_string();
        let subj_key = subject_name.trim().to_lowercase();
        if gc.is_empty() || subj_key.is_empty() {
            return;
        }
        let clean_lbl = custom_label.trim().to_string();
        let mut meta = self.get_report_meta();
        if clean_lbl.is_empty() {
            if let Some(map) = meta.class_subject_labels.get_mut(&gc) {
                map.remove(&subj_key);
                if map.is_empty() {
                    meta.class_subject_labels.remove(&gc);
                }
            }
        } else {
            meta.class_subject_labels
                .entry(gc)
                .or_default()
                .insert(subj_key, clean_lbl);
        }
        if let Ok(json) = serde_json::to_string(&meta.class_subject_labels) {
            self.set_setting("class_subject_labels", &json);
        }
    }

    pub fn reset_class_subject_modes(&self, grade_code: &str) {
        let mut meta = self.get_report_meta();
        let gc = grade_code.trim();
        let mut changed = false;
        if meta.class_subject_modes.remove(gc).is_some() {
            if let Ok(json) = serde_json::to_string(&meta.class_subject_modes) {
                self.set_setting("class_subject_modes", &json);
            }
            changed = true;
        }
        if meta.class_subject_labels.remove(gc).is_some() {
            if let Ok(json) = serde_json::to_string(&meta.class_subject_labels) {
                self.set_setting("class_subject_labels", &json);
            }
            changed = true;
        }
        let _ = changed;
    }

    // --- Attached Google Drive Live Consolidation Sources ---
    pub fn get_drive_sources_state(&self) -> DriveSourcesStateDTO {
        let mut st = self
            .get_setting("drive_sources_state")
            .and_then(|raw| serde_json::from_str::<DriveSourcesStateDTO>(&raw).ok())
            .unwrap_or_else(|| DriveSourcesStateDTO {
                sources: Vec::new(),
                include_drive_on_sync: true,
                last_sync_at: None,
                last_sync_summary: String::new(),
            });
        // Default include_drive_on_sync to true when unset
        if self.get_setting("drive_sources_state").is_none() {
            st.include_drive_on_sync = true;
        }
        st
    }

    pub fn save_drive_sources_state(&self, st: &DriveSourcesStateDTO) {
        if let Ok(json) = serde_json::to_string(st) {
            self.set_setting("drive_sources_state", &json);
        }
    }

    pub fn upsert_drive_source(&self, rec: DriveSourceRecord) {
        let mut st = self.get_drive_sources_state();
        if let Some(existing) = st.sources.iter_mut().find(|s| s.url == rec.url) {
            existing.label = rec.label;
            existing.level_hint = rec.level_hint;
            existing.kind = rec.kind;
        } else {
            st.sources.push(rec);
        }
        self.save_drive_sources_state(&st);
    }

    pub fn remove_drive_source(&self, id: &str) {
        let mut st = self.get_drive_sources_state();
        st.sources.retain(|s| s.id != id);
        self.save_drive_sources_state(&st);
    }

    pub fn set_include_drive_on_sync(&self, enabled: bool) {
        let mut st = self.get_drive_sources_state();
        st.include_drive_on_sync = enabled;
        self.save_drive_sources_state(&st);
    }

    pub fn update_drive_source_status(&self, id: &str, file_count: usize, status: &str) {
        let mut st = self.get_drive_sources_state();
        let now = Utc::now().to_rfc3339();
        if let Some(item) = st.sources.iter_mut().find(|s| s.id == id) {
            item.last_synced_at = Some(now.clone());
            item.last_file_count = file_count;
            item.last_status = status.to_string();
        }
        st.last_sync_at = Some(now);
        self.save_drive_sources_state(&st);
    }

    pub fn set_drive_sync_summary(&self, summary: &str) {
        let mut st = self.get_drive_sources_state();
        st.last_sync_at = Some(Utc::now().to_rfc3339());
        st.last_sync_summary = summary.to_string();
        self.save_drive_sources_state(&st);
    }

    // --- Incremental Google Drive File Cache (Skip unchanged files on sync) ---
    pub fn get_drive_file_cache(&self) -> BTreeMap<String, DriveCachedFile> {
        self.get_setting("drive_file_cache")
            .and_then(|raw| serde_json::from_str::<BTreeMap<String, DriveCachedFile>>(&raw).ok())
            .unwrap_or_default()
    }

    pub fn save_drive_file_cache(&self, cache: &BTreeMap<String, DriveCachedFile>) {
        if let Ok(json) = serde_json::to_string(cache) {
            self.set_setting("drive_file_cache", &json);
        }
    }

    pub fn clear_drive_file_cache(&self) {
        self.set_setting("drive_file_cache", "{}");
    }

    pub fn remove_drive_cache_by_local_path(&self, local_path: &str) {
        let mut cache = self.get_drive_file_cache();
        let before = cache.len();
        cache.retain(|_, v| v.local_path != local_path);
        if cache.len() != before {
            self.save_drive_file_cache(&cache);
        }
    }

    // --- Report Typography & Print Style (Massive Global + Per-Class Overrides) ---
    pub fn get_report_style_store(&self) -> ReportStyleStore {
        self.get_setting("report_style_store")
            .and_then(|raw| serde_json::from_str::<ReportStyleStore>(&raw).ok())
            .unwrap_or_default()
    }

    pub fn save_report_style_store(&self, store: &ReportStyleStore) {
        if let Ok(json) = serde_json::to_string(store) {
            self.set_setting("report_style_store", &json);
        }
    }

    pub fn set_global_report_style(&self, style: ReportStyleConfig, clear_overrides: bool) {
        let mut store = self.get_report_style_store();
        store.global = style;
        if clear_overrides {
            store.class_overrides.clear();
        }
        self.save_report_style_store(&store);
    }

    pub fn set_class_report_style(&self, grade_code: &str, style: Option<ReportStyleConfig>) {
        let mut store = self.get_report_style_store();
        let gc = grade_code.trim().to_string();
        if gc.is_empty() {
            return;
        }
        match style {
            Some(s) => {
                store.class_overrides.insert(gc, s);
            }
            None => {
                store.class_overrides.remove(&gc);
            }
        }
        self.save_report_style_store(&store);
    }

    pub fn reset_report_style(&self, grade_code: Option<&str>) {
        match grade_code {
            Some(gc) if !gc.trim().is_empty() => {
                self.set_class_report_style(gc, None);
            }
            _ => {
                self.save_report_style_store(&ReportStyleStore::default());
            }
        }
    }

    pub fn resolve_report_options(
        &self,
        grade_code: &str,
        default_total_school_days: Option<i64>,
    ) -> ResolvedReportOptions {
        let meta = self.get_report_meta();
        let style_store = self.get_report_style_store();
        let resolved_style = style_store
            .class_overrides
            .get(grade_code)
            .cloned()
            .unwrap_or(style_store.global);
        let mut total_days = default_total_school_days;
        if let Ok(n) = meta.total_school_days.parse::<i64>() {
            if n > 0 {
                total_days = Some(n);
            }
        }
        let promo = meta.grade_promotions.get(grade_code);
        let promo_enabled = promo.map(|p| p.enabled).unwrap_or(false);
        let promo_text = if promo_enabled {
            let t = promo.map(|p| p.text.trim()).unwrap_or("");
            if t.is_empty() {
                default_promotion_text(grade_code)
            } else {
                t.to_string()
            }
        } else {
            String::new()
        };
        let subject_modes = meta
            .class_subject_modes
            .get(grade_code)
            .cloned()
            .unwrap_or_default();
        let subject_labels = meta
            .class_subject_labels
            .get(grade_code)
            .cloned()
            .unwrap_or_default();
        ResolvedReportOptions {
            report_title: meta.report_title,
            spins_subtitle: meta.spins_subtitle,
            report_period: meta.report_period,
            issue_date: meta.issue_date,
            total_school_days: total_days,
            promotion_enabled: promo_enabled,
            promotion_text: promo_text,
            style: resolved_style,
            subject_modes,
            subject_labels,
        }
    }

    pub fn delete_file_record(&self, file_path: &str) {
        let _ = self.conn.execute(
            "DELETE FROM file_records WHERE file_path = ?1",
            params![file_path],
        );
    }

    pub fn clear_all_records(&self, clear_source_folders: bool) {
        let _ = self.conn.execute("DELETE FROM file_records", []);
        if clear_source_folders {
            let _ = self.conn.execute("DELETE FROM source_folders", []);
            let _ = self.conn.execute("DELETE FROM sync_runs", []);
            self.clear_drive_file_cache();
        }
        self.reset_report_meta();
    }

    // --- Source Folders ---
    pub fn list_source_folders(&self) -> Vec<SourceFolderRecord> {
        let mut stmt = match self.conn.prepare(
            "
            SELECT sf.id, sf.folder_path, sf.label, sf.level_hint, sf.added_at, sf.last_synced_at,
                   (SELECT COUNT(*) FROM file_records fr WHERE fr.folder_id = sf.id) AS file_count
            FROM source_folders sf
            ORDER BY CASE sf.level_hint WHEN 'Primary' THEN 1 WHEN 'Lower' THEN 2 WHEN 'Higher' THEN 3 ELSE 4 END, sf.label ASC
            ",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = stmt
            .query_map([], |row| {
                let lvl_s: String = row.get(3)?;
                Ok(SourceFolderRecord {
                    id: row.get(0)?,
                    folder_path: row.get(1)?,
                    label: row.get(2)?,
                    level_hint: SchoolLevel::from_str_lossy(&lvl_s),
                    added_at: row.get(4)?,
                    last_synced_at: row.get(5)?,
                    file_count: row.get(6)?,
                })
            })
            .ok();
        match rows {
            Some(iter) => iter.filter_map(Result::ok).collect(),
            None => Vec::new(),
        }
    }

    pub fn upsert_source_folder(
        &self,
        folder_path: &Path,
        label: &str,
        level_hint: SchoolLevel,
    ) -> i64 {
        let raw_abs = fs::canonicalize(folder_path).unwrap_or_else(|_| PathBuf::from(folder_path));
        let abs_cow = raw_abs.to_string_lossy();
        let abs = abs_cow.strip_prefix(r"\\?\").unwrap_or(&abs_cow).to_string();
        let existing: Option<i64> = self
            .conn
            .query_row(
                "SELECT id FROM source_folders WHERE folder_path = ?1",
                params![abs],
                |r| r.get(0),
            )
            .optional()
            .ok()
            .flatten();

        if let Some(id) = existing {
            let _ = self.conn.execute(
                "UPDATE source_folders SET label = ?1, level_hint = ?2 WHERE id = ?3",
                params![label, level_hint.as_str(), id],
            );
            return id;
        }
        let now = Utc::now().to_rfc3339();
        let _ = self.conn.execute(
            "INSERT INTO source_folders (folder_path, label, level_hint, added_at) VALUES (?1, ?2, ?3, ?4)",
            params![abs, label, level_hint.as_str(), now],
        );
        self.conn.last_insert_rowid()
    }

    pub fn touch_source_folder_synced(&self, id: i64) {
        let now = Utc::now().to_rfc3339();
        let _ = self.conn.execute(
            "UPDATE source_folders SET last_synced_at = ?1 WHERE id = ?2",
            params![now, id],
        );
    }

    pub fn update_source_folder_path(&self, id: i64, new_path: &Path) {
        let raw_abs = fs::canonicalize(new_path).unwrap_or_else(|_| PathBuf::from(new_path));
        let abs_cow = raw_abs.to_string_lossy();
        let abs = abs_cow.strip_prefix(r"\\?\").unwrap_or(&abs_cow).to_string();
        let _ = self.conn.execute(
            "UPDATE source_folders SET folder_path = ?1 WHERE id = ?2",
            params![abs, id],
        );
    }

    pub fn remove_source_folder(&self, id: i64) {
        let _ = self
            .conn
            .execute("DELETE FROM file_records WHERE folder_id = ?1", params![id]);
        let _ = self
            .conn
            .execute("DELETE FROM source_folders WHERE id = ?1", params![id]);
    }

    // --- File Records ---
    pub fn list_file_records(&self) -> Vec<StoredFileRecord> {
        let mut stmt = match self.conn.prepare(
            "
            SELECT file_path, folder_id, file_name, level, grade_code, grade_display,
                   mtime_ms, size_bytes, sha256, student_count, error_count, warning_count,
                   class_json, issues_json, last_parsed_at
            FROM file_records
            ORDER BY CASE level WHEN 'Primary' THEN 1 WHEN 'Lower' THEN 2 WHEN 'Higher' THEN 3 ELSE 4 END, grade_code ASC
            ",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = stmt
            .query_map([], |row| {
                let lvl_s: String = row.get(3)?;
                let class_json: String = row.get(12)?;
                let issues_json: String = row.get(13)?;
                let class_summary: ClassSummaryDTO =
                    serde_json::from_str(&class_json).map_err(|e| {
                        rusqlite::Error::FromSqlConversionFailure(
                            12,
                            rusqlite::types::Type::Text,
                            Box::new(e),
                        )
                    })?;
                let issues: Vec<AuditIssue> = serde_json::from_str(&issues_json).unwrap_or_default();
                Ok(StoredFileRecord {
                    file_path: row.get(0)?,
                    folder_id: row.get(1)?,
                    file_name: row.get(2)?,
                    level: SchoolLevel::from_str_lossy(&lvl_s),
                    grade_code: row.get(4)?,
                    grade_display: row.get(5)?,
                    mtime_ms: row.get(6)?,
                    size_bytes: row.get(7)?,
                    sha256: row.get(8)?,
                    student_count: row.get::<_, i64>(9)? as usize,
                    error_count: row.get::<_, i64>(10)? as usize,
                    warning_count: row.get::<_, i64>(11)? as usize,
                    class_summary,
                    issues,
                    last_parsed_at: row.get(14)?,
                })
            })
            .ok();
        match rows {
            Some(iter) => iter.filter_map(Result::ok).collect(),
            None => Vec::new(),
        }
    }

    pub fn upsert_file_record(&self, rec: &StoredFileRecord) {
        let class_json = serde_json::to_string(&rec.class_summary).unwrap_or_else(|_| "{}".into());
        let issues_json = serde_json::to_string(&rec.issues).unwrap_or_else(|_| "[]".into());
        let _ = self.conn.execute(
            "
            INSERT OR REPLACE INTO file_records (
              file_path, folder_id, file_name, level, grade_code, grade_display,
              mtime_ms, size_bytes, sha256, student_count, error_count, warning_count,
              class_json, issues_json, last_parsed_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
            ",
            params![
                rec.file_path,
                rec.folder_id,
                rec.file_name,
                rec.level.as_str(),
                rec.grade_code,
                rec.grade_display,
                rec.mtime_ms,
                rec.size_bytes,
                rec.sha256,
                rec.student_count as i64,
                rec.error_count as i64,
                rec.warning_count as i64,
                class_json,
                issues_json,
                rec.last_parsed_at,
            ],
        );
    }

    pub fn delete_file_records_not_in(&self, valid_paths: &HashSet<String>) {
        for r in self.list_file_records() {
            if !valid_paths.contains(&r.file_path) {
                self.delete_file_record(&r.file_path);
            }
        }
    }

    // --- Sync Runs ---
    pub fn insert_sync_run(&self, run: &SyncRunRecord) {
        let _ = self.conn.execute(
            "
            INSERT INTO sync_runs (
              trigger, started_at, finished_at, files_checked, files_updated,
              total_classes, total_students, errors_count, warnings_count, status, summary
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
            ",
            params![
                run.trigger,
                run.started_at,
                run.finished_at,
                run.files_checked as i64,
                run.files_updated as i64,
                run.total_classes as i64,
                run.total_students as i64,
                run.errors_count as i64,
                run.warnings_count as i64,
                run.status,
                run.summary,
            ],
        );
        let _ = self.conn.execute(
            "DELETE FROM sync_runs WHERE id NOT IN (SELECT id FROM sync_runs ORDER BY id DESC LIMIT 50)",
            [],
        );
    }

    pub fn list_sync_runs(&self, limit: usize) -> Vec<SyncRunRecord> {
        let mut stmt = match self
            .conn
            .prepare("SELECT id, trigger, started_at, finished_at, files_checked, files_updated, total_classes, total_students, errors_count, warnings_count, status, summary FROM sync_runs ORDER BY id DESC LIMIT ?1")
        {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = stmt
            .query_map(params![limit as i64], |row| {
                Ok(SyncRunRecord {
                    id: row.get(0)?,
                    trigger: row.get(1)?,
                    started_at: row.get(2)?,
                    finished_at: row.get(3)?,
                    files_checked: row.get::<_, i64>(4)? as usize,
                    files_updated: row.get::<_, i64>(5)? as usize,
                    total_classes: row.get::<_, i64>(6)? as usize,
                    total_students: row.get::<_, i64>(7)? as usize,
                    errors_count: row.get::<_, i64>(8)? as usize,
                    warnings_count: row.get::<_, i64>(9)? as usize,
                    status: row.get(10)?,
                    summary: row.get(11)?,
                })
            })
            .ok();
        match rows {
            Some(iter) => iter.filter_map(Result::ok).collect(),
            None => Vec::new(),
        }
    }
}
