//! Per-(Academic Year, Term) SQLite Archive service.
//!
//! Layout inside <OutputDir>/Archives/:
//!   <YearSlug>/<Half_Yearly|Semester_2>/
//!     spins_<YearSlug>_<TermSlug>.sqlite   (self-contained SQLite archive database)
//!     Consolidation/                       (frozen Excel source snapshot)
//!     Reports_A5/ & PDF_A5/                (optional frozen A5 report snapshot)

use crate::formatters::safe_filename;
use crate::models::{
    ArchiveEntryDTO, ArchiveInspectClassDTO, ArchiveInspectDTO, ArchiveInspectStudentDTO,
    ClassWorkbookData, ResolvedReportOptions,
};
use chrono::Utc;
use rusqlite::{params, Connection};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub fn normalize_term(term: &str) -> (&'static str, &'static str) {
    match term.trim().to_lowercase().as_str() {
        "semester_2" | "semester 2" | "sem2" | "yearly" | "final" => ("semester_2", "Semester 2"),
        _ => ("half_yearly", "Half Yearly"),
    }
}

pub fn normalize_year_label(raw: &str) -> String {
    let trimmed = raw
        .trim()
        .trim_start_matches("Academic Year")
        .trim_start_matches("academic year")
        .trim();
    if trimmed.is_empty() {
        "2026 - 2027".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn year_slug(year_label: &str) -> String {
    let s = safe_filename(&year_label.replace('–', "-").replace('—', "-"));
    s.replace("_-_", "-").replace('_', "-")
}

fn term_slug(term_key: &str) -> &'static str {
    if term_key == "semester_2" {
        "Semester_2"
    } else {
        "Half_Yearly"
    }
}

pub fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<usize, String> {
    if !src.exists() {
        return Ok(0);
    }
    fs::create_dir_all(dst).map_err(|e| format!("Failed creating '{}': {e}", dst.display()))?;
    let mut copied = 0usize;
    for entry in fs::read_dir(src).map_err(|e| format!("Failed reading '{}': {e}", src.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        let name = entry.file_name();
        let name_s = name.to_string_lossy();
        if name_s.starts_with("~$") || name_s == ".DS_Store" {
            continue;
        }
        let target = dst.join(&name);
        if path.is_dir() {
            copied += copy_dir_recursive(&path, &target)?;
        } else if path.is_file() {
            fs::copy(&path, &target)
                .map_err(|e| format!("Failed copying '{}': {e}", path.display()))?;
            copied += 1;
        }
    }
    Ok(copied)
}

/// Saves a dedicated, self-contained SQLite archive database for `(academic_year, term)`
/// (e.g. `2026 - 2027` + `Half Yearly` or `Semester 2`), plus frozen Consolidation Excel & optional A5 reports.
pub fn save_term_archive(
    output_dir: &Path,
    academic_year_raw: &str,
    term_raw: &str,
    report_period: &str,
    issue_date: &str,
    total_school_days: Option<i64>,
    workbooks: &[(ClassWorkbookData, ResolvedReportOptions)],
    include_reports_copy: bool,
) -> Result<ArchiveEntryDTO, String> {
    if workbooks.is_empty() {
        return Err(
            "No synced classes available to archive. Please sync your Consolidation folders first."
                .into(),
        );
    }

    let year_lbl = normalize_year_label(academic_year_raw);
    let y_slug = year_slug(&year_lbl);
    let (term_key, term_lbl) = normalize_term(term_raw);
    let t_slug = term_slug(term_key);

    let archive_dir = output_dir.join("Archives").join(&y_slug).join(t_slug);
    fs::create_dir_all(&archive_dir)
        .map_err(|e| format!("Failed creating archive dir '{}': {e}", archive_dir.display()))?;

    let db_filename = format!("spins_{y_slug}_{t_slug}.sqlite");
    let db_path = archive_dir.join(&db_filename);
    if db_path.exists() {
        let _ = fs::remove_file(&db_path);
    }

    let saved_at = Utc::now().to_rfc3339();
    let total_classes = workbooks.len();
    let total_students: usize = workbooks.iter().map(|(wb, _)| wb.students.len()).sum();

    let mut conn =
        Connection::open(&db_path).map_err(|e| format!("Failed creating archive SQLite: {e}"))?;
    conn.execute_batch(
        "
        PRAGMA journal_mode = DELETE;
        CREATE TABLE archive_meta (
          key TEXT PRIMARY KEY,
          value TEXT NOT NULL
        );
        CREATE TABLE archived_classes (
          grade_code TEXT PRIMARY KEY,
          level TEXT NOT NULL,
          grade_display TEXT NOT NULL,
          file_name TEXT NOT NULL,
          student_count INTEGER NOT NULL,
          promotion_enabled INTEGER NOT NULL,
          promotion_text TEXT NOT NULL,
          error_count INTEGER NOT NULL,
          warning_count INTEGER NOT NULL
        );
        CREATE TABLE archived_students (
          grade_code TEXT NOT NULL,
          student_no INTEGER NOT NULL,
          name TEXT NOT NULL,
          subjects_assessed INTEGER NOT NULL,
          total_subjects INTEGER NOT NULL,
          total_marks TEXT NOT NULL,
          average_marks TEXT NOT NULL,
          overall_grade TEXT NOT NULL,
          attendance TEXT NOT NULL,
          attendance_days INTEGER,
          punctuality TEXT NOT NULL,
          conduct TEXT NOT NULL,
          neatness TEXT NOT NULL,
          comment TEXT NOT NULL,
          spins_programs_json TEXT NOT NULL,
          extracurriculars_json TEXT NOT NULL,
          activities_json TEXT NOT NULL,
          PRIMARY KEY (grade_code, student_no)
        );
        CREATE TABLE archived_subjects (
          grade_code TEXT NOT NULL,
          student_no INTEGER NOT NULL,
          subject_order INTEGER NOT NULL,
          subject_name TEXT NOT NULL,
          mark_value REAL,
          mark_display TEXT NOT NULL,
          grade TEXT NOT NULL,
          raw_mark TEXT NOT NULL,
          PRIMARY KEY (grade_code, student_no, subject_order)
        );
        CREATE TABLE archived_issues (
          id INTEGER PRIMARY KEY AUTOINCREMENT,
          severity TEXT NOT NULL,
          code TEXT NOT NULL,
          grade TEXT NOT NULL,
          student TEXT NOT NULL,
          field TEXT NOT NULL,
          cell TEXT NOT NULL,
          message TEXT NOT NULL
        );
        ",
    )
    .map_err(|e| format!("Failed initializing archive schema: {e}"))?;

    {
        let tx = conn
            .transaction()
            .map_err(|e| format!("Failed starting archive transaction: {e}"))?;

        let meta_pairs: [(&str, String); 9] = [
            ("academic_year", year_lbl.clone()),
            ("term", term_key.to_string()),
            ("term_label", term_lbl.to_string()),
            ("saved_at", saved_at.clone()),
            ("report_period", report_period.trim().to_string()),
            ("issue_date", issue_date.trim().to_string()),
            (
                "total_school_days",
                total_school_days.map(|d| d.to_string()).unwrap_or_default(),
            ),
            ("total_classes", total_classes.to_string()),
            ("total_students", total_students.to_string()),
        ];
        for (k, v) in &meta_pairs {
            tx.execute(
                "INSERT OR REPLACE INTO archive_meta (key, value) VALUES (?1, ?2)",
                params![k, v],
            )
            .map_err(|e| e.to_string())?;
        }

        for (wb, opts) in workbooks {
            let errs = wb
                .issues
                .iter()
                .filter(|i| matches!(i.severity, crate::models::Severity::Error))
                .count();
            let warns = wb
                .issues
                .iter()
                .filter(|i| matches!(i.severity, crate::models::Severity::Warning))
                .count();

            tx.execute(
                "INSERT OR REPLACE INTO archived_classes (grade_code, level, grade_display, file_name, student_count, promotion_enabled, promotion_text, error_count, warning_count) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    wb.grade_code,
                    wb.level.as_str(),
                    wb.grade_display,
                    wb.file_name,
                    wb.students.len() as i64,
                    if opts.promotion_enabled { 1i64 } else { 0i64 },
                    opts.promotion_text,
                    errs as i64,
                    warns as i64,
                ],
            )
            .map_err(|e| e.to_string())?;

            for s in &wb.students {
                let spins_json =
                    serde_json::to_string(&s.spins_programs).unwrap_or_else(|_| "[]".into());
                let extra_json =
                    serde_json::to_string(&s.extracurriculars).unwrap_or_else(|_| "[]".into());
                let act_json =
                    serde_json::to_string(&s.activities).unwrap_or_else(|_| "[]".into());

                tx.execute(
                    "INSERT OR REPLACE INTO archived_students (grade_code, student_no, name, subjects_assessed, total_subjects, total_marks, average_marks, overall_grade, attendance, attendance_days, punctuality, conduct, neatness, comment, spins_programs_json, extracurriculars_json, activities_json) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
                    params![
                        wb.grade_code,
                        s.no as i64,
                        s.name,
                        s.subjects_assessed as i64,
                        s.total_subjects as i64,
                        s.total_marks_display,
                        s.average_marks_display,
                        s.overall_grade,
                        s.attendance,
                        s.attendance_days,
                        s.punctuality,
                        s.conduct,
                        s.neatness,
                        s.comment,
                        spins_json,
                        extra_json,
                        act_json,
                    ],
                )
                .map_err(|e| e.to_string())?;

                for (s_idx, subj) in s.subjects.iter().enumerate() {
                    tx.execute(
                        "INSERT OR REPLACE INTO archived_subjects (grade_code, student_no, subject_order, subject_name, mark_value, mark_display, grade, raw_mark) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                        params![
                            wb.grade_code,
                            s.no as i64,
                            (s_idx + 1) as i64,
                            subj.name,
                            subj.mark_value,
                            subj.mark_display,
                            subj.grade,
                            subj.raw_mark,
                        ],
                    )
                    .map_err(|e| e.to_string())?;
                }
            }

            for iss in &wb.issues {
                let sev = match iss.severity {
                    crate::models::Severity::Error => "ERROR",
                    crate::models::Severity::Warning => "WARNING",
                    crate::models::Severity::Info => "INFO",
                };
                tx.execute(
                    "INSERT INTO archived_issues (severity, code, grade, student, field, cell, message) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![sev, iss.code, iss.grade, iss.student, iss.field, iss.cell, iss.message],
                )
                .map_err(|e| e.to_string())?;
            }
        }

        tx.commit().map_err(|e| format!("Failed committing archive: {e}"))?;
    }
    drop(conn);

    // Always snapshot source Excel files into the archive folder
    let cons_src = output_dir.join("Consolidation");
    let cons_dst = archive_dir.join("Consolidation");
    if cons_dst.exists() {
        let _ = fs::remove_dir_all(&cons_dst);
    }
    if cons_src.exists() {
        let _ = copy_dir_recursive(&cons_src, &cons_dst);
    }

    // Optionally snapshot generated A5 HTML & PDFs
    let rep_dst = archive_dir.join("Reports_A5");
    let pdf_dst = archive_dir.join("PDF_A5");
    if rep_dst.exists() {
        let _ = fs::remove_dir_all(&rep_dst);
    }
    if pdf_dst.exists() {
        let _ = fs::remove_dir_all(&pdf_dst);
    }
    if include_reports_copy {
        if output_dir.join("Reports_A5").exists() {
            copy_dir_recursive(&output_dir.join("Reports_A5"), &rep_dst)?;
        }
        if output_dir.join("PDF_A5").exists() {
            copy_dir_recursive(&output_dir.join("PDF_A5"), &pdf_dst)?;
        }
    }

    let db_size_bytes = fs::metadata(&db_path).map(|m| m.len()).unwrap_or(0);
    Ok(ArchiveEntryDTO {
        id: format!("{y_slug}/{t_slug}"),
        academic_year: year_lbl,
        term: term_key.to_string(),
        term_label: term_lbl.to_string(),
        db_path: db_path.to_string_lossy().to_string(),
        folder_path: archive_dir.to_string_lossy().to_string(),
        saved_at,
        total_classes,
        total_students,
        report_period: report_period.trim().to_string(),
        issue_date: issue_date.trim().to_string(),
        db_size_bytes,
        has_reports_copy: rep_dst.exists() || pdf_dst.exists(),
    })
}

