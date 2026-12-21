//! End-to-end Rust core verification (A5 3-Paper Only) against the real 26 SpInS Excel workbooks (472 students).

use spins_report_studio_lib::core::database::SpinsDatabase;
use spins_report_studio_lib::core::excel_parser::parse_workbook;
use spins_report_studio_lib::models::{ResolvedReportOptions, SchoolLevel};
use spins_report_studio_lib::renderers::pdf_typst::render_students_a5_pdf_bytes;
use spins_report_studio_lib::services::sync_manager::SyncManager;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;
use tempfile::tempdir;

#[test]
fn verify_full_rust_a5_only_core_and_typst_pdf() {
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

    let managed_root = out_dir.join("Consolidation");
    let snap0 = mgr.get_state_snapshot();
    assert_eq!(snap0.source_folders.len(), 3);
    for sf in &snap0.source_folders {
        assert!(Path::new(&sf.folder_path).starts_with(&managed_root));
    }
    println!("[PASS] Uploaded Consolidation folders copied into <OutputDir>/Consolidation/");

    // 2. Initial full sync (A5 ONLY — no A4 Reports/ folder created!)
    let t0 = Instant::now();
    let snap1 = mgr.sync_all("test-init", false, Some(false));
    println!(
        "Rust A5-only initial sync ({:.2}s): {} classes, {} students, inferredSchoolDays={:?}",
        t0.elapsed().as_secs_f64(),
        snap1.audit_totals.total_classes,
        snap1.audit_totals.total_students,
        snap1.inferred_school_days
    );
    assert_eq!(snap1.audit_totals.total_classes, 26);
    assert_eq!(snap1.audit_totals.total_students, 472);
    assert_eq!(snap1.inferred_school_days, Some(98));
    assert!(
        !out_dir.join("Reports").exists(),
        "A4 Reports/ directory must NOT exist in A5-only edition"
    );
    assert!(out_dir.join("Reports_A5").exists(), "Reports_A5/ must exist");
    assert_eq!(snap1.sync_runs[0].status, "OK");

    // 3. Verify Grade 10P A5 Empty-Data Guard & design rules
    let g10p = snap1
        .classes
        .iter()
        .find(|c| c.grade_code == "10P")
        .expect("Grade 10P");
    let g10_s1_html = fs::read_to_string(&g10p.students[0].html_path).expect("read 10P a5 html");
    assert!(g10_s1_html.contains("Achievement Record"));
    assert!(g10_s1_html.contains("Monotype Corsiva"));
    assert!(!g10_s1_html.contains("a5-wm"));
    assert!(!g10_s1_html.contains("a5-sig-name"));
    assert!(!g10_s1_html.contains("PROMOTION GRANTED"));
    assert!(!g10p.bundle_pdf_exists, "bundlePdfExists must be false before PDF export");
    println!("[PASS] Grade 10P A5 Empty-Data Guard & A5-only structure verified");

    // 4. Verify Grade 7P attendance sentence
    let g7p = snap1
        .classes
        .iter()
        .find(|c| c.grade_code == "7P")
        .expect("Grade 7P");
    let g7_html = fs::read_to_string(&g7p.bundle_html_path).expect("read 7P bundle");
    assert!(g7_html.contains("88 days present out of 98 school days"));
    println!("[PASS] Grade 7P A5 attendance sentence verified");

    // 5. Report Period, Issue Date, Total School Days & Auto Next Class Promotion
    let snap_meta = mgr.save_report_meta("June 2026", "20 June 2026", "98");
    assert_eq!(snap_meta.report_meta.report_period, "June 2026");
    let snap_promo = mgr.save_grade_promotion("7P", true, None);
    let g7_after = snap_promo
        .classes
        .iter()
        .find(|c| c.grade_code == "7P")
        .unwrap();
    assert!(g7_after.promotion_enabled);
    assert_eq!(g7_after.promotion_text, "PROMOTION GRANTED TO GRADE 8");
    let g7_html_after = fs::read_to_string(&g7_after.bundle_html_path).unwrap();
    assert!(g7_html_after.contains("( June 2026 )"));
    assert!(g7_html_after.contains("20 June 2026"));
    assert!(g7_html_after.contains("PROMOTION GRANTED TO GRADE 8"));
    assert!(
        !g7_html_after.contains("Co-Curricular &amp; Development Record"),
        "Paper 2 must NOT render Co-Curricular & Development Record fallback"
    );
    println!("[PASS] Report Period, Issue Date & Grade 7P auto Next Class verified");

    // 6. All ON / All OFF promotions
    let snap_all_on = mgr.save_all_promotions(true);
    assert!(snap_all_on.classes.iter().all(|c| c.promotion_enabled));
    let snap_all_off = mgr.save_all_promotions(false);
    assert!(snap_all_off.classes.iter().all(|c| !c.promotion_enabled));
    println!("[PASS] All ON / All OFF auto Next Class promotions verified");

    // 7. Native offline Rust Typst A5 PDF Export (Single Student, Class Bundle, and ALL 26 Classes)
    let t_pdf = Instant::now();
    let g7_wb = parse_workbook(Path::new(&g7p.source_file_path), None).expect("parse 7P");
    let test_opts = ResolvedReportOptions {
        report_period: "June 2026".into(),
        issue_date: "20 June 2026".into(),
        total_school_days: Some(98),
        promotion_enabled: true,
        promotion_text: "PROMOTION GRANTED TO GRADE 8".into(),
    };
    let (a5_bytes, a5_pages) =
        render_students_a5_pdf_bytes(&[g7_wb.students[0].clone()], &test_opts)
            .expect("render A5 PDF via Typst");
    assert!(a5_bytes.starts_with(b"%PDF-"));
    assert!(a5_bytes.len() > 15_000);
    assert_eq!(a5_pages, 3, "Student A5 PDF must have exact 3 pages");

    // Path-independent export_target_a5_pdf (used by Print & PDF buttons!)
    let (stu_pdf_path, snap_after_stu) = mgr
        .export_target_a5_pdf("7P", Some(1))
        .expect("export student 1 A5 PDF");
    assert!(stu_pdf_path.is_file());
    let g7_stu = snap_after_stu
        .classes
        .iter()
        .find(|c| c.grade_code == "7P")
        .unwrap();
    assert!(g7_stu.students[0].pdf_exists, "student.pdfExists must flip to true");

    let (bundle_pdf_path, snap_after_cls) = mgr
        .export_target_a5_pdf("7P", None)
        .expect("export class 7P A5 PDF bundle");
    assert!(bundle_pdf_path.is_file());
    let g7_cls = snap_after_cls
        .classes
        .iter()
        .find(|c| c.grade_code == "7P")
        .unwrap();
    assert!(g7_cls.bundle_pdf_exists, "bundlePdfExists must flip to true");

    let (all_pdf_count, _) = mgr
        .export_all_class_pdfs()
        .expect("export all 26 class A5 PDFs");
    assert_eq!(all_pdf_count, 26);
    println!(
        "[PASS] Native Typst A5 PDF Engine verified: single A5={} pages ({} KB), path-independent student & class Print/PDF, ALL 26 class A5 PDFs (1,416 pages) generated in {:.2}s!",
        a5_pages,
        a5_bytes.len() / 1024,
        t_pdf.elapsed().as_secs_f64()
    );

    // 8. Ordered Print All Classes (Lower level: 6 classes merged in order into 1 A5 PDF)
    let (lower_all_pdf, lower_cls_cnt, lower_pages, _) = mgr
        .export_all_classes_ordered_pdf(Some(SchoolLevel::Lower))
        .expect("export ordered Print-All PDF for Lower");
    assert!(lower_all_pdf.is_file());
    assert_eq!(lower_cls_cnt, 6, "Lower has 6 classes");
    assert!(lower_pages >= 100 && lower_pages % 3 == 0, "Expected exact multiple of 3 A5 pages");
    println!(
        "[PASS] Ordered Print All Classes verified (Lower: {} classes -> {} A5 pages in 1 PDF)",
        lower_cls_cnt, lower_pages
    );

    // 9. Academic Year Manager (+ Add Year) & Dual SQLite Archives (Half Yearly + Semester 2)
    let snap_add_yr = mgr.add_academic_year("2027 - 2028");
    assert!(snap_add_yr.academic_years.contains(&"2027 - 2028".to_string()));
    assert!(snap_add_yr.academic_years.contains(&"2026 - 2027".to_string()));

    let (arch_half, snap_arch1) = mgr
        .save_archive("2026 - 2027", "half_yearly", false)
        .expect("save Half Yearly archive");
    assert!(Path::new(&arch_half.db_path).is_file());
    assert_eq!(arch_half.total_classes, 26);
    assert_eq!(arch_half.total_students, 472);
    assert_eq!(snap_arch1.archives.len(), 1);

    let (arch_sem2, snap_arch2) = mgr
        .save_archive("2026 - 2027", "semester_2", false)
        .expect("save Semester 2 archive");
    assert!(Path::new(&arch_sem2.db_path).is_file());
    assert_ne!(
        arch_half.db_path, arch_sem2.db_path,
        "Half Yearly & Semester 2 must be 2 separate SQLite DBs"
    );
    assert_eq!(snap_arch2.archives.len(), 2);

    let inspected = mgr
        .inspect_archive(&arch_half.db_path)
        .expect("inspect Half Yearly DB");
    assert_eq!(inspected.classes.len(), 26);
    assert_eq!(
        inspected.classes.iter().map(|c| c.student_count).sum::<usize>(),
        472
    );
    println!(
        "[PASS] Academic Year Manager (+ 2027-2028) & Dual SQLite Archives verified (2026-2027 Half Yearly + Semester 2)"
    );

    // 10. Incremental SQLite sync
    let snap_inc = mgr.sync_all("test-inc", false, Some(false));
    assert_eq!(snap_inc.sync_runs[0].files_updated, 0);
    println!("[PASS] Incremental SQLite sync verified");

    // 11. Native Rust A5 ZIP export
    let zip_path = mgr
        .export_class_zip(&g7p.level_slug, &g7p.grade_slug)
        .expect("export class zip");
    assert!(fs::metadata(&zip_path).unwrap().len() > 100_000);
    println!("[PASS] Native Rust A5 ZIP export verified");

    // 12. Lock warning (~$) detection
    let lock_file = Path::new(&g7p.source_file_path)
        .parent()
        .unwrap()
        .join(format!("~${}", g7p.file_name));
    fs::write(&lock_file, b"lock").unwrap();
    assert!(mgr
        .get_state_snapshot()
        .open_excel_files
        .contains(&g7p.file_name));
    let _ = fs::remove_file(&lock_file);
    println!("[PASS] Excel lock warning (~$) detection verified");

    // 13. Delete Class keeps external Excel safe
    let orig_external = lower_src.join(&g7p.file_name);
    let snap_del = mgr.delete_class("7P", true).expect("delete class 7P");
    assert_eq!(snap_del.audit_totals.total_classes, 25);
    assert!(!Path::new(&g7p.source_file_path).exists());
    assert!(orig_external.exists());
    println!("[PASS] Delete Class removes managed copy & preserves external backup");

    // 14. Reset Data + Restore Directly from Saved Archive (Consolidation/ + SQLite stays in Archives/)
    let snap_r1 = mgr.reset_data("output_only");
    assert_eq!(snap_r1.audit_totals.total_classes, 0);
    assert_eq!(snap_r1.source_folders.len(), 3);
    let snap_r2 = mgr.reset_data("full");
    assert_eq!(snap_r2.source_folders.len(), 0);
    assert!(orig_external.exists());

    let (restored_files, snap_restored) = mgr
        .restore_archive(&arch_half.folder_path)
        .expect("restore directly from saved Half Yearly archive");
    assert_eq!(restored_files, 26);
    assert_eq!(snap_restored.audit_totals.total_classes, 26);
    assert_eq!(snap_restored.audit_totals.total_students, 472);
    assert_eq!(snap_restored.archives.len(), 2);
    println!(
        "[PASS] Reset Data + Direct Restore from Archive verified ({restored_files} Excel files restored -> 26 classes, 472 students)"
    );

    // 15. Delete Archive & Remove Empty Academic Year
    let snap_del_arch = mgr
        .delete_archive(&arch_sem2.folder_path)
        .expect("delete sem2 archive");
    assert_eq!(snap_del_arch.archives.len(), 1);
    let snap_rem_yr = mgr.remove_academic_year("2027 - 2028");
    assert!(!snap_rem_yr.academic_years.contains(&"2027 - 2028".to_string()));
    println!("[PASS] Delete Archive & Remove Academic Year verified");
    println!("\nALL RUST A5-ONLY + PER-CLASS EXPORT + ARCHIVE YEAR TESTS PASSED!");
}

