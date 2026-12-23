import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import type {
  AppStateSnapshot,
  ArchiveEntryDTO,
  ArchiveInspectDTO,
  BatchPdfResult,
  ClassReportDataDTO,
  DriveSyncResult,
  ExportProgressEvent,
  HtmlWriteEntry,
  PdfRenderJobDTO,
  RenderedPdfResult,
  ReportStyleConfig,
  SchoolLevel,
  SpinsDesktopAPI,
} from '../shared/types';

export type TauriDesktopBridge = SpinsDesktopAPI & {
  onNativeDrop: (cb: (paths: string[]) => void) => void;
};

export function createTauriApi(): TauriDesktopBridge {
  return {
    getState: () => invoke<AppStateSnapshot>('get_state'),

    pickOutputDir: () =>
      invoke<{ ok: boolean; outputDir: string | null; error?: string }>('pick_output_dir'),

    setOutputDir: (dirPath: string) =>
      invoke<{ ok: boolean; outputDir: string | null; error?: string }>('set_output_dir', {
        dirPath,
      }),

    addSourceFolderDialog: () =>
      invoke<{ ok: boolean; added: number; state: AppStateSnapshot; error?: string }>(
        'add_source_folder_dialog'
      ),

    addDroppedPaths: (paths: string[]) =>
      invoke<{ ok: boolean; added: number; state: AppStateSnapshot; error?: string }>(
        'add_dropped_paths',
        { paths }
      ),

    removeSourceFolder: (id: number) => invoke<AppStateSnapshot>('remove_source_folder', { id }),

    syncNow: (opts?: { force?: boolean; exportPdf?: boolean }) =>
      invoke<AppStateSnapshot>('sync_now', {
        force: opts?.force ?? false,
        exportPdf: opts?.exportPdf,
      }),

    setPreferences: (prefs: { autoWatch?: boolean; autoPdfOnSync?: boolean }) =>
      invoke<AppStateSnapshot>('set_preferences', {
        autoWatch: prefs.autoWatch,
        autoPdfOnSync: prefs.autoPdfOnSync,
      }),

    saveReportMeta: (
      reportTitle: string,
      reportPeriod: string,
      issueDate: string,
      totalSchoolDays: string,
      spinsSubtitle?: string
    ) =>
      invoke<AppStateSnapshot>('save_report_meta', {
        reportTitle,
        spinsSubtitle: spinsSubtitle ?? null,
        reportPeriod,
        issueDate,
        totalSchoolDays,
      }),

    saveGradePromotion: (gradeCode: string, enabled: boolean, text?: string) =>
      invoke<AppStateSnapshot>('save_grade_promotion', {
        gradeCode,
        enabled,
        text: text ?? null,
      }),

    saveAllPromotions: (enabled: boolean) =>
      invoke<AppStateSnapshot>('save_all_promotions', { enabled }),

    saveGlobalReportStyle: (style: ReportStyleConfig, clearOverrides = false) =>
      invoke<AppStateSnapshot>('save_global_report_style', { style, clearOverrides }),

    saveClassReportStyle: (gradeCode: string, style: ReportStyleConfig | null) =>
      invoke<AppStateSnapshot>('save_class_report_style', { gradeCode, style }),

    resetReportStyle: (gradeCode?: string | null) =>
      invoke<AppStateSnapshot>('reset_report_style', { gradeCode: gradeCode ?? null }),

    saveClassSubjectMode: (gradeCode: string, subjectName: string, mode: 'core' | 'non_core') =>
      invoke<AppStateSnapshot>('save_class_subject_mode', { gradeCode, subjectName, mode }),

    saveClassSubjectLabel: (gradeCode: string, subjectName: string, customLabel: string) =>
      invoke<AppStateSnapshot>('save_class_subject_label', {
        gradeCode,
        subjectName,
        customLabel,
      }),

    resetClassSubjectModes: (gradeCode: string) =>
      invoke<AppStateSnapshot>('reset_class_subject_modes', { gradeCode }),

    addDriveSource: (
      url: string,
      label: string,
      levelHint: SchoolLevel = 'Other',
      syncImmediately = true
    ) =>
      invoke<DriveSyncResult>('add_drive_source', {
        url,
        label,
        levelHint,
        syncImmediately,
      }),

    removeDriveSource: (id: string) => invoke<AppStateSnapshot>('remove_drive_source', { id }),

    syncDriveSources: (sourceId?: string | null, force = false) =>
      invoke<DriveSyncResult>('sync_drive_sources', { sourceId: sourceId ?? null, force }),

    setIncludeDriveOnSync: (enabled: boolean) =>
      invoke<AppStateSnapshot>('set_include_drive_on_sync', { enabled }),

    attachLiveDriveFolderDialog: () =>
      invoke<{ ok: boolean; added: number; state: AppStateSnapshot; error?: string }>(
        'attach_live_drive_folder_dialog'
      ),

    openExternalUrl: (url: string) =>
      invoke<{ ok: boolean; error?: string }>('open_external_url', { url }),

    deleteClass: (gradeCode: string, deleteSourceFile: boolean) =>
      invoke<{ ok: boolean; state: AppStateSnapshot; error?: string }>('delete_class', {
        gradeCode,
        deleteSourceFile,
      }),

    resetData: (mode: 'output_only' | 'full') =>
      invoke<AppStateSnapshot>('reset_data', { mode }),

    getClassReportData: (gradeCode: string) =>
      invoke<ClassReportDataDTO>('get_class_report_data', { gradeCode }),

    getAllReportData: (levelFilter?: string | null) =>
      invoke<ClassReportDataDTO[]>('get_all_report_data', {
        levelFilter: levelFilter ?? null,
      }),

    resolveOrderedPdfPath: (levelFilter?: string | null) =>
      invoke<{ pdfPath: string; htmlPath: string }>('resolve_ordered_pdf_path', {
        levelFilter: levelFilter ?? null,
      }),

    writeRenderedHtmlFiles: (files: HtmlWriteEntry[]) =>
      invoke<number>('write_rendered_html_files', { files }),

    exportRenderedPdf: (
      html: string,
      pdfPath: string,
      htmlPath: string | null,
      label: string,
      openAfter = true
    ) =>
      invoke<RenderedPdfResult>('export_rendered_pdf', {
        html,
        pdfPath,
        htmlPath,
        label,
        openAfter,
      }),

    exportRenderedPdfBatch: (jobs: PdfRenderJobDTO[], openFirstPath?: string | null) =>
      invoke<BatchPdfResult>('export_rendered_pdf_batch', {
        jobs,
        openFirstPath: openFirstPath ?? null,
      }),

    exportClassZip: (levelSlug: string, gradeSlug: string) =>
      invoke<{ ok: boolean; zipPath?: string; error?: string }>('export_class_zip', {
        levelSlug,
        gradeSlug,
      }),

    addAcademicYear: (year: string) => invoke<AppStateSnapshot>('add_academic_year', { year }),

    removeAcademicYear: (year: string) =>
      invoke<AppStateSnapshot>('remove_academic_year', { year }),

    saveArchive: (
      academicYear: string,
      term: 'half_yearly' | 'semester_2',
      includeReportsCopy: boolean
    ) =>
      invoke<{ ok: boolean; entry?: ArchiveEntryDTO; state: AppStateSnapshot; error?: string }>(
        'save_archive',
        { academicYear, term, includeReportsCopy }
      ),

    inspectArchive: (dbPath: string) =>
      invoke<ArchiveInspectDTO>('inspect_archive', { dbPath }),

    restoreArchive: (folderPath: string) =>
      invoke<{ ok: boolean; restoredFiles: number; state: AppStateSnapshot; error?: string }>(
        'restore_archive',
        { folderPath }
      ),

    deleteArchive: (folderPath: string) =>
      invoke<AppStateSnapshot>('delete_archive', { folderPath }),

    openPath: (targetPath: string) =>
      invoke<{ ok: boolean; error?: string }>('open_path', { targetPath }),

    readReportHtml: (filePath: string, hideToolbar = false) =>
      invoke<string>('read_report_html', { filePath, hideToolbar }),

    onStateUpdated: (cb: (state: AppStateSnapshot) => void) => {
      let unlisten: (() => void) | null = null;
      void listen<AppStateSnapshot>('spins:state-updated', (ev) => cb(ev.payload)).then((fn) => {
        unlisten = fn;
      });
      return () => {
        if (unlisten) unlisten();
      };
    },

    onProgress: (cb: (ev: ExportProgressEvent) => void) => {
      let unlisten: (() => void) | null = null;
      void listen<ExportProgressEvent>('spins:progress', (ev) => cb(ev.payload)).then((fn) => {
        unlisten = fn;
      });
      return () => {
        if (unlisten) unlisten();
      };
    },

    onNativeDrop: (cb: (paths: string[]) => void) => {
      void getCurrentWebview().onDragDropEvent((event) => {
        if (event.payload.type === 'drop' && event.payload.paths.length > 0) {
          cb(event.payload.paths);
        }
      });
    },
  };
}