pub fn list_archives(output_dir: &Path) -> Vec<ArchiveEntryDTO> {
    let root = output_dir.join("Archives");
    if !root.is_dir() {
        return Vec::new();
    }

    let mut out = Vec::new();
    let Ok(year_dirs) = fs::read_dir(&root) else {
        return out;
    };
    for y_ent in year_dirs.filter_map(Result::ok) {
        let y_path = y_ent.path();
        if !y_path.is_dir() {
            continue;
        }
        let Ok(term_dirs) = fs::read_dir(&y_path) else {
            continue;
        };
        for t_ent in term_dirs.filter_map(Result::ok) {
            let t_path = t_ent.path();
            if !t_path.is_dir() {
                continue;
            }
            let Ok(files) = fs::read_dir(&t_path) else {
                continue;
            };
            let sqlite_file = files
                .filter_map(Result::ok)
                .map(|e| e.path())
                .find(|p| p.extension().and_then(|s| s.to_str()) == Some("sqlite"));
            let Some(db_path) = sqlite_file else {
                continue;
            };

            if let Ok(entry) = read_archive_entry(&t_path, &db_path) {
                out.push(entry);
            }
        }
    }

    out.sort_by(|a, b| {
        b.academic_year
            .cmp(&a.academic_year)
            .then_with(|| a.term.cmp(&b.term))
    });
    out
}

