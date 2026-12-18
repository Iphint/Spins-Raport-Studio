/** Centralized reactive UI store & Tauri v2 IPC bridge accessor (A5 3-Paper Only). */

import { createTauriApi } from './api/tauriBridge';
import type { AppStateSnapshot, StudentSummaryDTO } from './shared/types';

export type ActiveView = 'class' | 'folders' | 'archive' | 'audit';

export const api = createTauriApi();

export const store = {
  state: null as AppStateSnapshot | null,
  selectedGrade: null as string | null,
  activeView: 'class' as ActiveView,
  auditFilter: 'ISSUES' as 'ISSUES' | 'ALL',
  previewStudents: [] as StudentSummaryDTO[],
  previewIndex: 0,
  previewGradeCode: '',
  previewStudentNo: 0,
  previewCurrentPath: '',
  metaAutoSaveTimer: null as ReturnType<typeof setTimeout> | null,
};
