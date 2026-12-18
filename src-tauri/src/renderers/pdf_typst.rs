//! Native Offline Rust PDF Engine powered by embedded Typst (typst + typst-pdf).
//! Generates exact 148mm x 210mm A5 3-Paper official SpInS report PDFs
//! with Monotype Corsiva + Arial, zero external browser dependencies, identical on macOS & Windows.

use crate::formatters::{format_attendance_sentence, format_mark};
use crate::models::{ResolvedReportOptions, StudentRecord};
use crate::renderers::assets::{LOGO_SPINS_SEAL_PNG, MONOTYPE_CORSIVA_TTF};
use crate::renderers::html_a5::{a5_subject_label, format_period_parens, is_grade_only_subject};
use std::fs;
use std::path::Path;
use std::sync::OnceLock;
use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Duration as TypstDuration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_kit::fonts::FontStore;
use typst_layout::PagedDocument;
use typst_pdf::PdfOptions;

struct SharedFontStore {
    fonts: FontStore,
    library: LazyHash<Library>,
}

fn shared_store() -> &'static SharedFontStore {
    static STORE: OnceLock<SharedFontStore> = OnceLock::new();
    STORE.get_or_init(|| {
        let mut fonts = FontStore::new();

        // Register embedded Monotype Corsiva first so it is always available offline
        for font in Font::iter(Bytes::new(MONOTYPE_CORSIVA_TTF)) {
            let info = font.info().clone();
            fonts.push((font, info));
        }

        // Lazy-load OS system fonts (Arial, Helvetica, etc.)
        fonts.extend(typst_kit::fonts::system());

        SharedFontStore {
            fonts,
            library: LazyHash::new(Library::default()),
        }
    })
}

struct SpinsTypstWorld {
    source: Source,
}

impl SpinsTypstWorld {
    fn new(markup: String) -> Self {
        let vpath = VirtualPath::new("/main.typ").expect("valid virtual path");
        let id = FileId::new(RootedPath::new(VirtualRoot::Project, vpath));
        Self {
            source: Source::new(id, markup),
        }
    }
}

impl World for SpinsTypstWorld {
    fn library(&self) -> &LazyHash<Library> {
        &shared_store().library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        shared_store().fonts.book()
    }

    fn main(&self) -> FileId {
        self.source.id()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.source.id() {
            Ok(self.source.clone())
        } else {
            Err(FileError::NotFound(id.vpath().get_without_slash().into()))
        }
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        let p = id.vpath().get_without_slash();
        match p {
            "logo_spins_seal.png" => Ok(Bytes::new(LOGO_SPINS_SEAL_PNG)),
            _ => Err(FileError::NotFound(p.into())),
        }
    }

    fn font(&self, index: usize) -> Option<Font> {
        shared_store().fonts.font(index)
    }

    fn today(&self, _offset: Option<TypstDuration>) -> Option<Datetime> {
        None
    }
}

/// Emit a safe Typst content expression `#("...")` for arbitrary text inside `[...]`.
fn typst_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 6);
    out.push_str("#(\"");
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\r' => {}
            '\n' => out.push_str("\\n"),
            _ => out.push(ch),
        }
    }
    out.push_str("\")");
    out
}

fn compile_typst_to_pdf(markup: String) -> Result<(Vec<u8>, usize), String> {
    let world = SpinsTypstWorld::new(markup);
    let warned = typst::compile::<PagedDocument>(&world);
    let doc = warned.output.map_err(|errs| {
        let msgs: Vec<String> = errs.iter().map(|e| e.message.to_string()).collect();
        format!("Typst compile error: {}", msgs.join("; "))
    })?;
    let page_count = doc.pages().len();
    let bytes = typst_pdf::pdf(&doc, &PdfOptions::default()).map_err(|errs| {
        let msgs: Vec<String> = errs.iter().map(|e| e.message.to_string()).collect();
        format!("Typst PDF export error: {}", msgs.join("; "))
    })?;
    Ok((bytes, page_count))
}

