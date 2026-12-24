/**
 * Shared TypeScript DTO contracts between the Rust Tauri backend and React JSX frontend.
 */

export type SchoolLevel = 'Primary' | 'Lower' | 'Higher' | 'Other';
export type Severity = 'ERROR' | 'WARNING' | 'INFO';

export interface AuditIssue {
  severity: Severity;
  code: string;
  level: SchoolLevel;
  grade: string;
  fileName: string;
  student: string;
  field: string;
  cell: string;
  rawValue: string;
  message: string;
}

export interface SubjectEntryDTO {
  name: string;
  markValue: number | null;
  markDisplay: string;
  grade: string;
  rawMark: string;
  excelCachedGrade: string;
}

export interface NamedGradeItemDTO {
  name: string;
  grade: string;
}

export interface StudentRecordDTO {
  no: number;
  rowNum: number;
  name: string;
  level: SchoolLevel;
  gradeCode: string;
  gradeDisplay: string;
  schoolName: string;
  academicYear: string;
  reportTitle: string;
  subjects: SubjectEntryDTO[];
  spinsPrograms: NamedGradeItemDTO[];
  extracurriculars: NamedGradeItemDTO[];
  activities: NamedGradeItemDTO[];
  attendance: string;
  attendanceDays: number | null;
  punctuality: string;
  conduct: string;
  neatness: string;
  comment: string;
  subjectsAssessed: number;
  totalSubjects: number;
  totalMarksDisplay: string;
  averageMarksDisplay: string;
  overallGrade: string;
}

export type PaperKey = 'paper1' | 'paper2' | 'paper3';

export interface ReportStyleBase {
  logoSizePx: number;
  headingSizePx: number;
  headingBold: boolean;
  yearSizePx: number;
  yearBold: boolean;
  studentRowSizePx: number;
  studentRowBold: boolean;
  reportTitleSizePx: number;
  reportTitleBold: boolean;
  spinsSubtitleSizePx: number;
  spinsSubtitleBold: boolean;
  periodSizePx: number;
  periodBold: boolean;
  titleToPeriodGapPx: number;
  periodToTableGapPx: number;
  tableFontDeltaPx: number;
  tablePadYDeltaPx: number;
  subjectBold: boolean;
  marksBold: boolean;
  boxFontSizePx: number;
  boxBold: boolean;
  commentsSizePx: number;
  commentsLineHeight: number;
  commentsBold: boolean;
  sigRoleSizePx: number;
  sigRoleBold: boolean;
  sigDateSizePx: number;
  sigDateBold: boolean;
}

export type ReportStylePatch = Partial<ReportStyleBase>;

export interface PaperStyleOverrides {
  paper1?: ReportStylePatch;
  paper2?: ReportStylePatch;
  paper3?: ReportStylePatch;
}

export interface ReportStyleConfig extends ReportStyleBase {
  paperOverrides?: PaperStyleOverrides;
}

export interface ReportStyleStore {
  global: ReportStyleConfig;
  classOverrides: Record<string, ReportStyleConfig>;
}

export interface ResolvedReportOptionsDTO {
  reportTitle?: string;
  spinsSubtitle?: string;
  reportPeriod: string;
  issueDate: string;
  totalSchoolDays: number | null;
  promotionEnabled: boolean;
  promotionText: string;
  style?: ReportStyleConfig;
  subjectModes?: Record<string, string>;
  subjectLabels?: Record<string, string>;
}

export interface ClassReportDataDTO {
  level: SchoolLevel;
  levelSlug: string;
  gradeCode: string;
  gradeSlug: string;
  gradeDisplay: string;
  bundleHtmlPath: string;
  bundlePdfPath: string;
  studentHtmlPaths: string[];
  studentPdfPaths: string[];
  students: StudentRecordDTO[];
  options: ResolvedReportOptionsDTO;
}

export interface HtmlWriteEntry {
  filePath: string;
  html: string;
}

export interface PdfRenderJobDTO {
  html: string;
  pdfPath: string;
  htmlPath: string | null;
  label: string;
}

export interface SourceFolderRecord {
  id: number;
  folderPath: string;
  label: string;
  levelHint: SchoolLevel;
  fileCount: number;
  addedAt: string;
  lastSyncedAt: string | null;
}

export interface SyncRunRecord {
  id: number;
  trigger: string;
  startedAt: string;
  finishedAt: string;
  filesChecked: number;
  filesUpdated: number;
  totalClasses: number;
  totalStudents: number;
  errorsCount: number;
  warningsCount: number;
  status: string;
  summary: string;
}

export interface GradePromotionConfig {
  enabled: boolean;
  text: string;
}

export interface ReportMetaConfig {
  reportTitle: string;
  spinsSubtitle: string;
  reportPeriod: string;
  issueDate: string;
  totalSchoolDays: string;
  gradePromotions: Record<string, GradePromotionConfig>;
  classSubjectModes: Record<string, Record<string, string>>;
  classSubjectLabels: Record<string, Record<string, string>>;
}

