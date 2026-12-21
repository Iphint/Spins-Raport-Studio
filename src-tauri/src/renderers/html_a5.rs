//! Official SpInS 3-Paper A5 Portrait HTML builder & per-class file writer.

use crate::formatters::{
    escape_html as esc, format_attendance_sentence, format_mark, safe_filename,
};
use crate::models::{ClassWorkbookData, ResolvedReportOptions, StudentRecord};
use crate::renderers::assets::{corsiva_font_face_css, logo_seal_data_uri};
use std::fs;
use std::path::{Path, PathBuf};

pub fn is_grade_only_subject(name: &str) -> bool {
    matches!(
        name.trim().to_lowercase().as_str(),
        "mandarin"
            | "hindi"
            | "hindi / mandarin"
            | "bahasa indonesia"
            | "theology"
            | "ppkn"
            | "social studies & citizenship (ppkn)"
            | "physical education (pe)"
            | "physical education"
            | "pe"
            | "community service"
            | "comunity service"
    )
}

pub fn a5_subject_label(name: &str) -> String {
    match name.trim().to_lowercase().as_str() {
        "ppkn" => "Social Studies & Citizenship (PPKN)".to_string(),
        "physical education (pe)" | "pe" => "Physical Education".to_string(),
        _ => name.to_string(),
    }
}

pub fn format_period_parens(raw: &str) -> String {
    let inner = raw
        .trim()
        .trim_start_matches('(')
        .trim_end_matches(')')
        .trim();
    if inner.is_empty() {
        return String::new();
    }
    format!("( {inner} )")
}

