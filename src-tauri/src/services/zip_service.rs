//! Class folder A5 ZIP archive export service powered by the native Rust `zip` crate.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

pub fn create_class_zip_archive(
    output_dir: &Path,
    level_slug: &str,
    grade_slug: &str,
) -> Result<PathBuf, String> {
    let class_html_dir = output_dir.join("Reports_A5").join(level_slug).join(grade_slug);
    let class_pdf_dir = output_dir.join("PDF_A5").join(level_slug).join(grade_slug);
    let class_bundle_pdf = output_dir
        .join("PDF_A5")
        .join(level_slug)
        .join(format!("{grade_slug}_ALL_A5.pdf"));

    if !class_html_dir.exists() {
        return Err(format!(
            "Class report folder not found: {}",
            class_html_dir.display()
        ));
    }

    let zip_dir = output_dir.join("Exports");
    fs::create_dir_all(&zip_dir).map_err(|e| format!("Failed creating Exports dir: {e}"))?;
    let zip_path = zip_dir.join(format!("{level_slug}_{grade_slug}_A5.zip"));

    let file = File::create(&zip_path)
        .map_err(|e| format!("Failed creating ZIP '{}': {e}", zip_path.display()))?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    add_dir_to_zip(&mut zip, &class_html_dir, &format!("{grade_slug}/HTML"), options)?;
    if class_pdf_dir.exists() {
        add_dir_to_zip(&mut zip, &class_pdf_dir, &format!("{grade_slug}/PDF"), options)?;
    }
    if class_bundle_pdf.is_file() {
        if let Some(fname) = class_bundle_pdf.file_name() {
            let entry = format!("{grade_slug}/{}", fname.to_string_lossy());
            add_file_to_zip(&mut zip, &class_bundle_pdf, &entry, options)?;
        }
    }

    zip.finish()
        .map_err(|e| format!("Failed finalizing ZIP archive: {e}"))?;
    Ok(zip_path)
}

fn add_dir_to_zip(
    zip: &mut ZipWriter<File>,
    dir: &Path,
    prefix: &str,
    options: SimpleFileOptions,
) -> Result<(), String> {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| format!("Failed reading '{}': {e}", dir.display()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();
    entries.sort();

    for path in entries {
        if let Some(name) = path.file_name() {
            let entry_name = format!("{prefix}/{}", name.to_string_lossy());
            add_file_to_zip(zip, &path, &entry_name, options)?;
        }
    }
    Ok(())
}

fn add_file_to_zip(
    zip: &mut ZipWriter<File>,
    file_path: &Path,
    entry_name: &str,
    options: SimpleFileOptions,
) -> Result<(), String> {
    zip.start_file(entry_name, options)
        .map_err(|e| format!("Failed starting zip entry '{entry_name}': {e}"))?;
    let mut f = File::open(file_path)
        .map_err(|e| format!("Failed opening '{}': {e}", file_path.display()))?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf)
        .map_err(|e| format!("Failed reading '{}': {e}", file_path.display()))?;
    zip.write_all(&buf)
        .map_err(|e| format!("Failed writing zip entry '{entry_name}': {e}"))?;
    Ok(())
}