export interface DriveSourceRecord {
  id: string;
  url: string;
  label: string;
  kind: 'folder' | 'spreadsheet' | 'file' | string;
  levelHint: SchoolLevel;
  addedAt: string;
  lastSyncedAt: string | null;
  lastFileCount: number;
  lastStatus: string;
}

export interface DriveSourcesStateDTO {
  sources: DriveSourceRecord[];
  includeDriveOnSync: boolean;
  lastSyncAt: string | null;
  lastSyncSummary: string;
}

export interface DriveSyncResult {
  ok: boolean;
  filesDownloaded: number;
  filesSkipped?: number;
  updatedGrades?: string[];
  warnings: string[];
  state: AppStateSnapshot;
  error?: string;
}

export interface StudentSummaryDTO {
  no: number;
  name: string;
  assessed: number;
  totalSubjects: number;
  avg: string;
  grade: string;
  attendance: string;
  attendanceDays: number | null;
  hasComment: boolean;
  htmlPath: string;
  pdfPath: string;
  pdfExists: boolean;
}

export interface ClassSummaryDTO {
  level: SchoolLevel;
  levelSlug: string;
  gradeCode: string;
  gradeSlug: string;
  gradeDisplay: string;
  fileName: string;
  sourceFilePath: string;
  folderPath: string;
  bundleHtmlPath: string;
  bundlePdfPath: string;
  bundlePdfExists: boolean;
  promotionEnabled: boolean;
  promotionText: string;
  defaultPromotionText: string;
  errorCount: number;
  warningCount: number;
  subjects?: string[];
  students: StudentSummaryDTO[];
}

export interface ArchiveEntryDTO {
  id: string;
  academicYear: string;
  term: 'half_yearly' | 'semester_2';
  termLabel: string;
  dbPath: string;
  folderPath: string;
  savedAt: string;
  totalClasses: number;
  totalStudents: number;
  reportPeriod: string;
  issueDate: string;
  dbSizeBytes: number;
  hasReportsCopy: boolean;
}

export interface ArchiveInspectStudentDTO {
  no: number;
  name: string;
  assessed: number;
  totalSubjects: number;
  avg: string;
  grade: string;
  attendance: string;
  commentPreview: string;
}

export interface ArchiveInspectClassDTO {
  level: string;
  gradeCode: string;
  gradeDisplay: string;
  studentCount: number;
  promotionText: string;
  students: ArchiveInspectStudentDTO[];
}

export interface ArchiveInspectDTO {
  academicYear: string;
  termLabel: string;
  savedAt: string;
  reportPeriod: string;
  issueDate: string;
  dbPath: string;
  classes: ArchiveInspectClassDTO[];
}

export interface AppAssetsDTO {
  logoDarkDataUri: string;
  logoSealDataUri: string;
  logoItStaffDataUri?: string;
  corsivaFontFaceCss: string;
}

export interface AppStateSnapshot {
  outputDir: string | null;
  autoWatch: boolean;
  autoPdfOnSync: boolean;
  isSyncing: boolean;
  needsTemplateRefresh: boolean;
  lastUpdatedGrades?: string[];
  openExcelFiles: string[];
  inferredSchoolDays: number | null;
  detectedAcademicYear: string;
  academicYears: string[];
  reportMeta: ReportMetaConfig;
  reportStyle: ReportStyleStore;
  driveSources: DriveSourcesStateDTO;
  sourceFolders: SourceFolderRecord[];
  classes: ClassSummaryDTO[];
  syncRuns: SyncRunRecord[];
  archives: ArchiveEntryDTO[];
  auditTotals: {
    totalClasses: number;
    totalStudents: number;
    errors: number;
    warnings: number;
    emptyMarks: number;
    emptyComments: number;
    emptyAttendance: number;
  };
  issues: AuditIssue[];
  assets: AppAssetsDTO;
}

export interface ExportProgressEvent {
  stage: string;
  current: number;
  total: number;
  message: string;
}

export interface RenderedPdfResult {
  ok: boolean;
  pdfPath?: string;
  pageCount: number;
  usedHtmlFallback: boolean;
  state: AppStateSnapshot;
  error?: string;
}

export interface BatchPdfResult {
  ok: boolean;
  pdfCount: number;
  pageCount: number;
  pdfPath?: string;
  state: AppStateSnapshot;
  error?: string;
}

