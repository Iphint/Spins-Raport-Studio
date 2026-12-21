export type SchoolLevel = 'Primary' | 'Lower' | 'Higher' | 'Other';

export interface AuditIssue {
  severity: 'ERROR' | 'WARNING' | 'INFO';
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
  reportPeriod: string;
  issueDate: string;
  totalSchoolDays: string;
  gradePromotions: Record<string, GradePromotionConfig>;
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
  students: StudentSummaryDTO[];
}

export interface ArchiveEntryDTO {
  id: string;
  academicYear: string;
  term: string;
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

export interface AppStateSnapshot {
  outputDir: string | null;
  autoWatch: boolean;
  autoPdfOnSync: boolean;
  isSyncing: boolean;
  needsTemplateRefresh: boolean;
  openExcelFiles: string[];
  inferredSchoolDays: number | null;
  detectedAcademicYear: string;
  academicYears: string[];
  reportMeta: ReportMetaConfig;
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
  assets: {
    logoDarkDataUri: string;
  };
}

export interface ExportProgressEvent {
  stage: string;
  current: number;
  total: number;
  message: string;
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
  saveReportMeta: (reportPeriod: string, issueDate: string, totalSchoolDays: string) => Promise<AppStateSnapshot>;
  saveGradePromotion: (gradeCode: string, enabled: boolean, text?: string) => Promise<AppStateSnapshot>;
  saveAllPromotions: (enabled: boolean) => Promise<AppStateSnapshot>;
  deleteClass: (gradeCode: string, deleteSourceFile: boolean) => Promise<{ ok: boolean; state: AppStateSnapshot; error?: string }>;
  resetData: (mode: 'output_only' | 'full') => Promise<AppStateSnapshot>;
  exportClassPdf: (
    gradeCode: string,
    mode: 'class' | 'both',
    openAfter?: boolean
  ) => Promise<{ ok: boolean; pdfCount: number; pdfPath?: string; state: AppStateSnapshot; error?: string }>;
  exportAllClassPdfs: () => Promise<{ ok: boolean; pdfCount: number; state: AppStateSnapshot; error?: string }>;
  exportTargetPdf: (
    gradeCode: string,
    studentNo: number | null,
    openAfter?: boolean
  ) => Promise<{ ok: boolean; pdfPath?: string; state?: AppStateSnapshot; error?: string }>;
  printReport: (
    gradeCode: string,
    studentNo: number | null
  ) => Promise<{ ok: boolean; pdfPath?: string; state?: AppStateSnapshot; error?: string }>;
  printAllClasses: (
    levelFilter?: string | null
  ) => Promise<{
    ok: boolean;
    classCount: number;
    pageCount: number;
    pdfPath?: string;
    state: AppStateSnapshot;
    error?: string;
  }>;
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
  restoreArchive: (
    folderPath: string
  ) => Promise<{ ok: boolean; restoredFiles: number; state: AppStateSnapshot; error?: string }>;
  deleteArchive: (folderPath: string) => Promise<AppStateSnapshot>;
  openPath: (targetPath: string) => Promise<{ ok: boolean; error?: string }>;
  readReportHtml: (filePath: string, hideToolbar?: boolean) => Promise<string>;
  onStateUpdated: (cb: (state: AppStateSnapshot) => void) => () => void;
  onProgress: (cb: (ev: ExportProgressEvent) => void) => () => void;
}
