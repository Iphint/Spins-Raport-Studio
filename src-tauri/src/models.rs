use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum SchoolLevel {
    Primary,
    Lower,
    Higher,
    #[default]
    Other,
}

impl SchoolLevel {
    pub fn as_str(&self) -> &'static str {
        match self {
            SchoolLevel::Primary => "Primary",
            SchoolLevel::Lower => "Lower",
            SchoolLevel::Higher => "Higher",
            SchoolLevel::Other => "Other",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "Primary" => SchoolLevel::Primary,
            "Lower" => SchoolLevel::Lower,
            "Higher" => SchoolLevel::Higher,
            _ => SchoolLevel::Other,
        }
    }

    pub fn sort_order(&self) -> u8 {
        match self {
            SchoolLevel::Primary => 1,
            SchoolLevel::Lower => 2,
            SchoolLevel::Higher => 3,
            SchoolLevel::Other => 4,
        }
    }

    pub fn display_department(&self) -> &'static str {
        match self {
            SchoolLevel::Primary => "Primary",
            SchoolLevel::Lower => "Lower Secondary",
            SchoolLevel::Higher => "Higher Secondary",
            SchoolLevel::Other => "General",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Severity {
    Error,
    Warning,
    Info,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditIssue {
    pub severity: Severity,
    pub code: String,
    pub level: SchoolLevel,
    pub grade: String,
    pub file_name: String,
    pub student: String,
    pub field: String,
    pub cell: String,
    pub raw_value: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubjectEntry {
    pub name: String,
    pub mark_value: Option<f64>,
    pub mark_display: String,
    pub grade: String,
    pub raw_mark: String,
    pub excel_cached_grade: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NamedGradeItem {
    pub name: String,
    pub grade: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudentRecord {
    pub no: usize,
    pub row_num: usize,
    pub name: String,
    pub level: SchoolLevel,
    pub grade_code: String,
    pub grade_display: String,
    pub school_name: String,
    pub academic_year: String,
    pub report_title: String,
    pub subjects: Vec<SubjectEntry>,
    pub spins_programs: Vec<NamedGradeItem>,
    pub extracurriculars: Vec<NamedGradeItem>,
    pub activities: Vec<NamedGradeItem>,
    pub attendance: String,
    pub attendance_days: Option<i64>,
    pub punctuality: String,
    pub conduct: String,
    pub neatness: String,
    pub comment: String,
    pub subjects_assessed: usize,
    pub total_subjects: usize,
    pub total_marks_display: String,
    pub average_marks_display: String,
    pub overall_grade: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClassWorkbookData {
    pub level: SchoolLevel,
    pub file_path: String,
    pub file_name: String,
    pub sheet_name: String,
    pub comment_sheet_name: String,
    pub grade_code: String,
    pub grade_display: String,
    pub school_name: String,
    pub academic_year: String,
    pub report_title: String,
    pub has_spins_programs: bool,
    pub students: Vec<StudentRecord>,
    pub issues: Vec<AuditIssue>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceFolderRecord {
    pub id: i64,
    pub folder_path: String,
    pub label: String,
    pub level_hint: SchoolLevel,
    pub file_count: i64,
    pub added_at: String,
    pub last_synced_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncRunRecord {
    pub id: i64,
    pub trigger: String,
    pub started_at: String,
    pub finished_at: String,
    pub files_checked: usize,
    pub files_updated: usize,
    pub total_classes: usize,
    pub total_students: usize,
    pub errors_count: usize,
    pub warnings_count: usize,
    pub status: String,
    pub summary: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GradePromotionConfig {
    pub enabled: bool,
    pub text: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ReportMetaConfig {
    pub report_title: String,
    pub spins_subtitle: String,
    pub report_period: String,
    pub issue_date: String,
    pub total_school_days: String,
    pub grade_promotions: BTreeMap<String, GradePromotionConfig>,
    pub class_subject_modes: BTreeMap<String, BTreeMap<String, String>>,
    pub class_subject_labels: BTreeMap<String, BTreeMap<String, String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriveSourceRecord {
    pub id: String,
    pub url: String,
    pub label: String,
    pub kind: String,
    pub level_hint: SchoolLevel,
    pub added_at: String,
    pub last_synced_at: Option<String>,
    pub last_file_count: usize,
    pub last_status: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DriveSourcesStateDTO {
    pub sources: Vec<DriveSourceRecord>,
    pub include_drive_on_sync: bool,
    pub last_sync_at: Option<String>,
    pub last_sync_summary: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ReportStylePatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logo_size_px: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heading_size_px: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heading_bold: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year_size_px: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year_bold: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub student_row_size_px: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub student_row_bold: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub report_title_size_px: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub report_title_bold: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spins_subtitle_size_px: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spins_subtitle_bold: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub period_size_px: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub period_bold: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_to_period_gap_px: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub period_to_table_gap_px: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub table_font_delta_px: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub table_pad_y_delta_px: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subject_bold: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub marks_bold: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub box_font_size_px: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub box_bold: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comments_size_px: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comments_line_height: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comments_bold: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sig_role_size_px: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sig_role_bold: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sig_date_size_px: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sig_date_bold: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PaperStyleOverrides {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paper1: Option<ReportStylePatch>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paper2: Option<ReportStylePatch>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paper3: Option<ReportStylePatch>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ReportStyleConfig {
    pub logo_size_px: f64,
    pub heading_size_px: f64,
    pub heading_bold: bool,
    pub year_size_px: f64,
    pub year_bold: bool,
    pub student_row_size_px: f64,
    pub student_row_bold: bool,
    pub report_title_size_px: f64,
    pub report_title_bold: bool,
    pub spins_subtitle_size_px: f64,
    pub spins_subtitle_bold: bool,
    pub period_size_px: f64,
    pub period_bold: bool,
    pub title_to_period_gap_px: f64,
    pub period_to_table_gap_px: f64,
    pub table_font_delta_px: f64,
    pub table_pad_y_delta_px: f64,
    pub subject_bold: bool,
    pub marks_bold: bool,
    pub box_font_size_px: f64,
    pub box_bold: bool,
    pub comments_size_px: f64,
    pub comments_line_height: f64,
    pub comments_bold: bool,
    pub sig_role_size_px: f64,
    pub sig_role_bold: bool,
    pub sig_date_size_px: f64,
    pub sig_date_bold: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paper_overrides: Option<PaperStyleOverrides>,
}

impl Default for ReportStyleConfig {
    fn default() -> Self {
        Self {
            logo_size_px: 78.0,
            heading_size_px: 17.5,
            heading_bold: true,
            year_size_px: 15.0,
            year_bold: true,
            student_row_size_px: 16.5,
            student_row_bold: false,
            report_title_size_px: 14.0,
            report_title_bold: true,
            spins_subtitle_size_px: 13.0,
            spins_subtitle_bold: true,
            period_size_px: 15.5,
            period_bold: true,
            title_to_period_gap_px: 5.0,
            period_to_table_gap_px: 7.0,
            table_font_delta_px: 0.0,
            table_pad_y_delta_px: 0.0,
            subject_bold: true,
            marks_bold: true,
            box_font_size_px: 11.4,
            box_bold: true,
            comments_size_px: 12.8,
            comments_line_height: 1.65,
            comments_bold: false,
            sig_role_size_px: 12.0,
            sig_role_bold: true,
            sig_date_size_px: 11.0,
            sig_date_bold: true,
            paper_overrides: None,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ReportStyleStore {
    pub global: ReportStyleConfig,
    pub class_overrides: BTreeMap<String, ReportStyleConfig>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedReportOptions {
    #[serde(default)]
    pub report_title: String,
    #[serde(default)]
    pub spins_subtitle: String,
    pub report_period: String,
    pub issue_date: String,
    pub total_school_days: Option<i64>,
    pub promotion_enabled: bool,
    pub promotion_text: String,
    #[serde(default)]
    pub style: ReportStyleConfig,
    #[serde(default)]
    pub subject_modes: BTreeMap<String, String>,
    #[serde(default)]
    pub subject_labels: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudentSummaryDTO {
    pub no: usize,
    pub name: String,
    pub assessed: usize,
    pub total_subjects: usize,
    pub avg: String,
    pub grade: String,
    pub attendance: String,
    pub attendance_days: Option<i64>,
    pub has_comment: bool,
    pub html_path: String,
    pub pdf_path: String,
    #[serde(default)]
    pub pdf_exists: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClassSummaryDTO {
    pub level: SchoolLevel,
    pub level_slug: String,
    pub grade_code: String,
    pub grade_slug: String,
    pub grade_display: String,
    pub file_name: String,
    pub source_file_path: String,
    pub folder_path: String,
    pub bundle_html_path: String,
    pub bundle_pdf_path: String,
    #[serde(default)]
    pub bundle_pdf_exists: bool,
    pub promotion_enabled: bool,
    pub promotion_text: String,
    pub default_promotion_text: String,
    pub error_count: usize,
    pub warning_count: usize,
    #[serde(default)]
    pub subjects: Vec<String>,
    pub students: Vec<StudentSummaryDTO>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditTotals {
    pub total_classes: usize,
    pub total_students: usize,
    pub errors: usize,
    pub warnings: usize,
    pub empty_marks: usize,
    pub empty_comments: usize,
    pub empty_attendance: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppAssetsDTO {
    pub logo_dark_data_uri: String,
    pub logo_seal_data_uri: String,
    #[serde(default)]
    pub logo_it_staff_data_uri: String,
    pub corsiva_font_face_css: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClassReportDataDTO {
    pub level: SchoolLevel,
    pub level_slug: String,
    pub grade_code: String,
    pub grade_slug: String,
    pub grade_display: String,
    pub bundle_html_path: String,
    pub bundle_pdf_path: String,
    pub student_html_paths: Vec<String>,
    pub student_pdf_paths: Vec<String>,
    pub students: Vec<StudentRecord>,
    pub options: ResolvedReportOptions,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HtmlWriteEntry {
    pub file_path: String,
    pub html: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfRenderJobDTO {
    pub html: String,
    pub pdf_path: String,
    pub html_path: Option<String>,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveEntryDTO {
    pub id: String,
    pub academic_year: String,
    pub term: String,
    pub term_label: String,
    pub db_path: String,
    pub folder_path: String,
    pub saved_at: String,
    pub total_classes: usize,
    pub total_students: usize,
    pub report_period: String,
    pub issue_date: String,
    pub db_size_bytes: u64,
    pub has_reports_copy: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveInspectStudentDTO {
    pub no: usize,
    pub name: String,
    pub assessed: usize,
    pub total_subjects: usize,
    pub avg: String,
    pub grade: String,
    pub attendance: String,
    pub comment_preview: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveInspectClassDTO {
    pub level: String,
    pub grade_code: String,
    pub grade_display: String,
    pub student_count: usize,
    pub promotion_text: String,
    pub students: Vec<ArchiveInspectStudentDTO>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveInspectDTO {
    pub academic_year: String,
    pub term_label: String,
    pub saved_at: String,
    pub report_period: String,
    pub issue_date: String,
    pub db_path: String,
    pub classes: Vec<ArchiveInspectClassDTO>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DriveCachedFile {
    pub drive_id: String,
    pub name: String,
    pub last_modified: String,
    pub local_path: String,
    pub bucket: String,
    pub level: SchoolLevel,
    pub synced_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStateSnapshot {
    pub output_dir: Option<String>,
    pub auto_watch: bool,
    pub auto_pdf_on_sync: bool,
    pub is_syncing: bool,
    pub needs_template_refresh: bool,
    #[serde(default)]
    pub last_updated_grades: Vec<String>,
    pub open_excel_files: Vec<String>,
    pub inferred_school_days: Option<i64>,
    pub detected_academic_year: String,
    pub academic_years: Vec<String>,
    pub report_meta: ReportMetaConfig,
    pub report_style: ReportStyleStore,
    pub drive_sources: DriveSourcesStateDTO,
    pub source_folders: Vec<SourceFolderRecord>,
    pub classes: Vec<ClassSummaryDTO>,
    pub sync_runs: Vec<SyncRunRecord>,
    pub archives: Vec<ArchiveEntryDTO>,
    pub audit_totals: AuditTotals,
    pub issues: Vec<AuditIssue>,
    pub assets: AppAssetsDTO,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportProgressEvent {
    pub stage: String,
    pub current: usize,
    pub total: usize,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct StoredFileRecord {
    pub file_path: String,
    pub folder_id: i64,
    pub file_name: String,
    pub level: SchoolLevel,
    pub grade_code: String,
    pub grade_display: String,
    pub mtime_ms: f64,
    pub size_bytes: i64,
    pub sha256: String,
    pub student_count: usize,
    pub error_count: usize,
    pub warning_count: usize,
    pub class_summary: ClassSummaryDTO,
    pub issues: Vec<AuditIssue>,
    pub last_parsed_at: String,
}
