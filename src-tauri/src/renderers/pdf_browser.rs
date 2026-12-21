//! Headless Chromium/Edge/Chrome/Brave PDF renderer for JSX-generated A5 HTML reports.
//! Produces 100% pixel-identical A5 PDFs directly from the React JSX + CSS output
//! with zero browser bundling overhead (uses pre-installed Microsoft Edge on Windows 10/11
//! and Chrome/Brave/Edge on macOS & Linux).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

fn strip_win_unc(p: &Path) -> String {
    let s = p.to_string_lossy().to_string();
    s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
}

/// Converts a local file path to a valid `file://` URL across Windows, macOS, and Linux.
fn path_to_file_url(p: &Path) -> String {
    let clean = strip_win_unc(p).replace('\\', "/");
    let mut encoded = String::with_capacity(clean.len() + 16);
    for b in clean.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' | b':' => {
                encoded.push(b as char);
            }
            _ => encoded.push_str(&format!("%{:02X}", b)),
        }
    }
    if encoded.starts_with('/') {
        format!("file://{encoded}")
    } else {
        format!("file:///{encoded}")
    }
}

/// Auto-detects an installed Chromium-based browser for headless `--print-to-pdf`.
pub fn find_chromium_browser() -> Option<PathBuf> {
    if let Ok(custom) = std::env::var("SPINS_PDF_BROWSER") {
        let p = PathBuf::from(custom.trim());
        if p.is_file() {
            return Some(p);
        }
    }

    #[cfg(target_os = "windows")]
    {
        let mut candidates: Vec<PathBuf> = Vec::new();
        for env_key in ["PROGRAMFILES(X86)", "PROGRAMFILES", "LOCALAPPDATA"] {
            if let Ok(base) = std::env::var(env_key) {
                let root = PathBuf::from(base);
                candidates.push(root.join(r"Microsoft\Edge\Application\msedge.exe"));
                candidates.push(root.join(r"Google\Chrome\Application\chrome.exe"));
                candidates.push(root.join(r"BraveSoftware\Brave-Browser\Application\brave.exe"));
            }
        }
        for c in candidates {
            if c.is_file() {
                return Some(c);
            }
        }
        None
    }

    #[cfg(target_os = "macos")]
    {
        let candidates = [
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
            "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
            "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
            "/Applications/Chromium.app/Contents/MacOS/Chromium",
        ];
        for c in candidates {
            let p = PathBuf::from(c);
            if p.is_file() {
                return Some(p);
            }
        }
        None
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let candidates = [
            "/usr/bin/google-chrome",
            "/usr/bin/google-chrome-stable",
            "/usr/bin/chromium",
            "/usr/bin/chromium-browser",
            "/usr/bin/microsoft-edge",
            "/usr/bin/brave-browser",
        ];
        for c in candidates {
            let p = PathBuf::from(c);
            if p.is_file() {
                return Some(p);
            }
        }
        None
    }
}

/// Counts exact PDF page objects in a generated PDF byte buffer (`/Type /Page` excluding `/Pages`).
pub fn count_pdf_pages(pdf_bytes: &[u8]) -> usize {
    let needle = b"/Type";
    let mut count = 0usize;
    let mut i = 0usize;
    let len = pdf_bytes.len();
    while i + needle.len() < len {
        if &pdf_bytes[i..i + needle.len()] == needle {
            let mut j = i + needle.len();
            while j < len && pdf_bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if j + 5 <= len && &pdf_bytes[j..j + 5] == b"/Page" {
                let next_b = pdf_bytes.get(j + 5).copied().unwrap_or(b' ');
                // Exclude `/Pages`
                if next_b != b's' && !next_b.is_ascii_alphanumeric() {
                    count += 1;
                }
            }
            i = j;
        } else {
            i += 1;
        }
    }
    count
}

struct TempCleanup {
    dir: PathBuf,
}

impl Drop for TempCleanup {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn run_chromium_print(
    browser: &Path,
    headless_flag: &str,
    profile_dir: &Path,
    html_url: &str,
    out_pdf: &Path,
) -> Result<bool, String> {
    let pdf_arg = format!("--print-to-pdf={}", strip_win_unc(out_pdf));
    let profile_arg = format!("--user-data-dir={}", strip_win_unc(profile_dir));

    let mut cmd = Command::new(browser);
    cmd.arg(headless_flag)
        .arg("--disable-gpu")
        .arg("--no-first-run")
        .arg("--no-default-browser-check")
        .arg("--disable-extensions")
        .arg("--disable-background-networking")
        .arg("--allow-file-access-from-files")
        .arg("--no-pdf-header-footer")
        .arg("--print-to-pdf-no-header")
        .arg(&profile_arg)
        .arg(&pdf_arg)
        .arg(html_url);

    #[cfg(target_os = "windows")]
    {
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let output = cmd
        .output()
        .map_err(|e| format!("Failed launching browser '{}': {e}", browser.display()))?;

    if out_pdf.is_file() {
        if let Ok(meta) = fs::metadata(out_pdf) {
            if meta.len() > 1000 {
                return Ok(true);
            }
        }
    }

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "Browser PDF render failed ({}): {}",
            output.status,
            stderr.chars().take(240).collect::<String>()
        ));
    }
    Ok(false)
}

/// Renders a self-contained JSX-generated A5 HTML string to an exact 148x210mm PDF file.
/// Returns the exact number of PDF pages generated.
pub fn render_html_to_pdf_file(html: &str, out_pdf_path: &Path) -> Result<usize, String> {
    let browser = find_chromium_browser().ok_or_else(|| {
        "No Chromium-based browser (Microsoft Edge, Google Chrome, or Brave) found for PDF export. Please install Chrome/Edge/Brave or use Open HTML -> Print."
            .to_string()
    })?;

    if let Some(parent) = out_pdf_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating PDF directory '{}': {e}", parent.display()))?;
    }

    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let work_dir = std::env::temp_dir().join(format!(
        "spins_jsx_pdf_{}_{}_{}",
        std::process::id(),
        ts,
        seq
    ));
    let profile_dir = work_dir.join("profile");
    fs::create_dir_all(&profile_dir)
        .map_err(|e| format!("Failed creating temp PDF workspace: {e}"))?;
    let _cleanup = TempCleanup {
        dir: work_dir.clone(),
    };

    let html_file = work_dir.join("report.html");
    fs::write(&html_file, html)
        .map_err(|e| format!("Failed writing temp report HTML: {e}"))?;

    let abs_out = if out_pdf_path.is_absolute() {
        out_pdf_path.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(out_pdf_path)
    };
    let _ = fs::remove_file(&abs_out);

    let url = path_to_file_url(&html_file);

    // Prefer modern `--headless=new`; fallback to legacy `--headless` for older Edge/Chrome
    let ok = match run_chromium_print(&browser, "--headless=new", &profile_dir, &url, &abs_out) {
        Ok(true) => true,
        _ => {
            let profile_fallback = work_dir.join("profile_legacy");
            let _ = fs::create_dir_all(&profile_fallback);
            run_chromium_print(&browser, "--headless", &profile_fallback, &url, &abs_out)?
        }
    };

    if !ok {
        return Err(format!(
            "Headless browser did not produce PDF output at '{}'",
            abs_out.display()
        ));
    }

    let bytes = fs::read(&abs_out)
        .map_err(|e| format!("Failed reading generated PDF '{}': {e}", abs_out.display()))?;
    if !bytes.starts_with(b"%PDF-") {
        return Err("Generated output is not a valid PDF file".to_string());
    }
    Ok(count_pdf_pages(&bytes))
}