pub fn build_a5_report_css() -> String {
    format!(
        "{}{}",
        corsiva_font_face_css(),
        r#"
@page {
  size: 148mm 210mm;
  margin: 0;
}
* { box-sizing: border-box; }
html, body {
  margin: 0;
  padding: 0;
  background: #f3f4f6;
  color: #111827;
  font-family: Arial, "Helvetica Neue", Helvetica, sans-serif;
  -webkit-print-color-adjust: exact;
  print-color-adjust: exact;
}
.screen-bar {
  position: sticky;
  top: 0;
  z-index: 100;
  background: #ffffff;
  color: #111827;
  padding: 10px 22px;
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 12px;
  border-bottom: 1px solid #e5e7eb;
}
.screen-bar .title { font-size: 13px; font-weight: 600; }
.screen-bar .meta-pill {
  font-size: 11px;
  font-weight: 600;
  color: #162b4d;
  background: #eef2f7;
  padding: 2px 8px;
  border-radius: 4px;
  margin-left: 8px;
}
.screen-bar button {
  background: #162b4d;
  border: 1px solid #162b4d;
  color: #ffffff;
  padding: 6px 12px;
  border-radius: 6px;
  font-size: 12px;
  font-weight: 500;
  cursor: pointer;
}
.a5-page {
  position: relative;
  width: 148mm;
  height: 208mm;
  margin: 16px auto;
  background: #ffffff;
  padding: 6.5mm 9mm 22mm;
  box-shadow: 0 2px 12px rgba(17, 24, 39, 0.10);
  overflow: hidden;
  page-break-inside: avoid;
  break-inside: avoid;
}
.a5-top, .a5-sig-wrap { position: relative; z-index: 1; }
.a5-top { display: block; }
.a5-emblem { text-align: center; margin-bottom: 4px; }
.a5-emblem img { height: 78px; width: auto; display: inline-block; }
.a5-emblem.compact img { height: 64px; }
.a5-emblem.dense img { height: 54px; }
.a5-head-bold {
  text-align: center;
  font-family: Arial, "Helvetica Neue", Helvetica, sans-serif;
  font-size: 17.5px;
  font-weight: 700;
  color: #111827;
  line-height: 1.24;
}
.a5-year {
  text-align: center;
  font-family: Arial, "Helvetica Neue", Helvetica, sans-serif;
  font-size: 15px;
  font-weight: 700;
  color: #111827;
  margin-top: 2px;
  margin-bottom: 8px;
}
.a5-student-row {
  display: flex;
  justify-content: space-between;
  align-items: baseline;
  gap: 10px;
  font-family: "Monotype Corsiva", "Apple Chancery", cursive;
  font-style: normal;
  font-weight: 400;
  font-size: 16.5px;
  color: #1d3b8b;
  margin: 3px 0 7px;
}
.a5-report-title {
  text-align: center;
  font-family: Arial, "Helvetica Neue", Helvetica, sans-serif;
  font-size: 14px;
  font-weight: 700;
  color: #1d3b8b;
  letter-spacing: 0.02em;
  text-transform: uppercase;
  line-height: 1.25;
  margin-top: 3px;
  margin-bottom: 6px;
}
.a5-subtitle {
  text-align: center;
  font-family: Arial, "Helvetica Neue", Helvetica, sans-serif;
  font-size: 13px;
  font-weight: 700;
  font-style: italic;
  color: #1d3b8b;
  line-height: 1.25;
  margin-top: 2px;
  margin-bottom: 5px;
}
.a5-period {
  text-align: center;
  font-family: "Monotype Corsiva", "Apple Chancery", cursive;
  font-style: normal;
  font-weight: 700;
  -webkit-text-stroke: 0.2px currentColor;
  font-size: 15.5px;
  color: #1d3b8b;
  line-height: 1.25;
  margin-top: 6px;
  margin-bottom: 9px;
}
table.a5-table {
  width: 100%;
  border-collapse: collapse;
  font-family: Arial, "Helvetica Neue", Helvetica, sans-serif;
  font-size: 12.2px;
  font-weight: 700;
  margin-top: 5px;
  margin-bottom: 10px;
  font-variant-numeric: tabular-nums;
  background: #ffffff;
  page-break-inside: avoid;
  break-inside: avoid;
}
table.a5-table th, table.a5-table td {
  border: 1.3px solid #111827;
  padding: 6.5px 7px;
  line-height: 1.24;
  vertical-align: middle;
}
table.a5-table.compact {
  font-size: 11px;
  margin-top: 4px;
  margin-bottom: 8px;
}
table.a5-table.compact th, table.a5-table.compact td {
  padding: 5.4px 7px;
  line-height: 1.22;
}
table.a5-table.dense {
  font-size: 10.6px;
  margin-top: 3px;
  margin-bottom: 6px;
}
table.a5-table.dense th, table.a5-table.dense td {
  padding: 4.4px 7px;
  line-height: 1.18;
}
table.a5-table th { font-weight: 700; color: #111827; text-align: center; line-height: 1.2; }
table.a5-table td.subj-cell { font-weight: 700; color: #111827; text-align: left; }
table.a5-table td.max-cell { text-align: center; font-weight: 400; color: #111827; }
table.a5-table td.obt-cell { text-align: center; font-weight: 700; color: #1d3b8b; }
table.a5-table td.total-lbl { text-align: center; font-weight: 700; color: #111827; }
table.a5-table td.total-max { text-align: center; font-weight: 700; color: #111827; }
table.a5-table td.total-obt { text-align: center; font-weight: 700; color: #1d3b8b; }

.a5-intra-title {
  text-align: center;
  font-family: Arial, "Helvetica Neue", Helvetica, sans-serif;
  font-size: 12.2px;
  font-weight: 700;
  font-style: italic;
  color: #1d3b8b;
  letter-spacing: 0.03em;
  margin: 10px 0 3px;
}
table.a5-table th.italic-hdr { font-style: italic; }
table.a5-table td.extra-cell { font-weight: 700; font-style: italic; color: #111827; text-align: left; }
table.a5-table td.grade-blk { text-align: center; font-weight: 700; color: #111827; }

.a5-box {
  border: 1.3px solid #111827;
  padding: 7px 10px;
  text-align: center;
  font-family: Arial, "Helvetica Neue", Helvetica, sans-serif;
  font-size: 11.8px;
  font-weight: 700;
  color: #111827;
  background: #ffffff;
  margin-top: 10px;
}
.a5-box.att-box { font-style: italic; font-size: 11.4px; padding: 6.5px 10px; }
.a5-promo-line {
  margin-top: 3px;
  font-family: Arial, "Helvetica Neue", Helvetica, sans-serif;
  font-size: 11.4px;
  font-weight: 700;
  font-style: italic;
  color: #1d3b8b;
  text-transform: uppercase;
  letter-spacing: 0.02em;
}
.a5-attitude-row { display: flex; justify-content: space-around; align-items: center; gap: 10px; }

.a5-comments-heading {
  text-align: center;
  font-family: Arial, "Helvetica Neue", Helvetica, sans-serif;
  font-size: 15px;
  font-weight: 700;
  font-style: italic;
  color: #1d3b8b;
  letter-spacing: 0.32em;
  margin: 16px 0 8px;
}
.a5-comments-box {
  border: 1.6px solid #111827;
  height: 88mm;
  padding: 16px;
  font-family: Arial, "Helvetica Neue", Helvetica, sans-serif;
  font-size: 12.8px;
  line-height: 1.65;
  color: #111827;
  white-space: pre-wrap;
  display: table;
  width: 100%;
}
.a5-comments-text { display: table-cell; vertical-align: middle; text-align: justify; }

.a5-sig-wrap {
  position: absolute;
  bottom: 8.5mm;
  right: 14mm;
  width: 28mm;
  text-align: center;
}
.a5-sig-wrap.homeroom {
  bottom: 9mm;
  right: 12mm;
  width: 35mm;
}
.a5-sig-block { width: 100%; text-align: center; }
.a5-sig-line { border-top: 1.3px solid #111827; padding-top: 4px; }
.a5-sig-role {
  font-family: Arial, "Helvetica Neue", Helvetica, sans-serif;
  font-size: 12px;
  font-weight: 700;
  color: #111827;
}
.a5-sig-date {
  font-family: "Monotype Corsiva", "Apple Chancery", cursive;
  font-style: normal;
  font-weight: 700;
  font-size: 11px;
  color: #111827;
  margin-top: 2px;
}

@media print {
  html, body { background: #ffffff; margin: 0; padding: 0; }
  .screen-bar { display: none !important; }
  .a5-page {
    width: 148mm;
    max-width: 100%;
    height: 208mm;
    margin: 0 auto;
    padding: 6.5mm 9mm 22mm;
    box-shadow: none;
    page-break-after: always;
    break-after: page;
    page-break-inside: avoid;
    break-inside: avoid;
  }
  .a5-page:last-child { page-break-after: auto; break-after: auto; }
}
"#
    )
}

pub fn render_student_a5_pages(student: &StudentRecord, opts: &ResolvedReportOptions) -> String {
    let emblem_uri = logo_seal_data_uri();
    let acad_year = if student.academic_year.is_empty() {
        "Academic Year 2026 - 2027"
    } else {
        student.academic_year.as_str()
    };
    let report_title = if student.report_title.trim().is_empty() {
        "HALF YEARLY REPORT CARD"
    } else {
        student.report_title.trim()
    };
    let period_disp = format_period_parens(&opts.report_period);
    let issue_date = opts.issue_date.trim();
    let promotion_text = opts.promotion_text.trim();

    let period_html = if period_disp.is_empty() {
        String::new()
    } else {
        format!(r#"<div class="a5-period">{}</div>"#, esc(&period_disp))
    };

    // Paper 1
    let mut major_rows: Vec<String> = Vec::new();
    let mut grade_only_rows: Vec<String> = Vec::new();
    let mut major_valid_marks: Vec<f64> = Vec::new();

    for subj in &student.subjects {
        let disp_name = a5_subject_label(&subj.name);
        if is_grade_only_subject(&subj.name) {
            grade_only_rows.push(format!(
                r#"<tr><td class="subj-cell">{}</td><td class="max-cell"></td><td class="obt-cell">{}</td></tr>"#,
                esc(&disp_name),
                esc(&subj.grade)
            ));
        } else {
            if let Some(m) = subj.mark_value {
                major_valid_marks.push(m);
            }
            major_rows.push(format!(
                r#"<tr><td class="subj-cell">{}</td><td class="max-cell">100</td><td class="obt-cell">{}</td></tr>"#,
                esc(&disp_name),
                esc(&subj.mark_display)
            ));
        }
    }

    let (max_total_disp, grand_total_disp, pct_disp) = if !major_valid_marks.is_empty() {
        let sum: f64 = major_valid_marks.iter().sum();
        let max_tot = major_valid_marks.len() * 100;
        (
            max_tot.to_string(),
            format_mark(Some(sum)),
            format!("{:.2}%", (sum / max_tot as f64) * 100.0),
        )
    } else {
        (String::new(), String::new(), String::new())
    };

    let compact_cls = if student.subjects.len() >= 13 {
        " dense"
    } else if student.subjects.len() >= 10 {
        " compact"
    } else {
        ""
    };
    let p1_emblem = format!(
        r#"<div class="a5-emblem{compact_cls}"><img src="{emblem_uri}" alt="SpInS"></div>"#
    );
    let att_sentence = format_attendance_sentence(student, opts.total_school_days);
    let att_line = if att_sentence.is_empty() {
        "Attendance:".to_string()
    } else {
        format!("Attendance: {}", esc(&att_sentence))
    };
    let promo_html = if promotion_text.is_empty() {
        String::new()
    } else {
        format!(r#"<div class="a5-promo-line">{}</div>"#, esc(promotion_text))
    };
    let issue_date_html = if issue_date.is_empty() {
        String::new()
    } else {
        format!(r#"<div class="a5-sig-date">{}</div>"#, esc(issue_date))
    };

    let paper1 = format!(
        r#"<div class="a5-page">
  <div class="a5-top">
    {p1_emblem}
    <div class="a5-head-bold">Achievement Record</div>
    <div class="a5-year">{acad_year}</div>
    <div class="a5-student-row">
      <span>Name: {name}</span>
      <span>Grade: {grade}</span>
    </div>
    <div class="a5-report-title">{report_title}</div>
    {period_html}

    <table class="a5-table{compact_cls}">
      <thead>
        <tr>
          <th style="width:60%;">MAJOR<br>SUBJECTS</th>
          <th style="width:20%;">Max. Marks</th>
          <th style="width:20%;">Marks<br>Obtained</th>
        </tr>
      </thead>
      <tbody>
        {major_rows}
        {grade_only_rows}
        <tr>
          <td class="total-lbl">Grand Total</td>
          <td class="total-max">{max_total}</td>
          <td class="total-obt">{grand_total}</td>
        </tr>
        <tr>
          <td class="total-lbl">Percentage</td>
          <td class="total-max"></td>
          <td class="total-obt">{pct}</td>
        </tr>
      </tbody>
    </table>

    <div class="a5-box att-box">
      <div>{att_line}</div>
      {promo_html}
    </div>
  </div>

  <div class="a5-sig-wrap">
    <div class="a5-sig-block">
      <div class="a5-sig-line">
        <div class="a5-sig-role">Principal</div>
        {issue_date_html}
      </div>
    </div>
  </div>
</div>"#,
        acad_year = esc(acad_year),
        name = esc(&student.name),
        grade = esc(&student.grade_code),
        report_title = esc(report_title),
        major_rows = major_rows.join("\n"),
        grade_only_rows = grade_only_rows.join("\n"),
        max_total = esc(&max_total_disp),
        grand_total = esc(&grand_total_disp),
        pct = esc(&pct_disp),
    );

    // Paper 2
    let max_intra = student
        .extracurriculars
        .len()
        .max(student.activities.len())
        .max(5);
    let dense_p2 = !student.spins_programs.is_empty() && max_intra >= 6;
    let p2_compact_cls = if dense_p2 { " compact" } else { "" };
    let p2_emblem = format!(
        r#"<div class="a5-emblem{p2_compact_cls}"><img src="{emblem_uri}" alt="SpInS"></div>"#
    );

    let spins_section = if !student.spins_programs.is_empty() {
        let rows: Vec<String> = student
            .spins_programs
            .iter()
            .map(|p| {
                format!(
                    r#"<tr><td class="subj-cell">{}</td><td class="grade-blk" style="width:22%;">{}</td></tr>"#,
                    esc(&p.name),
                    esc(&p.grade)
                )
            })
            .collect();
        format!(
            r#"<div class="a5-subtitle">SpInS Integrated Subject (SpInS)</div>
        {period_html}
        <table class="a5-table{p2_compact_cls}">
          <thead>
            <tr>
              <th class="italic-hdr">Academics</th>
              <th class="italic-hdr" style="width:22%;">Grades<br>Achieved</th>
            </tr>
          </thead>
          <tbody>
            {}
          </tbody>
        </table>"#,
            rows.join("\n")
        )
    } else {
        String::new()
    };

    let mut intra_rows: Vec<String> = Vec::with_capacity(max_intra);
    for i in 0..max_intra {
        let (ex_n, ex_g) = student
            .extracurriculars
            .get(i)
            .map(|e| (esc(&e.name), esc(&e.grade)))
            .unwrap_or_default();
        let (ac_n, ac_g) = student
            .activities
            .get(i)
            .map(|a| (esc(&a.name), esc(&a.grade)))
            .unwrap_or_default();
        intra_rows.push(format!(
            r#"<tr>
        <td class="extra-cell" style="width:32%;">{ex_n}</td>
        <td class="grade-blk" style="width:16%;">{ex_g}</td>
        <td class="extra-cell" style="width:36%;">{ac_n}</td>
        <td class="grade-blk" style="width:16%;">{ac_g}</td>
      </tr>"#
        ));
    }

    let punc_txt = if student.punctuality.is_empty() {
        "Punctuality:".to_string()
    } else {
        format!("Punctuality: {}", esc(&student.punctuality))
    };
    let cond_txt = if student.conduct.is_empty() {
        "Conduct:".to_string()
    } else {
        format!("Conduct: {}", esc(&student.conduct))
    };
    let neat_txt = if student.neatness.is_empty() {
        "Neatness:".to_string()
    } else {
        format!("Neatness: {}", esc(&student.neatness))
    };

    let paper2 = format!(
        r#"<div class="a5-page">
  <div class="a5-top">
    {p2_emblem}
    <div class="a5-year">{acad_year}</div>
    <div class="a5-student-row">
      <span>Name: {name}</span>
      <span>Grade: {grade}</span>
    </div>
    <div class="a5-report-title">{report_title}</div>
    {spins_section}

    <div class="a5-intra-title">INTRA-CURRICULAR MARKS</div>
    <table class="a5-table{p2_compact_cls}">
      <thead>
        <tr>
          <th class="italic-hdr" style="width:32%;">Academics</th>
          <th class="italic-hdr" style="width:16%;">Grades<br>Achieved</th>
          <th class="italic-hdr" style="width:36%;">Non Academics</th>
          <th class="italic-hdr" style="width:16%;">Grades<br>Achieved</th>
        </tr>
      </thead>
      <tbody>{intra_rows}</tbody>
    </table>

    <div class="a5-box">
      <div class="a5-attitude-row">
        <span>{punc_txt}</span>
        <span>{cond_txt}</span>
        <span>{neat_txt}</span>
      </div>
    </div>
  </div>

  <div class="a5-sig-wrap homeroom">
    <div class="a5-sig-block">
      <div class="a5-sig-line">
        <div class="a5-sig-role">Homeroom Teacher</div>
      </div>
    </div>
  </div>
</div>"#,
        acad_year = esc(acad_year),
        name = esc(&student.name),
        grade = esc(&student.grade_code),
        report_title = esc(report_title),
        intra_rows = intra_rows.join("\n"),
    );

    // Paper 3
    let paper3 = format!(
        r#"<div class="a5-page">
  <div class="a5-top">
    <div class="a5-emblem"><img src="{emblem_uri}" alt="SpInS"></div>
    <div class="a5-head-bold" style="margin-top:4px;text-transform:uppercase;">{report_title}</div>
    <div class="a5-year" style="margin-bottom:14px;">{acad_year}</div>
    <div class="a5-student-row">
      <span>Name: {name}</span>
      <span>Grade: {grade}</span>
    </div>

    <div class="a5-comments-heading">Comments</div>
    <div class="a5-comments-box">
      <div class="a5-comments-text">{comment}</div>
    </div>
  </div>
</div>"#,
        report_title = esc(report_title),
        acad_year = esc(acad_year),
        name = esc(&student.name),
        grade = esc(&student.grade_code),
        comment = esc(&student.comment),
    );

    format!("{paper1}\n{paper2}\n{paper3}")
}

pub fn wrap_a5_document(title: &str, pages_html: &str, include_toolbar: bool) -> String {
    let bar = if include_toolbar {
        format!(
            r#"<div class="screen-bar"><div class="title">{} <span class="meta-pill">A5 &middot; 3 Papers</span></div><div class="actions"><button onclick="window.print()">Print A5 / Save PDF</button></div></div>"#,
            esc(title)
        )
    } else {
        String::new()
    };
    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>{}</title>
<style>{}</style>
</head>
<body>
{bar}
{pages_html}
</body>
</html>"#,
        esc(title),
        build_a5_report_css()
    )
}

pub struct WrittenClassReports {
    pub level_slug: String,
    pub grade_slug: String,
    pub folder_path: PathBuf,
    pub bundle_html_path: PathBuf,
    pub student_html_paths: Vec<(usize, String, PathBuf)>,
}

pub fn write_class_a5_reports_to_output(
    wb: &ClassWorkbookData,
    output_dir: &Path,
    opts: &ResolvedReportOptions,
) -> Result<WrittenClassReports, String> {
    let level_slug = safe_filename(wb.level.as_str());
    let grade_slug = safe_filename(&format!("Grade_{}", wb.grade_code));
    let folder_path = output_dir.join("Reports_A5").join(&level_slug).join(&grade_slug);
    fs::create_dir_all(&folder_path).map_err(|e| format!("Failed creating A5 report dir: {e}"))?;

    let mut all_pages: Vec<String> = Vec::with_capacity(wb.students.len());
    let mut student_html_paths: Vec<(usize, String, PathBuf)> = Vec::with_capacity(wb.students.len());

    for s in &wb.students {
        let pages = render_student_a5_pages(s, opts);
        let file_base = format!("{:02}_{}.html", s.no, safe_filename(&s.name));
        let student_path = folder_path.join(&file_base);
        let doc = wrap_a5_document(
            &format!("{} — {} (A5 3-Paper Report)", s.name, s.grade_display),
            &pages,
            true,
        );
        fs::write(&student_path, doc).map_err(|e| format!("Failed writing A5 HTML: {e}"))?;
        all_pages.push(pages);
        student_html_paths.push((s.no, s.name.clone(), student_path));
    }

    let bundle_html_path = folder_path.join(format!("_ALL_{grade_slug}.html"));
    let bundle_doc = wrap_a5_document(
        &format!(
            "{} — All A5 Reports ({} Students, {} Pages)",
            wb.grade_display,
            wb.students.len(),
            wb.students.len() * 3
        ),
        &all_pages.join("\n"),
        true,
    );
    fs::write(&bundle_html_path, bundle_doc)
        .map_err(|e| format!("Failed writing A5 bundle HTML: {e}"))?;

    Ok(WrittenClassReports {
        level_slug,
        grade_slug,
        folder_path,
        bundle_html_path,
        student_html_paths,
    })
}
