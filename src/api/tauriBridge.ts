/**
 * Tauri v2 IPC bridge (A5 3-Paper Only) implementing SpinsDesktopAPI.
 */

import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import type {
  AppStateSnapshot,
  ArchiveEntryDTO,
  ArchiveInspectDTO,
  ExportProgressEvent,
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

    saveReportMeta: (reportPeriod: string, issueDate: string, totalSchoolDays: string) =>
      invoke<AppStateSnapshot>('save_report_meta', {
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

    deleteClass: (gradeCode: string, deleteSourceFile: boolean) =>
      invoke<{ ok: boolean; state: AppStateSnapshot; error?: string }>('delete_class', {
        gradeCode,
        deleteSourceFile,
      }),

    resetData: (mode: 'output_only' | 'full') =>
      invoke<AppStateSnapshot>('reset_data', { mode }),

    exportClassPdf: (gradeCode: string, mode: 'class' | 'both', openAfter = false) =>
      invoke<{ ok: boolean; pdfCount: number; pdfPath?: string; state: AppStateSnapshot; error?: string }>(
        'export_class_pdf',
        { gradeCode, mode, openAfter }
      ),

    exportAllClassPdfs: () =>
      invoke<{ ok: boolean; pdfCount: number; state: AppStateSnapshot; error?: string }>(
        'export_all_class_pdfs'
      ),

    exportTargetPdf: (gradeCode: string, studentNo: number | null, openAfter = true) =>
      invoke<{ ok: boolean; pdfPath?: string; state?: AppStateSnapshot; error?: string }>(
        'export_target_pdf',
        { gradeCode, studentNo, openAfter }
      ),

    printReport: (gradeCode: string, studentNo: number | null) =>
      invoke<{ ok: boolean; pdfPath?: string; state?: AppStateSnapshot; error?: string }>(
        'print_report',
        { gradeCode, studentNo }
      ),

    printAllClasses: (levelFilter?: string | null) =>
      invoke<{
        ok: boolean;
        classCount: number;
        pageCount: number;
        pdfPath?: string;
        state: AppStateSnapshot;
        error?: string;
      }>('print_all_classes', { levelFilter: levelFilter ?? null }),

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