#[test]
fn verify_every_class_exact_3_pages_a5() {
    let project_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();

    let folders = [
        project_root.join("Primary Consolidation"),
        project_root.join("Lower Consolidation"),
        project_root.join("Higher Consolidation"),
    ];
    let opts = ResolvedReportOptions {
        report_period: "December 2026".into(),
        issue_date: "18 December 2026".into(),
        total_school_days: Some(98),
        promotion_enabled: true,
        promotion_text: "PROMOTION GRANTED TO GRADE 12".into(),
    };

    let mut checked_classes = 0usize;
    let mut max_subjects = 0usize;
    let mut overflow_classes: Vec<String> = Vec::new();

    for folder in &folders {
        for entry in fs::read_dir(folder).expect("read consolidation dir").flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("~$") || !name.to_lowercase().ends_with(".xlsx") {
                continue;
            }
            let wb = parse_workbook(&path, None).expect("parse workbook");
            if let Some(stu) = wb.students.first() {
                checked_classes += 1;
                let subj_len = stu.subjects.len();
                if subj_len > max_subjects {
                    max_subjects = subj_len;
                }
                let (_, pages) = render_students_a5_pdf_bytes(&[stu.clone()], &opts)
                    .expect("render A5 PDF");
                println!(
                    "  Class {:<12} | subjects={:<2} | extra={:<2} | acts={:<2} | pages={}",
                    wb.grade_code,
                    subj_len,
                    stu.extracurriculars.len(),
                    stu.activities.len(),
                    pages
                );
                if pages != 3 {
                    overflow_classes.push(format!("{} (subjects={}, pages={})", wb.grade_code, subj_len, pages));
                }
            }
        }
    }

    assert_eq!(checked_classes, 26, "Expected all 26 classes checked");
    assert!(
        overflow_classes.is_empty(),
        "A5 overflow detected! Classes with != 3 pages: {:?}",
        overflow_classes
    );
    println!("[PASS] All {checked_classes} classes (up to {max_subjects} subjects, with Promotion ON) fit in EXACT 3 A5 pages!");
}
