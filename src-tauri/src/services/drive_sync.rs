//! Google Drive Live Consolidation Source Puller.
//!
//! Supports attaching:
//!   1. Google Drive Folder links (`https://drive.google.com/drive/folders/<ID>`)
//!      — recursively discovers Primary/Lower/Higher subfolders and all `.xlsx` / Google Sheets files
//!        via Drive's `embeddedfolderview` (no API key required for link-shared folders) or Drive API v3 if an API key is provided.
//!   2. Direct Google Sheets links (`https://docs.google.com/spreadsheets/d/<ID>/...`)
//!      — exports live `.xlsx` via `/export?format=xlsx`.
//!   3. Direct Google Drive `.xlsx` file links (`https://drive.google.com/file/d/<ID>/...`)
//!      — downloads live `.xlsx` via `drive.usercontent.google.com/download`.
//!
//! All downloaded workbooks are validated (ZIP/XLSX magic bytes `PK\x03\x04`) and written into
//! `<OutputDir>/Consolidation/<Bucket>/` so they become the primary live data source for report generation.

use crate::formatters::{detect_level_from_filename, detect_level_from_folder, safe_filename};
use crate::models::{DriveSourceRecord, SchoolLevel};
use crate::services::workspace_files::canonical_bucket_name;
use rayon::prelude::*;
use regex::Regex;
use std::collections::HashSet;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParsedDriveUrl {
    Folder(String),
    Spreadsheet(String),
    File(String),
}

#[derive(Debug, Clone)]
pub struct DrivePullSummary {
    pub files_downloaded: usize,
    pub touched_buckets: Vec<(PathBuf, String, SchoolLevel)>,
    pub warnings: Vec<String>,
}

/// Parses a Google Drive folder, Google Sheets, or Google Drive file URL into its kind & resource ID.
pub fn parse_google_drive_url(raw_url: &str) -> Result<ParsedDriveUrl, String> {
    let url = raw_url.trim();
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err("Google Drive link must start with https://".into());
    }

    static FOLDER_RE: OnceLock<Regex> = OnceLock::new();
    let folder_re = FOLDER_RE.get_or_init(|| {
        Regex::new(r"(?i)drive\.google\.com/(?:drive/(?:u/\d+/)?)?folders/([a-zA-Z0-9_-]{10,})")
            .unwrap()
    });
    if let Some(cap) = folder_re.captures(url) {
        return Ok(ParsedDriveUrl::Folder(cap[1].to_string()));
    }

    static SHEET_RE: OnceLock<Regex> = OnceLock::new();
    let sheet_re = SHEET_RE.get_or_init(|| {
        Regex::new(r"(?i)docs\.google\.com/spreadsheets/(?:u/\d+/)?d/([a-zA-Z0-9_-]{10,})")
            .unwrap()
    });
    if let Some(cap) = sheet_re.captures(url) {
        return Ok(ParsedDriveUrl::Spreadsheet(cap[1].to_string()));
    }

    static FILE_RE: OnceLock<Regex> = OnceLock::new();
    let file_re = FILE_RE.get_or_init(|| {
        Regex::new(r"(?i)drive\.google\.com/file/d/([a-zA-Z0-9_-]{10,})").unwrap()
    });
    if let Some(cap) = file_re.captures(url) {
        return Ok(ParsedDriveUrl::File(cap[1].to_string()));
    }

    static ID_PARAM_RE: OnceLock<Regex> = OnceLock::new();
    let id_re = ID_PARAM_RE.get_or_init(|| {
        Regex::new(r"(?i)drive\.google\.com/.*[?&]id=([a-zA-Z0-9_-]{10,})").unwrap()
    });
    if let Some(cap) = id_re.captures(url) {
        return Ok(ParsedDriveUrl::File(cap[1].to_string()));
    }

    Err(
        "Unrecognized Google Drive URL. Use a Google Drive folder link (drive.google.com/drive/folders/...), Google Sheets link (docs.google.com/spreadsheets/d/...), or Drive file link (drive.google.com/file/d/...)."
            .into(),
    )
}

fn http_agent() -> Result<ureq::Agent, String> {
    let tls = native_tls::TlsConnector::new()
        .map_err(|e| format!("Failed initializing OS TLS connector: {e}"))?;
    Ok(ureq::AgentBuilder::new()
        .tls_connector(Arc::new(tls))
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(45))
        .user_agent("SpInS-Report-Studio/2.0")
        .build())
}