fn read_archive_entry(folder_path: &Path, db_path: &Path) -> Result<ArchiveEntryDTO, String> {
    let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
    let mut meta: BTreeMap<String, String> = BTreeMap::new();
    let mut stmt = conn
        .prepare("SELECT key, value FROM archive_meta")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(|e| e.to_string())?;
    for pair in rows.filter_map(Result::ok) {
        meta.insert(pair.0, pair.1);
    }

    let academic_year = meta
        .get("academic_year")
        .cloned()
        .unwrap_or_else(|| "Unknown".into());
    let term = meta
        .get("term")
        .cloned()
        .unwrap_or_else(|| "half_yearly".into());
    let term_label = meta
        .get("term_label")
        .cloned()
        .unwrap_or_else(|| normalize_term(&term).1.to_string());
    let saved_at = meta.get("saved_at").cloned().unwrap_or_default();
    let total_classes = meta
        .get("total_classes")
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let total_students = meta
        .get("total_students")
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let report_period = meta.get("report_period").cloned().unwrap_or_default();
    let issue_date = meta.get("issue_date").cloned().unwrap_or_default();
    let db_size_bytes = fs::metadata(db_path).map(|m| m.len()).unwrap_or(0);
    let has_reports_copy =
        folder_path.join("Reports_A5").exists() || folder_path.join("PDF_A5").exists();

    let id = format!("{}/{}", year_slug(&academic_year), term_slug(&term));
    Ok(ArchiveEntryDTO {
        id,
        academic_year,
        term,
        term_label,
        db_path: db_path.to_string_lossy().to_string(),
        folder_path: folder_path.to_string_lossy().to_string(),
        saved_at,
        total_classes,
        total_students,
        report_period,
        issue_date,
        db_size_bytes,
        has_reports_copy,
    })
}