fn build_a5_student_typst(student: &StudentRecord, opts: &ResolvedReportOptions) -> String {
    let acad_year = if student.academic_year.is_empty() {
        "Academic Year 2026 - 2027"
    } else {
        student.academic_year.as_str()
    };
    let report_title = if student.report_title.trim().is_empty() {
        "HALF YEARLY REPORT CARD".to_string()
    } else {
        student.report_title.trim().to_uppercase()
    };
    let period_disp = format_period_parens(&opts.report_period);
    let issue_date = opts.issue_date.trim();
    let promo_text = opts.promotion_text.trim().to_uppercase();

    // Separate major vs grade-only subjects
    let mut major_rows: Vec<String> = Vec::new();
    let mut grade_only_rows: Vec<String> = Vec::new();
    let mut major_valid_marks: Vec<f64> = Vec::new();

    for subj in &student.subjects {
        let disp_name = a5_subject_label(&subj.name);
        if is_grade_only_subject(&subj.name) {
            grade_only_rows.push(format!(
                "  table.cell(align: left)[#text(weight: \"bold\", fill: blk)[{}]], [], [#text(weight: \"bold\", fill: navy)[{}]],",
                typst_str(&disp_name),
                typst_str(&subj.grade),
            ));
        } else {
            if let Some(m) = subj.mark_value {
                major_valid_marks.push(m);
            }
            major_rows.push(format!(
                "  table.cell(align: left)[#text(weight: \"bold\", fill: blk)[{}]], [#text(weight: \"regular\", fill: blk)[100]], [#text(weight: \"bold\", fill: navy)[{}]],",
                typst_str(&disp_name),
                typst_str(&subj.mark_display),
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

    let compact_p1 = student.subjects.len() >= 12;
    let p1_logo_h = if compact_p1 { "18.5mm" } else { "21.5mm" };
    let p1_table_sz = if compact_p1 { "8pt" } else { "9.1pt" };
    let p1_cell_inset = if compact_p1 {
        "(x: 4.5pt, y: 2.7pt)"
    } else {
        "(x: 5.5pt, y: 4.1pt)"
    };

    let att_sentence = format_attendance_sentence(student, opts.total_school_days);
    let att_line = if att_sentence.is_empty() {
        "Attendance:".to_string()
    } else {
        format!("Attendance: {att_sentence}")
    };

    let period_block = if period_disp.is_empty() {
        String::new()
    } else {
        format!(
            "#align(center)[#text(font: corsiva, size: 11.6pt, weight: \"bold\", fill: navy)[{}]]\n#v(3pt)",
            typst_str(&period_disp)
        )
    };

    let promo_block = if promo_text.is_empty() {
        String::new()
    } else {
        format!(
            "\n  #v(2.5pt)\n  #text(size: 8.6pt, weight: \"bold\", style: \"italic\", fill: navy)[{}]",
            typst_str(&promo_text)
        )
    };

    let issue_date_block = if issue_date.is_empty() {
        String::new()
    } else {
        format!(
            "\n    #v(1.5pt)\n    #text(font: corsiva, size: 8.3pt, weight: \"bold\", fill: blk)[{}]",
            typst_str(issue_date)
        )
    };

    // Paper 2
    let max_intra = student
        .extracurriculars
        .len()
        .max(student.activities.len())
        .max(5);
    let dense_p2 = !student.spins_programs.is_empty() && max_intra >= 6;
    let p2_logo_h = if dense_p2 { "18.5mm" } else { "21.5mm" };
    let p2_table_sz = if dense_p2 { "8pt" } else { "9pt" };
    let p2_cell_inset = if dense_p2 {
        "(x: 4.5pt, y: 2.8pt)"
    } else {
        "(x: 5pt, y: 4pt)"
    };

    let spins_block = if !student.spins_programs.is_empty() {
        let mut s_rows = String::new();
        for p in &student.spins_programs {
            s_rows.push_str(&format!(
                "  table.cell(align: left)[#text(weight: \"bold\", fill: blk)[{}]], [#text(weight: \"bold\", fill: blk)[{}]],\n",
                typst_str(&p.name),
                typst_str(&p.grade),
            ));
        }
        format!(
            r##"#align(center)[#text(size: 9.8pt, weight: "bold", style: "italic", fill: navy)[SpInS Integrated Subject (SpInS)]]
{period_block}
#v(2pt)
#text(size: {p2_table_sz})[
#table(
  columns: (78%, 22%),
  stroke: 0.9pt + blk,
  inset: {p2_cell_inset},
  align: center + horizon,
  table.header(
    [#text(weight: "bold", style: "italic")[Academics]],
    [#text(weight: "bold", style: "italic")[Grades \ Achieved]],
  ),
{s_rows}
)
]"##
        )
    } else {
        format!(
            r##"#align(center)[#text(size: 9.8pt, weight: "bold", style: "italic", fill: navy)[Co-Curricular & Development Record]]
{period_block}"##
        )
    };

    let mut intra_rows = String::new();
    for i in 0..max_intra {
        let (ex_n, ex_g) = student
            .extracurriculars
            .get(i)
            .map(|e| (e.name.as_str(), e.grade.as_str()))
            .unwrap_or(("", ""));
        let (ac_n, ac_g) = student
            .activities
            .get(i)
            .map(|a| (a.name.as_str(), a.grade.as_str()))
            .unwrap_or(("", ""));
        intra_rows.push_str(&format!(
            "  table.cell(align: left)[#text(weight: \"bold\", style: \"italic\")[{}]], [#text(weight: \"bold\")[{}]], table.cell(align: left)[#text(weight: \"bold\", style: \"italic\")[{}]], [#text(weight: \"bold\")[{}]],\n",
            typst_str(ex_n),
            typst_str(ex_g),
            typst_str(ac_n),
            typst_str(ac_g),
        ));
    }

    let punc_txt = if student.punctuality.is_empty() {
        "Punctuality:".to_string()
    } else {
        format!("Punctuality: {}", student.punctuality)
    };
    let cond_txt = if student.conduct.is_empty() {
        "Conduct:".to_string()
    } else {
        format!("Conduct: {}", student.conduct)
    };
    let neat_txt = if student.neatness.is_empty() {
        "Neatness:".to_string()
    } else {
        format!("Neatness: {}", student.neatness)
    };

    format!(
        r##"// --- PAPER 1: Achievement Record ---
#align(center)[#image("/logo_spins_seal.png", height: {p1_logo_h})]
#v(2pt)
#align(center)[#text(size: 13pt, weight: "bold", fill: blk)[Achievement Record]]
#v(1pt)
#align(center)[#text(size: 11.2pt, weight: "bold", fill: blk)[{acad_year}]]
#v(4pt)
#grid(
  columns: (1fr, auto),
  align: (left + bottom, right + bottom),
  [#text(font: corsiva, size: 12.4pt, weight: "regular", fill: navy)[Name: {student_name}]],
  [#text(font: corsiva, size: 12.4pt, weight: "regular", fill: navy)[Grade: {grade_code}]],
)
#v(4pt)
#align(center)[#text(size: 10.5pt, weight: "bold", fill: navy)[{report_title}]]
#v(1pt)
{period_block}
#text(size: {p1_table_sz})[
#table(
  columns: (60%, 20%, 20%),
  stroke: 0.9pt + blk,
  inset: {p1_cell_inset},
  align: center + horizon,
  table.header(
    [#text(weight: "bold")[MAJOR \ SUBJECTS]],
    [#text(weight: "bold")[Max. Marks]],
    [#text(weight: "bold")[Marks \ Obtained]],
  ),
{major_rows}
{grade_only_rows}
  [#text(weight: "bold", fill: blk)[Grand Total]], [#text(weight: "bold", fill: blk)[{max_total}]], [#text(weight: "bold", fill: navy)[{grand_total}]],
  [#text(weight: "bold", fill: blk)[Percentage]], [], [#text(weight: "bold", fill: navy)[{pct}]],
)
]
#v(6pt)
#rect(width: 100%, stroke: 0.9pt + blk, inset: (x: 8pt, y: 5.5pt))[
  #align(center)[
    #text(size: 8.6pt, weight: "bold", style: "italic", fill: blk)[{att_line}]{promo_block}
  ]
]
#place(bottom + right, dx: -5mm, dy: -8mm)[
  #box(width: 28mm)[
    #line(length: 100%, stroke: 0.9pt + blk)
    #v(2.5pt)
    #align(center)[
      #text(size: 9pt, weight: "bold", fill: blk)[Principal]{issue_date_block}
    ]
  ]
]

#pagebreak()

// --- PAPER 2: Intra-Curricular & SpInS ---
#align(center)[#image("/logo_spins_seal.png", height: {p2_logo_h})]
#v(2pt)
#align(center)[#text(size: 11.2pt, weight: "bold", fill: blk)[{acad_year}]]
#v(4pt)
#grid(
  columns: (1fr, auto),
  align: (left + bottom, right + bottom),
  [#text(font: corsiva, size: 12.4pt, weight: "regular", fill: navy)[Name: {student_name}]],
  [#text(font: corsiva, size: 12.4pt, weight: "regular", fill: navy)[Grade: {grade_code}]],
)
#v(4pt)
#align(center)[#text(size: 10.5pt, weight: "bold", fill: navy)[{report_title}]]
#v(2pt)
{spins_block}
#v(6pt)
#align(center)[#text(size: 9.2pt, weight: "bold", style: "italic", fill: navy)[INTRA-CURRICULAR MARKS]]
#v(2pt)
#text(size: {p2_table_sz})[
#table(
  columns: (32%, 16%, 36%, 16%),
  stroke: 0.9pt + blk,
  inset: {p2_cell_inset},
  align: center + horizon,
  table.header(
    [#text(weight: "bold", style: "italic")[Academics]],
    [#text(weight: "bold", style: "italic")[Grades \ Achieved]],
    [#text(weight: "bold", style: "italic")[Non Academics]],
    [#text(weight: "bold", style: "italic")[Grades \ Achieved]],
  ),
{intra_rows}
)
]
#v(6pt)
#rect(width: 100%, stroke: 0.9pt + blk, inset: (x: 8pt, y: 5.5pt))[
  #grid(
    columns: (1fr, 1fr, 1fr),
    align: center,
    [#text(size: 8.8pt, weight: "bold", fill: blk)[{punc_txt}]],
    [#text(size: 8.8pt, weight: "bold", fill: blk)[{cond_txt}]],
    [#text(size: 8.8pt, weight: "bold", fill: blk)[{neat_txt}]],
  )
]
#place(bottom + right, dx: -3mm, dy: -8mm)[
  #box(width: 35mm)[
    #line(length: 100%, stroke: 0.9pt + blk)
    #v(2.5pt)
    #align(center)[#text(size: 9pt, weight: "bold", fill: blk)[Homeroom Teacher]]
  ]
]

#pagebreak()

// --- PAPER 3: Comments ---
#align(center)[#image("/logo_spins_seal.png", height: 21.5mm)]
#v(3pt)
#align(center)[#text(size: 13pt, weight: "bold", fill: blk)[{report_title}]]
#v(2pt)
#align(center)[#text(size: 11.2pt, weight: "bold", fill: blk)[{acad_year}]]
#v(8pt)
#grid(
  columns: (1fr, auto),
  align: (left + bottom, right + bottom),
  [#text(font: corsiva, size: 12.4pt, weight: "regular", fill: navy)[Name: {student_name}]],
  [#text(font: corsiva, size: 12.4pt, weight: "regular", fill: navy)[Grade: {grade_code}]],
)
#v(12pt)
#align(center)[#text(size: 11.5pt, weight: "bold", style: "italic", fill: navy, tracking: 3pt)[Comments]]
#v(6pt)
#rect(width: 100%, height: 88mm, stroke: 1.1pt + blk, inset: 12pt)[
  #align(horizon)[
    #par(justify: true, leading: 0.9em)[
      #text(size: 9.6pt, fill: blk)[{comment_text}]
    ]
  ]
]
"##,
        acad_year = typst_str(acad_year),
        student_name = typst_str(&student.name),
        grade_code = typst_str(&student.grade_code),
        report_title = typst_str(&report_title),
        major_rows = major_rows.join("\n"),
        grade_only_rows = grade_only_rows.join("\n"),
        max_total = typst_str(&max_total_disp),
        grand_total = typst_str(&grand_total_disp),
        pct = typst_str(&pct_disp),
        att_line = typst_str(&att_line),
        punc_txt = typst_str(&punc_txt),
        cond_txt = typst_str(&cond_txt),
        neat_txt = typst_str(&neat_txt),
        comment_text = typst_str(&student.comment),
    )
}

pub fn render_students_a5_pdf_bytes(
    students: &[StudentRecord],
    opts: &ResolvedReportOptions,
) -> Result<(Vec<u8>, usize), String> {
    if students.is_empty() {
        return Err("Cannot generate A5 PDF for empty student list".into());
    }

    let preamble = r##"#set page(width: 148mm, height: 210mm, margin: (top: 7.5mm, left: 9mm, right: 9mm, bottom: 10mm))
#set text(font: ("Arial", "Helvetica Neue", "Helvetica", "Liberation Sans"), fill: rgb("#111827"))
#let corsiva = ("Monotype Corsiva", "Apple Chancery", "Arial")
#let navy = rgb("#1d3b8b")
#let blk = rgb("#111827")
"##;

    let mut body = String::from(preamble);
    for (idx, s) in students.iter().enumerate() {
        if idx > 0 {
            body.push_str("\n#pagebreak()\n");
        }
        body.push_str(&build_a5_student_typst(s, opts));
    }

    compile_typst_to_pdf(body)
}

pub fn export_students_a5_pdf_to_file(
    students: &[StudentRecord],
    opts: &ResolvedReportOptions,
    pdf_path: &Path,
) -> Result<usize, String> {
    let (bytes, page_count) = render_students_a5_pdf_bytes(students, opts)?;
    if let Some(parent) = pdf_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed creating PDF dir: {e}"))?;
    }
    fs::write(pdf_path, bytes)
        .map_err(|e| format!("Failed writing PDF '{}': {e}", pdf_path.display()))?;
    Ok(page_count)
}

/// Renders multiple classes in exact order into ONE continuous A5 3-Paper PDF,
/// preserving each class's own ResolvedReportOptions (including Next Class promotion text).
pub fn export_multi_class_a5_pdf_to_file(
    groups: &[(Vec<StudentRecord>, ResolvedReportOptions)],
    pdf_path: &Path,
) -> Result<usize, String> {
    let total_students: usize = groups.iter().map(|(s, _)| s.len()).sum();
    if total_students == 0 {
        return Err("No students available to generate ordered Print-All A5 PDF".into());
    }

    let preamble = r##"#set page(width: 148mm, height: 210mm, margin: (top: 7.5mm, left: 9mm, right: 9mm, bottom: 10mm))
#set text(font: ("Arial", "Helvetica Neue", "Helvetica", "Liberation Sans"), fill: rgb("#111827"))
#let corsiva = ("Monotype Corsiva", "Apple Chancery", "Arial")
#let navy = rgb("#1d3b8b")
#let blk = rgb("#111827")
"##;

    let mut body = String::from(preamble);
    let mut first = true;
    for (students, opts) in groups {
        for s in students {
            if !first {
                body.push_str("\n#pagebreak()\n");
            }
            first = false;
            body.push_str(&build_a5_student_typst(s, opts));
        }
    }

    let (bytes, page_count) = compile_typst_to_pdf(body)?;
    if let Some(parent) = pdf_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed creating PDF dir: {e}"))?;
    }
    fs::write(pdf_path, bytes)
        .map_err(|e| format!("Failed writing ordered PDF '{}': {e}", pdf_path.display()))?;
    Ok(page_count)
}
