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

/// Strips Windows extended-length UNC prefix (`\\?\C:\...` -> `C:\...`, `\\?\UNC\a\b` -> `\\a\b`).
pub fn strip_win_unc_prefix(path: &Path) -> PathBuf {
    let s = path.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path.to_path_buf()
    }
}

fn lexically_normalize(path: &Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Canonicalizes the deepest existing ancestor of `path`, appends any not-yet-created trailing
/// segments (after resolving `.` and `..`), and strips Windows `\\?\` UNC prefixes so existing
/// and new files inside the same workspace compare reliably across Windows, macOS, and Linux.
pub fn clean_canonical_path(path: &Path) -> PathBuf {
    let stripped = lexically_normalize(&strip_win_unc_prefix(path));
    if let Ok(c) = fs::canonicalize(&stripped) {
        return strip_win_unc_prefix(&c);
    }

    let mut missing: Vec<std::ffi::OsString> = Vec::new();
    let mut cursor = stripped.as_path();
    let mut base: Option<PathBuf> = None;

    while let Some(parent) = cursor.parent() {
        if let Some(name) = cursor.file_name() {
            missing.push(name.to_os_string());
        }
        if parent.as_os_str().is_empty() {
            break;
        }
        if let Ok(c) = fs::canonicalize(parent) {
            base = Some(strip_win_unc_prefix(&c));
            break;
        }
        cursor = parent;
    }

    let mut out = base.unwrap_or_else(|| strip_win_unc_prefix(cursor));
    for seg in missing.into_iter().rev() {
        out.push(seg);
    }
    out
}

pub fn is_inside_dir(target_path: &Path, parent_dir: &Path) -> bool {
    let t = clean_canonical_path(target_path);
    let p = clean_canonical_path(parent_dir);

    #[cfg(target_os = "windows")]
    {
        let ts = t
            .to_string_lossy()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_lowercase();
        let ps = p
            .to_string_lossy()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_lowercase();
        ts == ps
            || (ts.len() > ps.len()
                && ts.starts_with(&ps)
                && ts.as_bytes()[ps.len()] == b'\\')
    }

    #[cfg(not(target_os = "windows"))]
    {
        t == p || t.starts_with(&p)
    }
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
    let src_canon = clean_canonical_path(src_dir);
    let dst_canon = clean_canonical_path(dest_dir);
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

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_strip_win_unc_prefix() {
        assert_eq!(
            strip_win_unc_prefix(Path::new(r"\\?\C:\Users\AXIO\Documents")),
            PathBuf::from(r"C:\Users\AXIO\Documents")
        );
        assert_eq!(
            strip_win_unc_prefix(Path::new(r"\\?\UNC\server\share\dir")),
            PathBuf::from(r"\\server\share\dir")
        );
    }

    #[test]
    fn test_is_inside_dir_for_nonexistent_nested_files_and_traversal() {
        let tmp = tempdir().unwrap();
        let root = tmp.path();
        let nested_new_html = root
            .join("Reports_A5")
            .join("Primary")
            .join("Grade_3P")
            .join("01_Arianna_Belle_Sanders_A5.html");
        let nested_new_pdf = root
            .join("PDF_A5")
            .join("Primary")
            .join("Grade_3P")
            .join("01_Arianna_Belle_Sanders_A5.pdf");
        let escaped = root.join("Reports_A5").join("..").join("..").join("outside.html");

        assert!(is_inside_dir(&nested_new_html, root));
        assert!(is_inside_dir(&nested_new_pdf, root));
        assert!(!is_inside_dir(&escaped, root));
    }
}