fn fetch_text(agent: &ureq::Agent, url: &str) -> Result<String, String> {
    let resp = agent
        .get(url)
        .call()
        .map_err(|e| format!("Network error fetching Google Drive: {e}"))?;
    let final_url = resp.get_url().to_string();
    if final_url.contains("accounts.google.com") {
        return Err(
            "Google Drive requires sign-in (link is private). Set sharing to 'Anyone with the link -> Viewer', or attach a local Google Drive Desktop folder instead."
                .into(),
        );
    }
    resp.into_string()
        .map_err(|e| format!("Failed reading Google Drive response: {e}"))
}

fn fetch_xlsx_bytes(agent: &ureq::Agent, url: &str) -> Result<(Vec<u8>, Option<String>), String> {
    let resp = agent
        .get(url)
        .call()
        .map_err(|e| format!("Network error downloading file from Google Drive: {e}"))?;
    let final_url = resp.get_url().to_string();
    if final_url.contains("accounts.google.com") {
        return Err(
            "Google Drive file is private (requires login). Share it as 'Anyone with the link -> Viewer', or use Google Drive Desktop folder sync."
                .into(),
        );
    }
    let cd_name = resp
        .header("content-disposition")
        .and_then(parse_content_disposition_filename);

    let mut bytes = Vec::new();
    resp.into_reader()
        .take(50 * 1024 * 1024)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Failed reading downloaded Excel bytes: {e}"))?;

    // Validate XLSX (ZIP magic bytes PK\x03\x04)
    if bytes.len() < 4 || &bytes[0..4] != b"PK\x03\x04" {
        let preview = String::from_utf8_lossy(&bytes[..bytes.len().min(300)]).to_lowercase();
        if preview.contains("accounts.google.com")
            || preview.contains("sign in")
            || preview.contains("servicelogin")
        {
            return Err(
                "Google Drive returned a login page (file is restricted). Change sharing to 'Anyone with the link -> Viewer', or use Google Drive Desktop folder."
                    .into(),
            );
        }
        return Err(
            "Downloaded content is not a valid .xlsx Excel workbook (make sure the Drive link points to an Excel or Google Sheets file shared with Viewer access)."
                .into(),
        );
    }

    Ok((bytes, cd_name))
}

