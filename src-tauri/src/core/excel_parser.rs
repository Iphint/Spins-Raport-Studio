//! Calamine Consolidation Workbook Parser (100% Empty-Data Guard compliant).
//! Reads visible sheets, cached values, AND Excel formulas to match desktop_app/ 1:1.

use crate::formatters::{
    clean_subject_label, clean_text_or_empty, compute_grade, detect_level_from_filename,
    detect_level_from_folder, format_attendance, format_mark, idx_to_col, is_empty_value,
    normalize_ws,
};
use crate::models::{
    AuditIssue, ClassWorkbookData, NamedGradeItem, SchoolLevel, Severity, StudentRecord,
    SubjectEntry,
};
use calamine::{open_workbook, Data, Range, Reader, SheetVisible, Xlsx};
use regex::Regex;
use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;

struct CommentEntry {
    row: usize,
    comment: String,
    punctuality: String,
    conduct: String,
    neatness: String,
}

struct CommentSheetData {
    school_name: String,
    academic_year: String,
    report_title: String,
    map: HashMap<String, CommentEntry>,
}

fn data_to_option_string(d: Option<&Data>) -> Option<String> {
    let cell = d?;
    match cell {
        Data::Empty | Data::Error(_) => None,
        Data::String(s) => Some(s.clone()),
        Data::Int(i) => Some(i.to_string()),
        Data::Float(f) => {
            if f.is_finite() {
                if (*f - f.round()).abs() < 1e-12 && f.abs() < 1e15 {
                    Some(format!("{}", f.round() as i64))
                } else {
                    Some(format!("{f}"))
                }
            } else {
                None
            }
        }
        Data::Bool(b) => Some(if *b { "true" } else { "false" }.to_string()),
        Data::DateTime(dt) => Some(format!("{dt}")),
        Data::DateTimeIso(s) | Data::DurationIso(s) => Some(s.clone()),
    }
}

/// 1-based row & col lookup in calamine Range<Data>
fn cell_val(range: &Range<Data>, row1: usize, col1: usize) -> Option<String> {
    if row1 == 0 || col1 == 0 {
        return None;
    }
    data_to_option_string(range.get_value(((row1 - 1) as u32, (col1 - 1) as u32)))
}

/// 1-based row & col lookup in calamine formula Range<String>
fn cell_formula(formulas: Option<&Range<String>>, row1: usize, col1: usize) -> String {
    if row1 == 0 || col1 == 0 {
        return String::new();
    }
    let Some(f_range) = formulas else {
        return String::new();
    };
    f_range
        .get_value(((row1 - 1) as u32, (col1 - 1) as u32))
        .cloned()
        .unwrap_or_default()
}

fn extract_comment_sheet(range: Option<&Range<Data>>) -> CommentSheetData {
    let mut school_name = "SpInS Interactional School".to_string();
    let mut academic_year = "Academic Year 2026 - 2027".to_string();
    let mut report_title = "Half-Yearly Academic Report".to_string();
    let mut map = HashMap::new();

    let Some(ws) = range else {
        return CommentSheetData {
            school_name,
            academic_year,
            report_title,
            map,
        };
    };

    let r1d = normalize_ws(cell_val(ws, 1, 4).as_deref());
    let r2d = normalize_ws(cell_val(ws, 2, 4).as_deref());
    let r3d = normalize_ws(cell_val(ws, 3, 4).as_deref());
    if !r1d.is_empty() {
        school_name = if r1d.to_lowercase() == "spins interactional school" {
            "SpInS Interactional School".to_string()
        } else {
            r1d
        };
    }
    if !r2d.is_empty() && r2d.to_lowercase().contains("academic year") {
        academic_year = r2d;
    }
    if !r3d.is_empty() && r3d.to_lowercase().contains("report card") {
        report_title = r3d;
    }

    let (max_row, max_col) = ws
        .end()
        .map(|(r, c)| ((r + 1) as usize, (c + 1) as usize))
        .unwrap_or((0, 0));

    let mut header_row: Option<usize> = None;
    for r in 1..=max_row.min(20) {
        let mut found = false;
        for c in 1..=max_col.min(20) {
            let txt = normalize_ws(cell_val(ws, r, c).as_deref()).to_lowercase();
            if txt == "comments" || txt == "comment" {
                found = true;
                break;
            }
        }
        if found {
            header_row = Some(r);
            break;
        }
    }

    let Some(hr) = header_row else {
        return CommentSheetData {
            school_name,
            academic_year,
            report_title,
            map,
        };
    };

    for r in (hr + 1)..=max_row.max(hr + 40) {
        let raw_name = cell_val(ws, r, 2);
        let norm_name = normalize_ws(raw_name.as_deref());
        if norm_name.is_empty() {
            continue;
        }
        map.insert(
            norm_name.to_lowercase(),
            CommentEntry {
                row: r,
                comment: clean_text_or_empty(cell_val(ws, r, 4).as_deref()),
                punctuality: clean_text_or_empty(cell_val(ws, r, 5).as_deref()),
                conduct: clean_text_or_empty(cell_val(ws, r, 6).as_deref()),
                neatness: clean_text_or_empty(cell_val(ws, r, 7).as_deref()),
            },
        );
    }

    CommentSheetData {
        school_name,
        academic_year,
        report_title,
        map,
    }
}

