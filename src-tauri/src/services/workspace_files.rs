//! Managed Workspace filesystem helpers: SHA-256 hashing, Excel discovery, lock checks,
//! Consolidation folder copying, and safe output cleanup.

use crate::models::{ClassSummaryDTO, SchoolLevel};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

pub fn sha256_file(file_path: &Path) -> Result<String, String> {
    let data = fs::read(file_path).map_err(|e| format!("Failed reading '{}': {e}", file_path.display()))?;
    let mut hasher = Sha256::new();
    hasher.update(&data);
    let digest = hasher.finalize();
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

pub fn list_xlsx_in_dir(dir_path: &Path) -> Vec<PathBuf> {
    let Ok(rd) = fs::read_dir(dir_path) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = rd
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            if !p.is_file() {
                return false;
            }
            let name = p
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            name.to_lowercase().ends_with(".xlsx") && !name.starts_with("~$")
        })
        .collect();
    out.sort();
    out
}

pub fn list_open_excel_locks(dir_path: &Path) -> Vec<String> {
    let Ok(rd) = fs::read_dir(dir_path) else {
        return Vec::new();
    };
    let mut out: Vec<String> = rd
        .filter_map(Result::ok)
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with("~$") && name.to_lowercase().ends_with(".xlsx") {
                Some(name[2..].to_string())
            } else {
                None
            }
        })
        .collect();
    out.sort();
    out
}

pub fn is_inside_dir(target_path: &Path, parent_dir: &Path) -> bool {
    let t = fs::canonicalize(target_path).unwrap_or_else(|_| target_path.to_path_buf());
    let p = fs::canonicalize(parent_dir).unwrap_or_else(|_| parent_dir.to_path_buf());
    t == p || t.starts_with(&p)
}

pub fn canonical_bucket_name(level: SchoolLevel) -> &'static str {
    match level {
        SchoolLevel::Primary => "Primary Consolidation",
        SchoolLevel::Lower => "Lower Consolidation",
        SchoolLevel::Higher => "Higher Consolidation",
        SchoolLevel::Other => "Uploaded Consolidation",
    }
}

pub fn natural_grade_sort(a: &ClassSummaryDTO, b: &ClassSummaryDTO) -> std::cmp::Ordering {
    let dl = a.level.sort_order().cmp(&b.level.sort_order());
    if dl != std::cmp::Ordering::Equal {
        return dl;
    }
    let na = extract_first_int(&a.grade_code).unwrap_or(99);
    let nb = extract_first_int(&b.grade_code).unwrap_or(99);
    if na != nb {
        return na.cmp(&nb);
    }
    a.grade_code.cmp(&b.grade_code)
}

fn extract_first_int(s: &str) -> Option<u32> {
    let digits: String = s
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit())
        .collect();
    if digits.is_empty() {
        None
    } else {
        digits.parse().ok()
    }
}

pub fn copy_folder_xlsx(src_dir: &Path, dest_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dest_dir).map_err(|e| format!("Failed creating '{}': {e}", dest_dir.display()))?;
    let src_canon = fs::canonicalize(src_dir).unwrap_or_else(|_| src_dir.to_path_buf());
    let dst_canon = fs::canonicalize(dest_dir).unwrap_or_else(|_| dest_dir.to_path_buf());
    if src_canon == dst_canon {
        return Ok(());
    }
    for fp in list_xlsx_in_dir(src_dir) {
        if let Some(fname) = fp.file_name() {
            let dest_file = dest_dir.join(fname);
            fs::copy(&fp, &dest_file)
                .map_err(|e| format!("Failed copying '{}' to '{}': {e}", fp.display(), dest_file.display()))?;
        }
    }
    Ok(())
}

pub fn remove_class_output_files(output_dir: &Path, level_slug: &str, grade_slug: &str) {
    let dirs_to_remove = [
        output_dir.join("Reports").join(level_slug).join(grade_slug),
        output_dir.join("Reports_A5").join(level_slug).join(grade_slug),
        output_dir.join("PDF").join(level_slug).join(grade_slug),
        output_dir.join("PDF_A5").join(level_slug).join(grade_slug),
    ];
    for d in &dirs_to_remove {
        if d.exists() {
            let _ = fs::remove_dir_all(d);
        }
    }
    let files_to_remove = [
        output_dir
            .join("PDF")
            .join(level_slug)
            .join(format!("{grade_slug}_ALL.pdf")),
        output_dir
            .join("PDF_A5")
            .join(level_slug)
            .join(format!("{grade_slug}_ALL_A5.pdf")),
    ];
    for f in &files_to_remove {
        if f.exists() {
            let _ = fs::remove_file(f);
        }
    }
}

pub fn clear_workspace_output(output_dir: &Path, include_consolidation: bool) {
    if !output_dir.exists() {
        return;
    }
    let mut sub_targets = vec!["Reports", "Reports_A5", "PDF", "PDF_A5", "audit_report.json"];
    if include_consolidation {
        sub_targets.push("Consolidation");
        sub_targets.push("_Imported_Sources");
    }
    for rel in sub_targets {
        let full = output_dir.join(rel);
        if full.is_dir() {
            let _ = fs::remove_dir_all(&full);
        } else if full.is_file() {
            let _ = fs::remove_file(&full);
        }
    }
}