pub fn inspect_archive_db(db_path: &Path) -> Result<ArchiveInspectDTO, String> {
    if !db_path.is_file() {
        return Err(format!("Archive SQLite not found: {}", db_path.display()));
    }
    let conn = Connection::open(db_path).map_err(|e| format!("Failed opening archive DB: {e}"))?;
    let mut meta: BTreeMap<String, String> = BTreeMap::new();
    {
        let mut stmt = conn
            .prepare("SELECT key, value FROM archive_meta")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map_err(|e| e.to_string())?;
        for (k, v) in rows.filter_map(Result::ok) {
            meta.insert(k, v);
        }
    }

    let mut classes = Vec::new();
    {
        let mut c_stmt = conn
            .prepare(
                "SELECT level, grade_code, grade_display, student_count, promotion_text
                 FROM archived_classes
                 ORDER BY CASE level WHEN 'Primary' THEN 1 WHEN 'Lower' THEN 2 WHEN 'Higher' THEN 3 ELSE 4 END, grade_code ASC",
            )
            .map_err(|e| e.to_string())?;
        let c_rows = c_stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)? as usize,
                    r.get::<_, String>(4)?,
                ))
            })
            .map_err(|e| e.to_string())?;

        for (level, grade_code, grade_display, student_count, promotion_text) in
            c_rows.filter_map(Result::ok)
        {
            let mut s_stmt = conn
                .prepare(
                    "SELECT student_no, name, subjects_assessed, total_subjects, average_marks, overall_grade, attendance, comment
                     FROM archived_students WHERE grade_code = ?1 ORDER BY student_no ASC",
                )
                .map_err(|e| e.to_string())?;
            let students: Vec<ArchiveInspectStudentDTO> = s_stmt
                .query_map(params![&grade_code], |sr| {
                    let comment: String = sr.get(7)?;
                    let preview: String = comment.chars().take(80).collect();
                    Ok(ArchiveInspectStudentDTO {
                        no: sr.get::<_, i64>(0)? as usize,
                        name: sr.get(1)?,
                        assessed: sr.get::<_, i64>(2)? as usize,
                        total_subjects: sr.get::<_, i64>(3)? as usize,
                        avg: sr.get(4)?,
                        grade: sr.get(5)?,
                        attendance: sr.get(6)?,
                        comment_preview: preview,
                    })
                })
                .map_err(|e| e.to_string())?
                .filter_map(Result::ok)
                .collect();

            classes.push(ArchiveInspectClassDTO {
                level,
                grade_code,
                grade_display,
                student_count,
                promotion_text,
                students,
            });
        }
    }

    Ok(ArchiveInspectDTO {
        academic_year: meta.get("academic_year").cloned().unwrap_or_default(),
        term_label: meta.get("term_label").cloned().unwrap_or_default(),
        saved_at: meta.get("saved_at").cloned().unwrap_or_default(),
        report_period: meta.get("report_period").cloned().unwrap_or_default(),
        issue_date: meta.get("issue_date").cloned().unwrap_or_default(),
        db_path: db_path.to_string_lossy().to_string(),
        classes,
    })
}