fn parse_content_disposition_filename(header: &str) -> Option<String> {
    static CD_UTF8_RE: OnceLock<Regex> = OnceLock::new();
    let re_utf8 = CD_UTF8_RE.get_or_init(|| Regex::new(r#"(?i)filename\*=UTF-8''([^;\r\n]+)"#).unwrap());
    if let Some(cap) = re_utf8.captures(header) {
        return Some(percent_decode(&cap[1]));
    }
    static CD_RE: OnceLock<Regex> = OnceLock::new();
    let re = CD_RE.get_or_init(|| Regex::new(r#"(?i)filename="?([^";\r\n]+)"?"#).unwrap());
    re.captures(header).map(|c| c[1].trim().to_string())
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(v) = u8::from_str_radix(hex, 16) {
                    out.push(v);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn decode_html_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
}

#[derive(Debug, Clone)]
enum FolderEntry {
    Subfolder { id: String, name: String },
    Spreadsheet { id: String, name: String },
    File { id: String, name: String },
}

/// Parses Google Drive's public `embeddedfolderview?id=<FOLDER_ID>` HTML to list child folders & files.
fn parse_embedded_folder_html(html: &str) -> Vec<FolderEntry> {
    static ENTRY_RE: OnceLock<Regex> = OnceLock::new();
    let re = ENTRY_RE.get_or_init(|| {
        Regex::new(
            r#"(?is)<a[^>]+href="(https://(?:drive|docs)\.google\.com/[^"]+)"[^>]*>.*?<div[^>]*class="[^"]*flip-entry-title[^"]*"[^>]*>([^<]+)</div>"#,
        )
        .unwrap()
    });

    let mut out = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for cap in re.captures_iter(html) {
        let href = decode_html_entities(&cap[1]);
        let title = decode_html_entities(cap[2].trim());
        if title.is_empty() || title.starts_with("~$") {
            continue;
        }
        if let Ok(parsed) = parse_google_drive_url(&href) {
            match parsed {
                ParsedDriveUrl::Folder(id) => {
                    if seen.insert(format!("dir:{id}")) {
                        out.push(FolderEntry::Subfolder { id, name: title });
                    }
                }
                ParsedDriveUrl::Spreadsheet(id) => {
                    if seen.insert(format!("sheet:{id}")) {
                        out.push(FolderEntry::Spreadsheet { id, name: title });
                    }
                }
                ParsedDriveUrl::File(id) => {
                    if seen.insert(format!("file:{id}")) {
                        out.push(FolderEntry::File { id, name: title });
                    }
                }
            }
        }
    }
    out
}

fn ensure_xlsx_filename(raw_name: &str, fallback_id: &str) -> String {
    let trimmed = raw_name.trim();
    let clean = if trimmed.is_empty() {
        format!("Drive_{fallback_id}.xlsx")
    } else {
        trimmed
            .chars()
            .filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
            .collect::<String>()
            .trim()
            .to_string()
    };
    if clean.to_lowercase().ends_with(".xlsx") {
        clean
    } else {
        format!("{clean}.xlsx")
    }
}

fn download_spreadsheet_or_file(
    agent: &ureq::Agent,
    is_sheet: bool,
    id: &str,
    hint_name: Option<&str>,
) -> Result<(Vec<u8>, String), String> {
    let urls: Vec<String> = if is_sheet {
        vec![
            format!("https://docs.google.com/spreadsheets/d/{id}/export?format=xlsx"),
            format!("https://drive.usercontent.google.com/download?id={id}&export=download&confirm=t"),
        ]
    } else {
        vec![
            format!("https://drive.usercontent.google.com/download?id={id}&export=download&confirm=t"),
            format!("https://drive.google.com/uc?export=download&id={id}"),
            format!("https://docs.google.com/spreadsheets/d/{id}/export?format=xlsx"),
        ]
    };

    let mut last_err = String::new();
    for u in urls {
        match fetch_xlsx_bytes(agent, &u) {
            Ok((bytes, cd_name)) => {
                let raw_name = hint_name
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| s.to_string())
                    .or(cd_name)
                    .unwrap_or_else(|| format!("Drive_{id}.xlsx"));
                return Ok((bytes, ensure_xlsx_filename(&raw_name, id)));
            }
            Err(e) => {
                last_err = e;
            }
        }
    }
    Err(last_err)
}

fn resolve_target_bucket(
    folder_hint: Option<&str>,
    file_name: &str,
    source_level_hint: SchoolLevel,
) -> (String, SchoolLevel) {
    if let Some(fh) = folder_hint {
        if let Some(lvl) = detect_level_from_folder(fh) {
            return (canonical_bucket_name(lvl).to_string(), lvl);
        }
    }
    if source_level_hint != SchoolLevel::Other {
        return (
            canonical_bucket_name(source_level_hint).to_string(),
            source_level_hint,
        );
    }
    let det = detect_level_from_filename(file_name);
    (canonical_bucket_name(det).to_string(), det)
}

fn should_skip_drive_subfolder(name: &str) -> bool {
    let low = name.trim().to_lowercase();
    matches!(
        low.as_str(),
        "comment"
            | "comments"
            | "template"
            | "templates"
            | "archive"
            | "archives"
            | "backup"
            | "backups"
            | "report"
            | "reports"
            | "reports_a5"
            | "pdf"
            | "pdf_a5"
    )
}

#[derive(Debug, Clone)]
struct DownloadTask {
    is_sheet: bool,
    id: String,
    name: String,
    folder_hint: Option<String>,
    source_level_hint: SchoolLevel,
}

fn collect_folder_tasks_recursive(
    agent: &ureq::Agent,
    folder_id: &str,
    folder_name_hint: Option<&str>,
    source_level_hint: SchoolLevel,
    depth: usize,
    visited_folders: &mut HashSet<String>,
    tasks: &mut Vec<DownloadTask>,
    warnings: &mut Vec<String>,
) -> Result<(), String> {
    if depth > 3 || !visited_folders.insert(folder_id.to_string()) {
        return Ok(());
    }

    let embed_url = format!("https://drive.google.com/embeddedfolderview?id={folder_id}#list");
    let html = fetch_text(agent, &embed_url)?;
    let entries = parse_embedded_folder_html(&html);

    if entries.is_empty() && depth == 0 {
        return Err(
            "No Excel (.xlsx) or Google Sheets files found in this Drive folder (make sure the folder is shared as 'Anyone with the link -> Viewer' and contains Consolidation files/subfolders)."
                .into(),
        );
    }

    for entry in entries {
        match entry {
            FolderEntry::Subfolder { id, name } => {
                if should_skip_drive_subfolder(&name) {
                    continue;
                }
                if let Err(e) = collect_folder_tasks_recursive(
                    agent,
                    &id,
                    Some(&name),
                    source_level_hint,
                    depth + 1,
                    visited_folders,
                    tasks,
                    warnings,
                ) {
                    warnings.push(format!("Folder '{name}': {e}"));
                }
            }
            FolderEntry::Spreadsheet { id, name } => {
                tasks.push(DownloadTask {
                    is_sheet: true,
                    id,
                    name,
                    folder_hint: folder_name_hint.map(|s| s.to_string()),
                    source_level_hint,
                });
            }
            FolderEntry::File { id, name } => {
                let low = name.to_lowercase();
                if !low.ends_with(".xlsx")
                    && !low.contains("consolidation")
                    && !low.contains("cons.")
                    && !low.contains("grade")
                {
                    continue;
                }
                tasks.push(DownloadTask {
                    is_sheet: false,
                    id,
                    name,
                    folder_hint: folder_name_hint.map(|s| s.to_string()),
                    source_level_hint,
                });
            }
        }
    }
    Ok(())
}

fn pull_folder_recursive(
    agent: &ureq::Agent,
    folder_id: &str,
    folder_name_hint: Option<&str>,
    source_level_hint: SchoolLevel,
    output_dir: &Path,
    visited_folders: &mut HashSet<String>,
    touched: &mut HashSet<(PathBuf, String, SchoolLevel)>,
    warnings: &mut Vec<String>,
) -> Result<usize, String> {
    let mut tasks: Vec<DownloadTask> = Vec::new();
    collect_folder_tasks_recursive(
        agent,
        folder_id,
        folder_name_hint,
        source_level_hint,
        0,
        visited_folders,
        &mut tasks,
        warnings,
    )?;

    if tasks.is_empty() {
        return Err("No Consolidation Excel / Google Sheets files found inside this Drive folder.".into());
    }

    // Download workbooks concurrently (4 parallel threads -> ~4x faster sync for 26 classes!)
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(4.min(tasks.len()))
        .build()
        .map_err(|e| format!("Failed creating Drive download pool: {e}"))?;

    let results: Vec<Result<(PathBuf, String, SchoolLevel), String>> = pool.install(|| {
        tasks
            .par_iter()
            .map(|task| {
                let local_agent = http_agent()?;
                let (bytes, fname) = download_spreadsheet_or_file(
                    &local_agent,
                    task.is_sheet,
                    &task.id,
                    Some(&task.name),
                )
                .map_err(|e| format!("'{}': {e}", task.name))?;
                let (bucket, lvl) = resolve_target_bucket(
                    task.folder_hint.as_deref(),
                    &fname,
                    task.source_level_hint,
                );
                let dest_dir = output_dir.join("Consolidation").join(&bucket);
                fs::create_dir_all(&dest_dir)
                    .map_err(|e| format!("Failed creating '{}': {e}", dest_dir.display()))?;
                let dest_file = dest_dir.join(&fname);
                fs::write(&dest_file, &bytes)
                    .map_err(|e| format!("Failed writing '{}': {e}", dest_file.display()))?;
                Ok((dest_dir, bucket, lvl))
            })
            .collect()
    });

    let mut count = 0usize;
    for res in results {
        match res {
            Ok(bucket_info) => {
                touched.insert(bucket_info);
                count += 1;
            }
            Err(e) => warnings.push(e),
        }
    }
    Ok(count)
}

/// Pulls latest `.xlsx` consolidation workbooks from a single attached `DriveSourceRecord`
/// directly into `<OutputDir>/Consolidation/<Bucket>/`.
pub fn pull_drive_source_to_consolidation(
    source: &DriveSourceRecord,
    output_dir: &Path,
) -> Result<DrivePullSummary, String> {
    let parsed = parse_google_drive_url(&source.url)?;
    let agent = http_agent()?;
    let mut touched: HashSet<(PathBuf, String, SchoolLevel)> = HashSet::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut visited: HashSet<String> = HashSet::new();

    let files_downloaded = match parsed {
        ParsedDriveUrl::Folder(folder_id) => pull_folder_recursive(
            &agent,
            &folder_id,
            if source.label.trim().is_empty() {
                None
            } else {
                Some(source.label.as_str())
            },
            source.level_hint,
            output_dir,
            &mut visited,
            &mut touched,
            &mut warnings,
        )?,
        ParsedDriveUrl::Spreadsheet(sheet_id) => {
            let hint = if source.label.trim().is_empty() {
                None
            } else {
                Some(source.label.as_str())
            };
            let (bytes, fname) = download_spreadsheet_or_file(&agent, true, &sheet_id, hint)?;
            let safe_f = if fname.is_empty() {
                format!("{}.xlsx", safe_filename(&source.label))
            } else {
                fname
            };
            let (bucket, lvl) = resolve_target_bucket(None, &safe_f, source.level_hint);
            let dest_dir = output_dir.join("Consolidation").join(&bucket);
            fs::create_dir_all(&dest_dir)
                .map_err(|e| format!("Failed creating '{}': {e}", dest_dir.display()))?;
            fs::write(dest_dir.join(&safe_f), &bytes)
                .map_err(|e| format!("Failed saving '{}': {e}", safe_f))?;
            touched.insert((dest_dir, bucket, lvl));
            1
        }
        ParsedDriveUrl::File(file_id) => {
            let hint = if source.label.trim().is_empty() {
                None
            } else {
                Some(source.label.as_str())
            };
            let (bytes, fname) = download_spreadsheet_or_file(&agent, false, &file_id, hint)?;
            let (bucket, lvl) = resolve_target_bucket(None, &fname, source.level_hint);
            let dest_dir = output_dir.join("Consolidation").join(&bucket);
            fs::create_dir_all(&dest_dir)
                .map_err(|e| format!("Failed creating '{}': {e}", dest_dir.display()))?;
            fs::write(dest_dir.join(&fname), &bytes)
                .map_err(|e| format!("Failed saving '{}': {e}", fname))?;
            touched.insert((dest_dir, bucket, lvl));
            1
        }
    };

    Ok(DrivePullSummary {
        files_downloaded,
        touched_buckets: touched.into_iter().collect(),
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_google_drive_urls() {
        assert_eq!(
            parse_google_drive_url(
                "https://drive.google.com/drive/folders/1AbCdEfGhIjKlMnOpQrStUvWxYz?usp=sharing"
            )
            .unwrap(),
            ParsedDriveUrl::Folder("1AbCdEfGhIjKlMnOpQrStUvWxYz".into())
        );
        assert_eq!(
            parse_google_drive_url(
                "https://docs.google.com/spreadsheets/d/1XyZ9876543210abcdef/edit#gid=0"
            )
            .unwrap(),
            ParsedDriveUrl::Spreadsheet("1XyZ9876543210abcdef".into())
        );
        assert_eq!(
            parse_google_drive_url(
                "https://drive.google.com/file/d/1FileIdExample98765/view?usp=drive_link"
            )
            .unwrap(),
            ParsedDriveUrl::File("1FileIdExample98765".into())
        );
        assert!(parse_google_drive_url("ftp://bad-url").is_err());
    }

    #[test]
    fn test_parse_embedded_folder_html() {
        let sample = r#"
        <div class="flip-entry">
          <a href="https://drive.google.com/drive/folders/1PrimarySubFolderID">
            <div class="flip-entry-title">Primary Consolidation</div>
          </a>
        </div>
        <div class="flip-entry">
          <a href="https://docs.google.com/spreadsheets/d/1Grade7PSheetID123/edit">
            <div class="flip-entry-title">Grade 7P Consolidation</div>
          </a>
        </div>
        <div class="flip-entry">
          <a href="https://drive.google.com/file/d/1Grade8PFileID456/view">
            <div class="flip-entry-title">Grade 8P Consolidation.xlsx</div>
          </a>
        </div>
        "#;
        let entries = parse_embedded_folder_html(sample);
        assert_eq!(entries.len(), 3);
    }
}
