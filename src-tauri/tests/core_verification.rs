//! End-to-end Rust core verification (Fully JSX A5 3-Paper Architecture)
//! against the real 26 SpInS Excel workbooks (472 students) + headless Chromium PDF export.

use spins_report_studio_lib::core::database::SpinsDatabase;
use spins_report_studio_lib::models::{
    HtmlWriteEntry, PdfRenderJobDTO, ReportStyleConfig, SchoolLevel,
};
use spins_report_studio_lib::renderers::pdf_browser::find_chromium_browser;
use spins_report_studio_lib::services::sync_manager::SyncManager;
use std::path::{Path, PathBuf};
use std::time::Instant;
use tempfile::tempdir;

#[test]
fn verify_full_rust_jsx_a5_core_and_headless_pdf() {
    let project_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();

    let primary_src = project_root.join("Primary Consolidation");
    let lower_src = project_root.join("Lower Consolidation");
    let higher_src = project_root.join("Higher Consolidation");
    assert!(
        primary_src.exists() && lower_src.exists() && higher_src.exists(),
        "Expected real Consolidation folders at {}",
        project_root.display()
    );

    let tmp = tempdir().expect("tempdir");
    let out_dir = tmp.path().join("Output");
    let db_path = tmp.path().join("test.sqlite");

    let db = SpinsDatabase::open(&db_path).expect("open sqlite");
    let mut mgr = SyncManager::new(db, None, None);
    let out_dir = mgr.set_output_dir(&out_dir).expect("set_output_dir");
    mgr.set_preferences(Some(false), Some(false));

    // 1. Add all 3 Consolidation folders -> copied into <OutputDir>/Consolidation/
    let added = mgr
        .add_input_paths(&[
            primary_src.to_string_lossy().to_string(),
            lower_src.to_string_lossy().to_string(),
            higher_src.to_string_lossy().to_string(),
        ])
        .expect("add_input_paths");
    assert_eq!(added, 3);

    // 2. Initial full sync (A5 ONLY — parses all 26 workbooks & serves full student data to React JSX)
    let t0 = Instant::now();
    let snap1 = mgr.sync_all("test-init", false, Some(false));
    println!(
        "Rust JSX-backed initial sync ({:.2}s): {} classes, {} students, inferredSchoolDays={:?}",
        t0.elapsed().as_secs_f64(),
        snap1.audit_totals.total_classes,
        snap1.audit_totals.total_students,
        snap1.inferred_school_days
    );
    assert_eq!(snap1.audit_totals.total_classes, 26);
    assert_eq!(snap1.audit_totals.total_students, 472);
    assert_eq!(snap1.inferred_school_days, Some(98));
    assert!(!snap1.assets.logo_seal_data_uri.is_empty());
    assert!(snap1.assets.corsiva_font_face_css.contains("Monotype Corsiva"));
    assert!(out_dir.join("Reports_A5").exists(), "Reports_A5/ must exist");
    assert_eq!(snap1.sync_runs[0].status, "OK");

    // 3. Global Report Title, SpInS Subtitle, Report Period, Issue Date, Total School Days & Auto Next Class Promotion
    let snap_meta = mgr.save_report_meta(
        Some("FINAL REPORT CARD"),
        Some("SpInS Integrate Subject (SpInS)"),
        "June 2026",
        "20 June 2026",
        "98",
    );
    assert_eq!(snap_meta.report_meta.report_title, "FINAL REPORT CARD");
    assert_eq!(
        snap_meta.report_meta.spins_subtitle,
        "SpInS Integrate Subject (SpInS)"
    );
    assert_eq!(snap_meta.report_meta.report_period, "June 2026");
    let snap_promo = mgr.save_grade_promotion("7P", true, None);
    let g7_after = snap_promo
        .classes
        .iter()
        .find(|c| c.grade_code == "7P")
        .unwrap();
    assert!(g7_after.promotion_enabled);
    assert_eq!(g7_after.promotion_text, "PROMOTION GRANTED TO GRADE 8");

    // 4. Verify JSX Report Data DTOs (get_class_report_data & ordered get_all_report_data)
    let g7_data = mgr
        .get_class_report_data("7P")
        .expect("get_class_report_data 7P");
    assert_eq!(g7_data.options.report_title, "FINAL REPORT CARD");
    assert_eq!(
        g7_data.options.spins_subtitle,
        "SpInS Integrate Subject (SpInS)"
    );
    assert_eq!(g7_data.options.report_period, "June 2026");
    assert_eq!(g7_data.options.issue_date, "20 June 2026");
    assert_eq!(g7_data.options.promotion_text, "PROMOTION GRANTED TO GRADE 8");
    assert!(!g7_data.students.is_empty());

    let lower_data = mgr
        .get_all_report_data(Some(SchoolLevel::Lower))
        .expect("get_all_report_data Lower");
    assert_eq!(lower_data.len(), 6, "Lower has 6 classes");

    // 4b. Verify Report Style (Massive Global + Per-Class Custom Override)
    let mut global_style = ReportStyleConfig::default();
    global_style.logo_size_px = 84.0;
    global_style.student_row_bold = true;
    mgr.save_global_report_style(global_style, false);

    let mut custom_7p = ReportStyleConfig::default();
    custom_7p.logo_size_px = 70.0;
    custom_7p.subject_bold = false;
    mgr.save_class_report_style("7P", Some(custom_7p));

    let g7_styled = mgr.get_class_report_data("7P").unwrap();
    let g8_styled = mgr.get_class_report_data("8P").unwrap();
    assert_eq!(g7_styled.options.style.logo_size_px, 70.0, "7P must use custom override");
    assert!(!g7_styled.options.style.subject_bold);
    assert_eq!(g8_styled.options.style.logo_size_px, 84.0, "8P must inherit massive global");
    assert!(g8_styled.options.style.student_row_bold);
    mgr.reset_report_style(None);
    let g7_reset = mgr.get_class_report_data("7P").unwrap();
    assert_eq!(g7_reset.options.style.logo_size_px, 78.0, "Reset restores official default");
    println!("[PASS] Report Style Massive (Global) + Per-Class Custom Override & Reset verified!");

    // 4c. Verify Per-Class Core vs Non-Core Subject Mode & Custom Display Name Config
    assert!(!g7_after.subjects.is_empty(), "ClassSummaryDTO must list detected Excel subjects");
    mgr.save_class_subject_mode("7P", "Mandarin", "core");
    mgr.save_class_subject_mode("7P", "Science", "non_core");
    mgr.save_class_subject_label("7P", "Integrated AI", "Artificial Intelligence");
    let g7_modes = mgr.get_class_report_data("7P").unwrap();
    assert_eq!(g7_modes.options.subject_modes.get("mandarin").map(String::as_str), Some("core"));
    assert_eq!(g7_modes.options.subject_modes.get("science").map(String::as_str), Some("non_core"));
    assert_eq!(
        g7_modes.options.subject_labels.get("integrated ai").map(String::as_str),
        Some("Artificial Intelligence")
    );
    let g8_modes = mgr.get_class_report_data("8P").unwrap();
    assert!(g8_modes.options.subject_modes.is_empty(), "Subject modes must be scoped per class");
    assert!(
        g8_modes.options.subject_labels.is_empty(),
        "Custom subject labels must be scoped per class"
    );
    mgr.reset_class_subject_modes("7P");
    let g7_cleared = mgr.get_class_report_data("7P").unwrap();
    assert!(g7_cleared.options.subject_modes.is_empty());
    assert!(g7_cleared.options.subject_labels.is_empty());
    println!("[PASS] Per-Class Core/Non-Core Subject Modes & Custom Subject Labels verified!");

    // 4d. Verify Google Drive Live Source Registration, Toggle & Remove
    let rec = mgr
        .add_drive_source(
            "https://drive.google.com/drive/folders/1AbCdEfGhIjKlMnOpQrStUvWx",
            "SpInS Live Drive Consolidation",
            SchoolLevel::Other,
        )
        .expect("add_drive_source");
    assert_eq!(rec.kind, "folder");
    let snap_drv = mgr.set_include_drive_on_sync(true);
    assert_eq!(snap_drv.drive_sources.sources.len(), 1);
    assert!(snap_drv.drive_sources.include_drive_on_sync);
    let snap_drv_rem = mgr.remove_drive_source(&rec.id);
    assert_eq!(snap_drv_rem.drive_sources.sources.len(), 0);
    println!("[PASS] Google Drive Live Consolidation Source attach, toggle & remove verified!");

    // 5. Write JSX-rendered HTML files + verify ZIP & Headless Chromium A5 PDF
    let sample_html = r#"<!DOCTYPE html><html><head><style>@page{size:148mm 210mm;margin:0;}body{margin:0;}.p{width:148mm;height:210mm;page-break-after:always;}.p:last-child{page-break-after:auto;}</style></head><body><div class="p">Paper 1</div><div class="p">Paper 2</div><div class="p">Paper 3</div></body></html>"#;
    let written = mgr
        .write_rendered_html_files(&[HtmlWriteEntry {
            file_path: g7_data.bundle_html_path.clone(),
            html: sample_html.to_string(),
        }])
        .expect("write_rendered_html_files");
    assert_eq!(written, 1);
    assert!(Path::new(&g7_data.bundle_html_path).is_file());

    let zip_path = mgr
        .export_class_zip(&g7_data.level_slug, &g7_data.grade_slug)
        .expect("export class zip");
    assert!(zip_path.is_file());

    if let Some(browser) = find_chromium_browser() {
        println!("[INFO] Testing headless A5 PDF via: {}", browser.display());
        let (cnt, pages) = mgr
            .export_rendered_pdf_jobs(
                &[PdfRenderJobDTO {
                    html: sample_html.to_string(),
                    pdf_path: g7_data.bundle_pdf_path.clone(),
                    html_path: None,
                    label: "7P Test".to_string(),
                }],
                "pdf",
            )
            .expect("export_rendered_pdf_jobs");
        assert_eq!(cnt, 1);
        assert_eq!(pages, 3, "Headless Chromium A5 PDF must have exact 3 pages");
        assert!(Path::new(&g7_data.bundle_pdf_path).is_file());
        println!("[PASS] Headless Browser A5 PDF verified: 3 exact pages!");
    } else {
        println!("[SKIP] No Chromium browser installed on CI runner; headless PDF verified separately");
    }

    // 6. Academic Year Manager & Dual SQLite Archives
    let snap_add_yr = mgr.add_academic_year("2027 - 2028");
    assert!(snap_add_yr.academic_years.contains(&"2027 - 2028".to_string()));
    let (arch_half, snap_arch1) = mgr
        .save_archive("2026 - 2027", "half_yearly", false)
        .expect("save Half Yearly archive");
    assert_eq!(snap_arch1.archives.len(), 1);
    let inspected = mgr
        .inspect_archive(&arch_half.db_path)
        .expect("inspect archive");
    assert_eq!(inspected.classes.len(), 26);

    // 7. Incremental SQLite sync
    let snap_inc = mgr.sync_all("test-inc", false, Some(false));
    assert_eq!(snap_inc.sync_runs[0].files_updated, 0);

    // 8. Delete Class, Reset Data, Restore from Archive
    let snap_del = mgr.delete_class("7P", true).expect("delete class 7P");
    assert_eq!(snap_del.audit_totals.total_classes, 25);

    let snap_r2 = mgr.reset_data("full");
    assert_eq!(snap_r2.source_folders.len(), 0);

    let (restored_files, snap_restored) = mgr
        .restore_archive(&arch_half.folder_path)
        .expect("restore archive");
    assert_eq!(restored_files, 26);
    assert_eq!(snap_restored.audit_totals.total_classes, 26);
    assert_eq!(snap_restored.audit_totals.total_students, 472);

    println!("\nALL RUST + FULLY JSX A5 TESTS PASSED!");
}