enum SubjectSpecKind {
    Dynamic { select_col: usize },
    Static,
}

struct SubjectSpec {
    kind: SubjectSpecKind,
    mark_col: usize,
    grade_col: usize,
    label: String,
}

struct PairSpec {
    name_col: usize,
    grade_col: usize,
    label: String,
}

pub fn parse_workbook(
    xlsx_path: &Path,
    level_hint: Option<SchoolLevel>,
) -> Result<ClassWorkbookData, String> {
    let file_name = xlsx_path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "workbook.xlsx".to_string());

    let parent_name = xlsx_path
        .parent()
        .and_then(|p| p.file_name())
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();

    let level = match level_hint {
        Some(l) if l != SchoolLevel::Other => l,
        _ => detect_level_from_folder(&parent_name)
            .unwrap_or_else(|| detect_level_from_filename(&file_name)),
    };

    let mut wb: Xlsx<_> = open_workbook(xlsx_path)
        .map_err(|e| format!("Failed to open Excel workbook '{file_name}': {e}"))?;

    let visible_names: Vec<String> = wb
        .sheets_metadata()
        .iter()
        .filter(|s| s.visible == SheetVisible::Visible)
        .map(|s| s.name.clone())
        .collect();

    if visible_names.is_empty() {
        return Err(format!("No visible worksheets found in {file_name}"));
    }

    let main_name = visible_names[0].clone();
    let comm_name = visible_names.get(1).cloned();

    let main_range = wb
        .worksheet_range(&main_name)
        .map_err(|e| format!("Failed reading sheet '{main_name}' in '{file_name}': {e}"))?;
    let main_formulas = wb.worksheet_formula(&main_name).ok();

    let comm_range = comm_name
        .as_deref()
        .and_then(|n| wb.worksheet_range(n).ok());

    let comm_data = extract_comment_sheet(comm_range.as_ref());

    static GRADE_PREFIX_RE: OnceLock<Regex> = OnceLock::new();
    let grade_prefix_re = GRADE_PREFIX_RE.get_or_init(|| Regex::new(r"(?i)^grade\s*").unwrap());

    let raw_grade_lbl = normalize_ws(cell_val(&main_range, 2, 3).as_deref());
    let grade_code = if raw_grade_lbl.to_lowercase().starts_with("grade:") {
        raw_grade_lbl
            .split_once(':')
            .map(|(_, rhs)| rhs.trim().to_string())
            .unwrap_or_default()
    } else if !raw_grade_lbl.is_empty() {
        raw_grade_lbl
    } else {
        grade_prefix_re.replace(&main_name, "").trim().to_string()
    };
    let grade_display = format!("Grade {grade_code}");

    let mut issues: Vec<AuditIssue> = Vec::new();

    let (max_row_raw, max_col_raw) = main_range
        .end()
        .map(|(r, c)| ((r + 1) as usize, (c + 1) as usize))
        .unwrap_or((60, 80));
    let max_col = max_col_raw.max(1);
    let max_row = max_row_raw.max(4);

    let mut subject_specs: Vec<SubjectSpec> = Vec::new();
    let mut spins_specs: Vec<PairSpec> = Vec::new();
    let mut extra_specs: Vec<PairSpec> = Vec::new();
    let mut act_specs: Vec<PairSpec> = Vec::new();

    let mut att_col: Option<usize> = None;
    let mut punc_col: Option<usize> = None;
    let mut cond_col: Option<usize> = None;
    let mut neat_col: Option<usize> = None;

    static EXTRA_RE: OnceLock<Regex> = OnceLock::new();
    static ACT_RE: OnceLock<Regex> = OnceLock::new();
    static GRADE_HDR_RE: OnceLock<Regex> = OnceLock::new();
    static NUM_ID_RE: OnceLock<Regex> = OnceLock::new();
    let extra_re = EXTRA_RE.get_or_init(|| Regex::new(r"(?i)^(extra|extracurricular)\s*\d+$").unwrap());
    let act_re = ACT_RE.get_or_init(|| Regex::new(r"(?i)^act\s*\d+$").unwrap());
    let grade_hdr_re = GRADE_HDR_RE.get_or_init(|| Regex::new(r"(?i)^(grade|grd|grading)").unwrap());
    let num_id_re = NUM_ID_RE.get_or_init(|| Regex::new(r"^\d+(\.0)?$").unwrap());

    let mut idx: usize = 4; // Column D
    let mut in_academic = true;

    while idx <= max_col {
        let col = idx_to_col(idx);
        let h = normalize_ws(cell_val(&main_range, 3, idx).as_deref());
        let hl = h.to_lowercase();

        // SpInS Special Programmes (Grades 3-8)
        if hl.starts_with("spins ") {
            in_academic = false;
            let next_h = normalize_ws(cell_val(&main_range, 3, idx + 1).as_deref()).to_lowercase();
            if next_h == "nilai" {
                spins_specs.push(PairSpec {
                    name_col: idx,
                    grade_col: idx + 1,
                    label: h,
                });
                idx += 2;
                continue;
            }
        }

        // Extracurricular pairs
        if extra_re.is_match(&hl) {
            in_academic = false;
            extra_specs.push(PairSpec {
                name_col: idx,
                grade_col: idx + 1,
                label: h,
            });
            idx += 2;
            continue;
        }

        // Activity pairs
        if act_re.is_match(&hl) {
            in_academic = false;
            act_specs.push(PairSpec {
                name_col: idx,
                grade_col: idx + 1,
                label: h,
            });
            idx += 2;
            continue;
        }

        // Summary columns (check shifted header bug like Grade 2P)
        if hl == "total" || hl == "%age" || hl == "rank" {
            in_academic = false;
            let f4 = cell_formula(main_formulas.as_ref(), 4, idx);
            let f4_clean = f4.trim_start_matches('=');
            if hl == "%age" && f4_clean.to_uppercase().starts_with("SUM(") {
                issues.push(AuditIssue {
                    severity: Severity::Warning,
                    code: "SHIFTED_SUMMARY_HEADER".into(),
                    level,
                    grade: grade_code.clone(),
                    file_name: file_name.clone(),
                    student: "(Class Sheet)".into(),
                    field: h,
                    cell: format!("{col}3"),
                    raw_value: f4_clean.to_string(),
                    message: format!(
                        "Column {col} is labelled '%age' but contains formula '{f4_clean}' (shifted summary headers in Excel)."
                    ),
                });
            }
            idx += 1;
            continue;
        }

        if hl.contains("attd") {
            in_academic = false;
            att_col = Some(idx);
            idx += 1;
            continue;
        }
        if hl.contains("punt") || hl.contains("punct") {
            in_academic = false;
            punc_col = Some(idx);
            idx += 1;
            continue;
        }
        if hl.contains("conduct") {
            in_academic = false;
            cond_col = Some(idx);
            idx += 1;
            continue;
        }
        if hl.contains("neat") {
            in_academic = false;
            neat_col = Some(idx);
            idx += 1;
            continue;
        }

        // Academic subjects
        if in_academic && !h.is_empty() {
            if hl.contains("select subject") {
                let mark_col = idx + 1;
                let grade_col = idx + 2;
                let gf4 = cell_formula(main_formulas.as_ref(), 4, grade_col);
                let gf4_clean = gf4.trim_start_matches('=');
                let mark_col_letter = idx_to_col(mark_col);
                let grade_col_letter = idx_to_col(grade_col);
                subject_specs.push(SubjectSpec {
                    kind: SubjectSpecKind::Dynamic { select_col: idx },
                    mark_col,
                    grade_col,
                    label: "Hindi / Mandarin".into(),
                });
                if !gf4_clean.is_empty() && !gf4_clean.contains(&format!("{mark_col_letter}4")) {
                    issues.push(AuditIssue {
                        severity: Severity::Error,
                        code: "EXCEL_FORMULA_BUG".into(),
                        level,
                        grade: grade_code.clone(),
                        file_name: file_name.clone(),
                        student: "(Class Formula)".into(),
                        field: "Hindi / Mandarin".into(),
                        cell: format!("{grade_col_letter}4"),
                        raw_value: gf4_clean.to_string(),
                        message: format!(
                            "Formula in {grade_col_letter}4 does not reference mark column {mark_col_letter}4."
                        ),
                    });
                }
                idx += 3;
                continue;
            }

            let next_h = normalize_ws(cell_val(&main_range, 3, idx + 1).as_deref());
            let nf4 = cell_formula(main_formulas.as_ref(), 4, idx + 1);
            let nf4_clean = nf4.trim_start_matches('=');
            let is_grade_col = (nf4_clean.contains("94") && nf4_clean.contains("A+"))
                || grade_hdr_re.is_match(&next_h)
                || next_h.to_lowercase() == hl;

            if is_grade_col {
                let subj_label = clean_subject_label(&h);
                let next_col_letter = idx_to_col(idx + 1);
                subject_specs.push(SubjectSpec {
                    kind: SubjectSpecKind::Static,
                    mark_col: idx,
                    grade_col: idx + 1,
                    label: subj_label.clone(),
                });
                if !nf4_clean.is_empty() && !nf4_clean.contains(&format!("{col}4")) {
                    issues.push(AuditIssue {
                        severity: Severity::Error,
                        code: "EXCEL_FORMULA_BUG".into(),
                        level,
                        grade: grade_code.clone(),
                        file_name: file_name.clone(),
                        student: "(Class Formula)".into(),
                        field: subj_label.clone(),
                        cell: format!("{next_col_letter}4"),
                        raw_value: nf4_clean.to_string(),
                        message: format!(
                            "Excel formula bug in {next_col_letter}4 ({subj_label}): references another column instead of {col}4. Grades are recomputed accurately from column {col}."
                        ),
                    });
                }
                idx += 2;
                continue;
            }
        }

        idx += 1;
    }

    // Extract student rows (rows >= 4)
    let mut students: Vec<StudentRecord> = Vec::new();
    let mut student_no: usize = 0;

    for r in 4..=max_row {
        let a_val = cell_val(&main_range, r, 1);
        let b_val = cell_val(&main_range, r, 2);
        let c_val = cell_val(&main_range, r, 3);

        let name_norm = normalize_ws(b_val.as_deref());
        if name_norm.is_empty() {
            continue;
        }

        let is_student_row = c_val
            .as_deref()
            .map(|s| s.trim().starts_with("Name"))
            .unwrap_or(false)
            || a_val
                .as_deref()
                .map(|s| num_id_re.is_match(s.trim()))
                .unwrap_or(false);
        if !is_student_row {
            continue;
        }

        student_no += 1;
        let comm_info = comm_data.map.get(&name_norm.to_lowercase());

        let mut subj_entries: Vec<SubjectEntry> = Vec::new();
        let mut valid_marks: Vec<f64> = Vec::new();

        for spec in &subject_specs {
            let subj_name = match spec.kind {
                SubjectSpecKind::Dynamic { select_col } => {
                    let chosen = clean_text_or_empty(cell_val(&main_range, r, select_col).as_deref());
                    if chosen.is_empty() {
                        spec.label.clone()
                    } else {
                        normalize_ws(Some(&chosen))
                    }
                }
                SubjectSpecKind::Static => spec.label.clone(),
            };

            let raw_m = cell_val(&main_range, r, spec.mark_col);
            let raw_g = cell_val(&main_range, r, spec.grade_col);
            let raw_m_str = raw_m.as_deref().unwrap_or("").trim().to_string();
            let excel_g_str = raw_g.as_deref().unwrap_or("").trim().to_string();
            let m_col_let = idx_to_col(spec.mark_col);
            let g_col_let = idx_to_col(spec.grade_col);

            let mut mark_val: Option<f64> = None;
            let mut mark_disp = String::new();
            let mut grade_disp = String::new();

            if is_empty_value(raw_m.as_deref()) {
                if (raw_m_str == "-" || raw_m_str == "\u{2013}" || raw_m_str == "\u{2014}")
                    && excel_g_str == "A+"
                {
                    issues.push(AuditIssue {
                        severity: Severity::Warning,
                        code: "DASH_AS_APLUS".into(),
                        level,
                        grade: grade_code.clone(),
                        file_name: file_name.clone(),
                        student: name_norm.clone(),
                        field: subj_name.clone(),
                        cell: format!("{m_col_let}{r}/{g_col_let}{r}"),
                        raw_value: format!("mark={raw_m_str}, excel={excel_g_str}"),
                        message: format!(
                            "Dash '{raw_m_str}' evaluated to 'A+' in Excel. Kept strictly blank on the report card."
                        ),
                    });
                } else {
                    issues.push(AuditIssue {
                        severity: Severity::Info,
                        code: "EMPTY_MARK".into(),
                        level,
                        grade: grade_code.clone(),
                        file_name: file_name.clone(),
                        student: name_norm.clone(),
                        field: subj_name.clone(),
                        cell: format!("{m_col_let}{r}"),
                        raw_value: raw_m_str.clone(),
                        message: format!("{subj_name} mark is empty — kept blank on report card."),
                    });
                }
            } else {
                match raw_m_str.parse::<f64>() {
                    Ok(parsed) if parsed.is_finite() => {
                        mark_val = Some(parsed);
                        mark_disp = format_mark(mark_val);
                        grade_disp = compute_grade(mark_val);
                        valid_marks.push(parsed);
                        if !excel_g_str.is_empty() && excel_g_str != grade_disp {
                            issues.push(AuditIssue {
                                severity: Severity::Warning,
                                code: "EXCEL_GRADE_MISMATCH".into(),
                                level,
                                grade: grade_code.clone(),
                                file_name: file_name.clone(),
                                student: name_norm.clone(),
                                field: subj_name.clone(),
                                cell: format!("{m_col_let}{r}/{g_col_let}{r}"),
                                raw_value: format!(
                                    "mark={mark_disp}, excel={excel_g_str}, computed={grade_disp}"
                                ),
                                message: format!(
                                    "Excel grade '{excel_g_str}' did not match mark {mark_disp} (should be '{grade_disp}'). Corrected to '{grade_disp}'."
                                ),
                            });
                        }
                    }
                    _ => {
                        issues.push(AuditIssue {
                            severity: Severity::Error,
                            code: "INVALID_MARK".into(),
                            level,
                            grade: grade_code.clone(),
                            file_name: file_name.clone(),
                            student: name_norm.clone(),
                            field: subj_name.clone(),
                            cell: format!("{m_col_let}{r}"),
                            raw_value: raw_m_str.clone(),
                            message: format!(
                                "Invalid non-numeric mark ({raw_m_str:?}) in {subj_name}. Kept blank on report card until fixed in Excel."
                            ),
                        });
                    }
                }
            }

            subj_entries.push(SubjectEntry {
                name: subj_name,
                mark_value: mark_val,
                mark_display: mark_disp,
                grade: grade_disp,
                raw_mark: raw_m_str,
                excel_cached_grade: excel_g_str,
            });
        }

        // SpInS Special Programmes
        let mut spins_items: Vec<NamedGradeItem> = Vec::new();
        for sp in &spins_specs {
            let raw_pname = clean_text_or_empty(cell_val(&main_range, r, sp.name_col).as_deref());
            let pname = if raw_pname.is_empty() {
                sp.label.clone()
            } else {
                raw_pname
            };
            let pgrade = clean_text_or_empty(cell_val(&main_range, r, sp.grade_col).as_deref());
            if !pname.is_empty() {
                spins_items.push(NamedGradeItem {
                    name: normalize_ws(Some(&pname)),
                    grade: pgrade.clone(),
                });
                if pgrade.is_empty() {
                    issues.push(AuditIssue {
                        severity: Severity::Info,
                        code: "EMPTY_SPINS_GRADE".into(),
                        level,
                        grade: grade_code.clone(),
                        file_name: file_name.clone(),
                        student: name_norm.clone(),
                        field: pname.clone(),
                        cell: format!("{}{r}", idx_to_col(sp.grade_col)),
                        raw_value: String::new(),
                        message: format!("{pname} grade is empty — kept blank on report card."),
                    });
                }
            }
        }

        // Extracurriculars
        let mut extra_items: Vec<NamedGradeItem> = Vec::new();
        for ex in &extra_specs {
            let ename = clean_text_or_empty(cell_val(&main_range, r, ex.name_col).as_deref());
            let egrade = clean_text_or_empty(cell_val(&main_range, r, ex.grade_col).as_deref());
            if !ename.is_empty() {
                extra_items.push(NamedGradeItem {
                    name: normalize_ws(Some(&ename)),
                    grade: egrade.clone(),
                });
                if egrade.is_empty() {
                    issues.push(AuditIssue {
                        severity: Severity::Info,
                        code: "EMPTY_EXTRA_GRADE".into(),
                        level,
                        grade: grade_code.clone(),
                        file_name: file_name.clone(),
                        student: name_norm.clone(),
                        field: format!("Extracurricular: {ename}"),
                        cell: format!("{}{r}", idx_to_col(ex.grade_col)),
                        raw_value: String::new(),
                        message: format!(
                            "Extracurricular '{ename}' grade is empty — kept blank on report card."
                        ),
                    });
                }
            } else if !egrade.is_empty() {
                issues.push(AuditIssue {
                    severity: Severity::Warning,
                    code: "ORPHAN_EXTRA_GRADE".into(),
                    level,
                    grade: grade_code.clone(),
                    file_name: file_name.clone(),
                    student: name_norm.clone(),
                    field: ex.label.clone(),
                    cell: format!("{}{r}/{}{r}", idx_to_col(ex.name_col), idx_to_col(ex.grade_col)),
                    raw_value: egrade.clone(),
                    message: format!("Extracurricular grade '{egrade}' has no activity name."),
                });
            }
        }

        // Activities
        let mut act_items: Vec<NamedGradeItem> = Vec::new();
        for ac in &act_specs {
            let aname = clean_text_or_empty(cell_val(&main_range, r, ac.name_col).as_deref());
            let agrade = clean_text_or_empty(cell_val(&main_range, r, ac.grade_col).as_deref());
            if !aname.is_empty() {
                act_items.push(NamedGradeItem {
                    name: normalize_ws(Some(&aname)),
                    grade: agrade.clone(),
                });
                if agrade.is_empty() {
                    issues.push(AuditIssue {
                        severity: Severity::Info,
                        code: "EMPTY_ACTIVITY_GRADE".into(),
                        level,
                        grade: grade_code.clone(),
                        file_name: file_name.clone(),
                        student: name_norm.clone(),
                        field: format!("Activity: {aname}"),
                        cell: format!("{}{r}", idx_to_col(ac.grade_col)),
                        raw_value: String::new(),
                        message: format!(
                            "Activity '{aname}' grade is empty — kept blank on report card."
                        ),
                    });
                }
            } else if !agrade.is_empty() {
                issues.push(AuditIssue {
                    severity: Severity::Warning,
                    code: "ORPHAN_ACTIVITY_GRADE".into(),
                    level,
                    grade: grade_code.clone(),
                    file_name: file_name.clone(),
                    student: name_norm.clone(),
                    field: ac.label.clone(),
                    cell: format!("{}{r}/{}{r}", idx_to_col(ac.name_col), idx_to_col(ac.grade_col)),
                    raw_value: agrade.clone(),
                    message: format!("Activity grade '{agrade}' has no event name."),
                });
            }
        }

        // Attendance
        let raw_att = att_col.and_then(|c| cell_val(&main_range, r, c));
        let att_parsed = format_attendance(raw_att.as_deref());
        if let Some(warn) = att_parsed.warning {
            issues.push(AuditIssue {
                severity: Severity::Warning,
                code: "INVALID_ATTENDANCE".into(),
                level,
                grade: grade_code.clone(),
                file_name: file_name.clone(),
                student: name_norm.clone(),
                field: "Attendance".into(),
                cell: att_col.map(|c| format!("{}{r}", idx_to_col(c))).unwrap_or_default(),
                raw_value: raw_att.clone().unwrap_or_default(),
                message: warn,
            });
        } else if att_parsed.display.is_empty() {
            issues.push(AuditIssue {
                severity: Severity::Info,
                code: "EMPTY_ATTENDANCE".into(),
                level,
                grade: grade_code.clone(),
                file_name: file_name.clone(),
                student: name_norm.clone(),
                field: "Attendance".into(),
                cell: att_col.map(|c| format!("{}{r}", idx_to_col(c))).unwrap_or_default(),
                raw_value: raw_att.clone().unwrap_or_default(),
                message: "Attendance is empty — kept blank on report card.".into(),
            });
        }

        let punctuality = punc_col
            .map(|c| clean_text_or_empty(cell_val(&main_range, r, c).as_deref()))
            .unwrap_or_default();
        let conduct = cond_col
            .map(|c| clean_text_or_empty(cell_val(&main_range, r, c).as_deref()))
            .unwrap_or_default();
        let neatness = neat_col
            .map(|c| clean_text_or_empty(cell_val(&main_range, r, c).as_deref()))
            .unwrap_or_default();

        let mut comment = String::new();
        if let Some(ci) = comm_info {
            comment = ci.comment.clone();
            if punctuality != ci.punctuality || conduct != ci.conduct || neatness != ci.neatness {
                issues.push(AuditIssue {
                    severity: Severity::Info,
                    code: "ATTITUDE_SHEET_DIFF".into(),
                    level,
                    grade: grade_code.clone(),
                    file_name: file_name.clone(),
                    student: name_norm.clone(),
                    field: "Punctuality/Conduct/Neatness".into(),
                    cell: format!("Row {r} vs Comment Row {}", ci.row),
                    raw_value: format!(
                        "Main=({punctuality},{conduct},{neatness}) vs Comm=({},{},{})",
                        ci.punctuality, ci.conduct, ci.neatness
                    ),
                    message: "Attitude values differ between main and comment sheet; using authoritative main sheet values.".into(),
                });
            }
        } else {
            issues.push(AuditIssue {
                severity: Severity::Warning,
                code: "STUDENT_NOT_IN_COMMENT_SHEET".into(),
                level,
                grade: grade_code.clone(),
                file_name: file_name.clone(),
                student: name_norm.clone(),
                field: "Comments".into(),
                cell: format!("B{r}"),
                raw_value: name_norm.clone(),
                message: format!(
                    "Student '{name_norm}' was not found on sheet '{}'. Remarks kept blank.",
                    comm_name.as_deref().unwrap_or("")
                ),
            });
        }

        if comment.is_empty() {
            issues.push(AuditIssue {
                severity: Severity::Info,
                code: "EMPTY_COMMENT".into(),
                level,
                grade: grade_code.clone(),
                file_name: file_name.clone(),
                student: name_norm.clone(),
                field: "Comments".into(),
                cell: comm_info.map(|ci| format!("D{}", ci.row)).unwrap_or_default(),
                raw_value: String::new(),
                message: "Homeroom teacher remarks are empty — kept blank on report card.".into(),
            });
        }

        // Summary — strictly empty when 0 marks assessed
        let assessed = valid_marks.len();
        let total_subj = subj_entries.len();
        let (total_marks_display, average_marks_display, overall_grade) = if assessed > 0 {
            let sum: f64 = valid_marks.iter().sum();
            let avg = sum / assessed as f64;
            (
                format_mark(Some(sum)),
                format!("{:.1}", avg),
                compute_grade(Some(avg)),
            )
        } else {
            (String::new(), String::new(), String::new())
        };

        students.push(StudentRecord {
            no: student_no,
            row_num: r,
            name: name_norm,
            level,
            grade_code: grade_code.clone(),
            grade_display: grade_display.clone(),
            school_name: comm_data.school_name.clone(),
            academic_year: comm_data.academic_year.clone(),
            report_title: comm_data.report_title.clone(),
            subjects: subj_entries,
            spins_programs: spins_items,
            extracurriculars: extra_items,
            activities: act_items,
            attendance: att_parsed.display,
            attendance_days: att_parsed.days,
            punctuality,
            conduct,
            neatness,
            comment,
            subjects_assessed: assessed,
            total_subjects: total_subj,
            total_marks_display,
            average_marks_display,
            overall_grade,
        });
    }

    Ok(ClassWorkbookData {
        level,
        file_path: xlsx_path.to_string_lossy().to_string(),
        file_name,
        sheet_name: main_name,
        comment_sheet_name: comm_name.unwrap_or_default(),
        grade_code,
        grade_display,
        school_name: comm_data.school_name,
        academic_year: comm_data.academic_year,
        report_title: comm_data.report_title,
        has_spins_programs: !spins_specs.is_empty(),
        students,
        issues,
    })
}
