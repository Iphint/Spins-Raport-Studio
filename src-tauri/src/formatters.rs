//! Pure domain formatting & calculation utilities (Empty-Data Guard compliant).

use crate::models::{ClassWorkbookData, SchoolLevel, StudentRecord};
use regex::Regex;
use std::sync::OnceLock;

pub fn normalize_ws(val: Option<&str>) -> String {
    let Some(s) = val else {
        return String::new();
    };
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn is_empty_value(val: Option<&str>) -> bool {
    let norm = normalize_ws(val).to_lowercase();
    matches!(
        norm.as_str(),
        "" | "-" | "\u{2013}" | "\u{2014}" | "n/a" | "none"
    )
}

pub fn clean_text_or_empty(val: Option<&str>) -> String {
    if is_empty_value(val) {
        return String::new();
    }
    val.unwrap_or("").trim().to_string()
}

pub fn clean_subject_label(raw: &str) -> String {
    let norm = normalize_ws(Some(raw));
    match norm.to_lowercase().as_str() {
        "coding ai" | "coding  ai" => "Coding & AI".to_string(),
        "comunity service" => "Community Service".to_string(),
        "global perspective" => "Global Perspectives".to_string(),
        "pe" => "Physical Education (PE)".to_string(),
        _ => norm,
    }
}

pub fn compute_grade(mark: Option<f64>) -> String {
    let Some(m) = mark else {
        return String::new();
    };
    if !m.is_finite() {
        return String::new();
    }
    if m >= 94.0 {
        "A+".to_string()
    } else if m >= 86.0 {
        "A".to_string()
    } else if m >= 78.0 {
        "B+".to_string()
    } else if m >= 70.0 {
        "B".to_string()
    } else if m >= 62.0 {
        "C".to_string()
    } else {
        "D".to_string()
    }
}

pub fn format_mark(mark: Option<f64>) -> String {
    let Some(m) = mark else {
        return String::new();
    };
    if !m.is_finite() {
        return String::new();
    }
    if (m - m.round()).abs() < 1e-9 {
        format!("{}", m.round() as i64)
    } else {
        format!("{:.1}", m)
    }
}

pub struct AttendanceParse {
    pub display: String,
    pub days: Option<i64>,
    pub warning: Option<String>,
}

pub fn format_attendance(raw: Option<&str>) -> AttendanceParse {
    if is_empty_value(raw) {
        return AttendanceParse {
            display: String::new(),
            days: None,
            warning: None,
        };
    }
    let s = normalize_ws(raw);
    let low = s.to_lowercase();
    if low.contains("days") || low.contains("out of") {
        return AttendanceParse {
            display: s,
            days: None,
            warning: None,
        };
    }

    static FRAC_RE: OnceLock<Regex> = OnceLock::new();
    let frac_re = FRAC_RE.get_or_init(|| Regex::new(r"^(\d+)\s*/\s*(\d+)$").unwrap());
    if let Some(cap) = frac_re.captures(&s) {
        let d: i64 = cap[1].parse().unwrap_or(0);
        let tot: i64 = cap[2].parse().unwrap_or(0);
        let unit = if d == 1 { "day" } else { "days" };
        return AttendanceParse {
            display: format!("{d} {unit} present out of {tot} school days"),
            days: Some(d),
            warning: None,
        };
    }

    if let Some(num_part) = s.strip_suffix('%') {
        let num_str = num_part.trim();
        if let Ok(num) = num_str.parse::<f64>() {
            if num.is_finite() {
                let disp = if (num - num.round()).abs() < 1e-9 {
                    format!("{}%", num.round() as i64)
                } else {
                    format!("{:.1}%", num)
                };
                return AttendanceParse {
                    display: disp,
                    days: None,
                    warning: None,
                };
            }
        }
        return AttendanceParse {
            display: String::new(),
            days: None,
            warning: Some(format!("Non-numeric attendance value: {:?}", raw.unwrap_or(""))),
        };
    }

    if let Ok(num) = s.parse::<f64>() {
        if num.is_finite() {
            if num > 0.0 && num < 1.0 {
                let pct = num * 100.0;
                let disp = if (pct - pct.round()).abs() < 1e-9 {
                    format!("{}%", pct.round() as i64)
                } else {
                    format!("{:.1}%", pct)
                };
                return AttendanceParse {
                    display: disp,
                    days: None,
                    warning: None,
                };
            }
            let disp = if (num - num.round()).abs() < 1e-9 {
                format!("{}", num.round() as i64)
            } else {
                format!("{:.1}", num)
            };
            return AttendanceParse {
                display: disp,
                days: Some(num.round() as i64),
                warning: None,
            };
        }
    }

    AttendanceParse {
        display: String::new(),
        days: None,
        warning: Some(format!("Non-numeric attendance value: {:?}", raw.unwrap_or(""))),
    }
}

pub fn default_promotion_text(grade_code: &str) -> String {
    static NUM_RE: OnceLock<Regex> = OnceLock::new();
    let re = NUM_RE.get_or_init(|| Regex::new(r"^\s*(\d+)").unwrap());
    let Some(cap) = re.captures(grade_code) else {
        return String::new();
    };
    let g: i32 = cap[1].parse().unwrap_or(0);
    if (1..=11).contains(&g) {
        format!("PROMOTION GRANTED TO GRADE {}", g + 1)
    } else if g == 12 {
        "GRADUATED".to_string()
    } else {
        String::new()
    }
}

pub fn infer_total_school_days(workbooks: &[&ClassWorkbookData]) -> Option<i64> {
    let mut max_days: i64 = 0;
    for wb in workbooks {
        for s in &wb.students {
            if let Some(d) = s.attendance_days {
                if d > max_days {
                    max_days = d;
                }
            }
        }
    }
    if max_days > 0 {
        Some(max_days)
    } else {
        None
    }
}

pub fn format_attendance_sentence(student: &StudentRecord, total_school_days: Option<i64>) -> String {
    if student.attendance.is_empty() {
        return String::new();
    }
    let low = student.attendance.to_lowercase();
    if low.contains("out of") || low.contains("days") || student.attendance.contains('%') {
        return student.attendance.clone();
    }
    if let Some(d) = student.attendance_days {
        let unit = if d == 1 { "day" } else { "days" };
        if let Some(tot) = total_school_days {
            if tot > 0 {
                return format!("{d} {unit} present out of {tot} school days");
            }
        }
        return format!("{d} {unit} present");
    }
    student.attendance.clone()
}

pub fn escape_html(val: &str) -> String {
    let mut out = String::with_capacity(val.len());
    for ch in val.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn safe_filename(text: &str) -> String {
    let ascii: String = text
        .chars()
        .filter(|&c| (c as u32) >= 0x20 && (c as u32) <= 0x7E)
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-' || c.is_ascii_whitespace())
        .collect();
    let joined = ascii.split_whitespace().collect::<Vec<_>>().join("_");
    if joined.is_empty() {
        "unnamed".to_string()
    } else {
        joined
    }
}

pub fn idx_to_col(mut idx: usize) -> String {
    let mut out = Vec::new();
    while idx > 0 {
        let rem = (idx - 1) % 26;
        out.push((b'A' + rem as u8) as char);
        idx = (idx - 1) / 26;
    }
    out.into_iter().rev().collect()
}

pub fn detect_level_from_folder(folder_name: &str) -> Option<SchoolLevel> {
    let fl = folder_name.to_lowercase();
    if fl.contains("primary") {
        Some(SchoolLevel::Primary)
    } else if fl.contains("lower") {
        Some(SchoolLevel::Lower)
    } else if fl.contains("higher") || fl.contains("higer") {
        Some(SchoolLevel::Higher)
    } else {
        None
    }
}

pub fn detect_level_from_filename(file_name: &str) -> SchoolLevel {
    static GRADE_RE: OnceLock<Regex> = OnceLock::new();
    let re = GRADE_RE.get_or_init(|| Regex::new(r"(?i)grade\s*(\d+)").unwrap());
    if let Some(cap) = re.captures(file_name) {
        if let Ok(g) = cap[1].parse::<u32>() {
            return if g <= 6 {
                SchoolLevel::Primary
            } else if g <= 9 {
                SchoolLevel::Lower
            } else {
                SchoolLevel::Higher
            };
        }
    }
    SchoolLevel::Other
}