/// Restores a saved Archive's frozen `Consolidation/` Excel folder back into `<OutputDir>/Consolidation/`.
pub fn restore_consolidation_from_archive(
    output_dir: &Path,
    archive_folder: &Path,
) -> Result<usize, String> {
    let archives_root = output_dir.join("Archives");
    let canon_root = fs::canonicalize(&archives_root).unwrap_or(archives_root);
    let canon_arch =
        fs::canonicalize(archive_folder).unwrap_or_else(|_| PathBuf::from(archive_folder));
    if !canon_arch.starts_with(&canon_root) {
        return Err("Archive folder must live inside workspace Archives/.".into());
    }
    let src_cons = canon_arch.join("Consolidation");
    if !src_cons.is_dir() {
        return Err("This archive does not contain a Consolidation/ Excel snapshot.".into());
    }
    let dst_cons = output_dir.join("Consolidation");
    if dst_cons.exists() {
        let _ = fs::remove_dir_all(&dst_cons);
    }
    copy_dir_recursive(&src_cons, &dst_cons)
}

pub fn delete_archive(output_dir: &Path, folder_path: &Path) -> Result<(), String> {
    let archives_root = output_dir.join("Archives");
    let canon_root = fs::canonicalize(&archives_root).unwrap_or(archives_root);
    let canon_target = fs::canonicalize(folder_path).unwrap_or_else(|_| folder_path.to_path_buf());
    if !canon_target.starts_with(&canon_root) || canon_target == canon_root {
        return Err("Refusing to delete path outside workspace Archives/ folder.".into());
    }
    if canon_target.exists() {
        fs::remove_dir_all(&canon_target)
            .map_err(|e| format!("Failed deleting archive folder: {e}"))?;
    }
    if let Some(parent) = canon_target.parent() {
        if parent != canon_root {
            if let Ok(mut rd) = fs::read_dir(parent) {
                if rd.next().is_none() {
                    let _ = fs::remove_dir(parent);
                }
            }
        }
    }
    Ok(())
}