export interface SpinsDesktopAPI {
  getState: () => Promise<AppStateSnapshot>;
  pickOutputDir: () => Promise<{ ok: boolean; outputDir: string | null; error?: string }>;
  setOutputDir: (dirPath: string) => Promise<{ ok: boolean; outputDir: string | null; error?: string }>;
  addSourceFolderDialog: () => Promise<{ ok: boolean; added: number; state: AppStateSnapshot; error?: string }>;
  addDroppedPaths: (paths: string[]) => Promise<{ ok: boolean; added: number; state: AppStateSnapshot; error?: string }>;
  removeSourceFolder: (id: number) => Promise<AppStateSnapshot>;
  syncNow: (opts?: { force?: boolean; exportPdf?: boolean }) => Promise<AppStateSnapshot>;
  setPreferences: (prefs: { autoWatch?: boolean; autoPdfOnSync?: boolean }) => Promise<AppStateSnapshot>;
  saveReportMeta: (
    reportTitle: string,
    reportPeriod: string,
    issueDate: string,
    totalSchoolDays: string,
    spinsSubtitle?: string
  ) => Promise<AppStateSnapshot>;
  saveGradePromotion: (gradeCode: string, enabled: boolean, text?: string) => Promise<AppStateSnapshot>;
  saveAllPromotions: (enabled: boolean) => Promise<AppStateSnapshot>;
  saveGlobalReportStyle: (style: ReportStyleConfig, clearOverrides?: boolean) => Promise<AppStateSnapshot>;
  saveClassReportStyle: (gradeCode: string, style: ReportStyleConfig | null) => Promise<AppStateSnapshot>;
  resetReportStyle: (gradeCode?: string | null) => Promise<AppStateSnapshot>;
  saveClassSubjectMode: (gradeCode: string, subjectName: string, mode: 'core' | 'non_core') => Promise<AppStateSnapshot>;
  saveClassSubjectLabel: (gradeCode: string, subjectName: string, customLabel: string) => Promise<AppStateSnapshot>;
  resetClassSubjectModes: (gradeCode: string) => Promise<AppStateSnapshot>;
  addDriveSource: (
    url: string,
    label: string,
    levelHint?: SchoolLevel,
    syncImmediately?: boolean
  ) => Promise<DriveSyncResult>;
  removeDriveSource: (id: string) => Promise<AppStateSnapshot>;
  syncDriveSources: (sourceId?: string | null, force?: boolean) => Promise<DriveSyncResult>;
  setIncludeDriveOnSync: (enabled: boolean) => Promise<AppStateSnapshot>;
  attachLiveDriveFolderDialog: () => Promise<{
    ok: boolean;
    added: number;
    state: AppStateSnapshot;
    error?: string;
  }>;
  openExternalUrl: (url: string) => Promise<{ ok: boolean; error?: string }>;
  deleteClass: (gradeCode: string, deleteSourceFile: boolean) => Promise<{ ok: boolean; state: AppStateSnapshot; error?: string }>;
  resetData: (mode: 'output_only' | 'full') => Promise<AppStateSnapshot>;

  // Fully JSX Report Data & Headless PDF Bridge
  getClassReportData: (gradeCode: string) => Promise<ClassReportDataDTO>;
  getAllReportData: (levelFilter?: string | null) => Promise<ClassReportDataDTO[]>;
  resolveOrderedPdfPath: (levelFilter?: string | null) => Promise<{ pdfPath: string; htmlPath: string }>;
  writeRenderedHtmlFiles: (files: HtmlWriteEntry[]) => Promise<number>;
  exportRenderedPdf: (
    html: string,
    pdfPath: string,
    htmlPath: string | null,
    label: string,
    openAfter?: boolean
  ) => Promise<RenderedPdfResult>;
  exportRenderedPdfBatch: (
    jobs: PdfRenderJobDTO[],
    openFirstPath?: string | null
  ) => Promise<BatchPdfResult>;

  exportClassZip: (
    levelSlug: string,
    gradeSlug: string
  ) => Promise<{ ok: boolean; zipPath?: string; error?: string }>;
  addAcademicYear: (year: string) => Promise<AppStateSnapshot>;
  removeAcademicYear: (year: string) => Promise<AppStateSnapshot>;
  saveArchive: (
    academicYear: string,
    term: 'half_yearly' | 'semester_2',
    includeReportsCopy: boolean
  ) => Promise<{ ok: boolean; entry?: ArchiveEntryDTO; state: AppStateSnapshot; error?: string }>;
  inspectArchive: (dbPath: string) => Promise<ArchiveInspectDTO>;
  restoreArchive: (folderPath: string) => Promise<{ ok: boolean; restoredFiles: number; state: AppStateSnapshot; error?: string }>;
  deleteArchive: (folderPath: string) => Promise<AppStateSnapshot>;
  openPath: (targetPath: string) => Promise<{ ok: boolean; error?: string }>;
  readReportHtml: (filePath: string, hideToolbar?: boolean) => Promise<string>;
  onStateUpdated: (cb: (state: AppStateSnapshot) => void) => () => void;
  onProgress: (cb: (ev: ExportProgressEvent) => void) => () => void;
}
