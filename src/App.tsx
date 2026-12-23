import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { createTauriApi } from './api/tauriBridge';
import { ArchiveInspectModal } from './components/ArchiveInspectModal';
import { ConfirmModal, type ConfirmOptions } from './components/ConfirmModal';
import { PreviewModal } from './components/PreviewModal';
import { ResetModal } from './components/ResetModal';
import { SetupScreen } from './components/SetupScreen';
import { Sidebar, type ActiveView } from './components/Sidebar';
import { Topbar } from './components/Topbar';
import {
  exportTargetPdfFromJsx,
  openStudentHtmlFromJsx,
  printAllClassesFromJsx,
  syncAllHtmlFiles,
} from './reports/jsxReportService';
import type {
  AppStateSnapshot,
  ArchiveInspectDTO,
  ClassReportDataDTO,
  StudentSummaryDTO,
} from './shared/types';
import { ArchiveView } from './views/ArchiveView';
import { AuditView } from './views/AuditView';
import { ClassView } from './views/ClassView';
import { DriveSourceView } from './views/DriveSourceView';
import { FoldersView } from './views/FoldersView';
import { ReportStyleView } from './views/ReportStyleView';

interface PreviewState {
  open: boolean;
  gradeCode: string;
  studentNo: number | null;
  classData: ClassReportDataDTO | null;
}

export function App() {
  const api = useMemo(() => createTauriApi(), []);

  const [state, setState] = useState<AppStateSnapshot | null>(null);
  const [activeView, setActiveView] = useState<ActiveView>('class');
  const [selectedGrade, setSelectedGrade] = useState<string | null>(null);
  const [searchQuery, setSearchQuery] = useState('');
  const [toast, setToast] = useState<string | null>(null);
  const [printingAll, setPrintingAll] = useState(false);

  // Modals
  const [resetOpen, setResetOpen] = useState(false);
  const [inspectData, setInspectData] = useState<ArchiveInspectDTO | null>(null);
  const [confirmState, setConfirmState] = useState<{
    options: ConfirmOptions;
    resolve: (ok: boolean) => void;
  } | null>(null);
  const [preview, setPreview] = useState<PreviewState>({
    open: false,
    gradeCode: '',
    studentNo: null,
    classData: null,
  });
  const previewRef = useRef(preview);
  previewRef.current = preview;

  const showToast = useCallback((msg: string) => setToast(msg), []);

  const confirmAction = useCallback((options: ConfirmOptions): Promise<boolean> => {
    return new Promise((resolve) => {
      setConfirmState({ options, resolve });
    });
  }, []);

  const handleConfirmResolve = useCallback((confirmed: boolean) => {
    setConfirmState((prev) => {
      prev?.resolve(confirmed);
      return null;
    });
  }, []);

  // Keep selectedGrade valid and preserve cached binary assets across lightweight IPC updates
  const applyState = useCallback((next: AppStateSnapshot) => {
    setState((prev) => {
      const mergedAssets =
        next.assets && next.assets.logoSealDataUri
          ? next.assets
          : prev?.assets ?? next.assets;
      return { ...next, assets: mergedAssets };
    });
    setSelectedGrade((cur) => {
      if (cur && next.classes.some((c) => c.gradeCode === cur)) return cur;
      return next.classes[0]?.gradeCode ?? null;
    });
    if (next.openExcelFiles.length > 0) {
      setToast(
        `Excel file open (${next.openExcelFiles.join(', ')}). Press Save (Cmd+S / Ctrl+S) in Excel so reports update automatically.`
      );
    }
  }, []);

  // Bootstrap & live Tauri event listeners
  useEffect(() => {
    let active = true;

    void api.getState().then(async (initial) => {
      if (!active) return;
      applyState(initial);
      if (
        initial.outputDir &&
        initial.sourceFolders.length > 0 &&
        (initial.classes.length === 0 || initial.needsTemplateRefresh)
      ) {
        setToast(
          initial.needsTemplateRefresh
            ? 'Refreshing JSX A5 report templates...'
            : 'Syncing A5 reports from workspace Consolidation/...'
        );
        const synced = await api.syncNow({ force: true });
        if (!active) return;
        applyState(synced);
        if (synced.classes.length > 0) {
          void syncAllHtmlFiles(api, synced.assets).catch(() => {});
        }
        const last = synced.syncRuns[0];
        if (last) setToast(last.summary);
      }
    });

    const unlistenState = api.onStateUpdated((next) => {
      applyState(next);
      // Keep live JSX Preview synced immediately when Excel, Period, Date, or Promotion updates!
      const pv = previewRef.current;
      if (pv.open && pv.gradeCode) {
        void api
          .getClassReportData(pv.gradeCode)
          .then((freshData) => {
            setPreview((cur) =>
              cur.open && cur.gradeCode === pv.gradeCode ? { ...cur, classData: freshData } : cur
            );
          })
          .catch(() => {});
      }
    });

    const unlistenProgress = api.onProgress((ev) => setToast(ev.message));

    api.onNativeDrop(async (paths) => {
      if (!paths.length) return;
      setToast(`Adding ${paths.length} dropped item(s) and syncing...`);
      const res = await api.addDroppedPaths(paths);
      applyState(res.state);
      setActiveView('class');
      if (res.ok && res.state.classes.length > 0) {
        void syncAllHtmlFiles(api, res.state.assets).catch(() => {});
      }
      setToast(
        res.ok
          ? `Copied ${res.added} source(s) into Consolidation/ and synced A5 reports.`
          : `Import failed: ${res.error}`
      );
    });

    return () => {
      active = false;
      unlistenState();
      unlistenProgress();
    };
  }, [api, applyState]);

  const handleAddFolder = useCallback(async () => {
    const res = await api.addSourceFolderDialog();
    if (res.error) {
      showToast(`Add folder error: ${res.error}`);
      return;
    }
    if (res.ok && res.added > 0) {
      applyState(res.state);
      setActiveView('class');
      void syncAllHtmlFiles(api, res.state.assets).catch(() => {});
      showToast(`Copied ${res.added} folder(s) into Consolidation/ and synced A5 reports.`);
    }
  }, [api, applyState, showToast]);

  const handleOpenPreview = useCallback(
    async (students: StudentSummaryDTO[], index: number, gradeCode: string) => {
      const s = students[index];
      if (!s) return;
      try {
        const classData = await api.getClassReportData(gradeCode);
        setPreview({
          open: true,
          gradeCode,
          studentNo: s.no,
          classData,
        });
      } catch (err) {
        showToast(`Could not load JSX preview: ${String(err)}`);
      }
    },
    [api, showToast]
  );

  const handleRunReset = useCallback(
    async (mode: 'output_only' | 'full') => {
      const ok = await confirmAction(
        mode === 'full'
          ? {
              title: 'Confirm Full Reset',
              message:
                'Are you sure you want to delete workspace Consolidation files and clear ALL data?',
              detail:
                'This removes copied Excel files in <OutputDir>/Consolidation/, clears all generated A5 HTML/PDF reports, and resets settings. Your original external folders and Archives stay safe.',
              confirmLabel: 'Yes, Full Reset',
              cancelLabel: 'No, Cancel',
              danger: true,
            }
          : {
              title: 'Confirm Reset Output & Settings',
              message: 'Are you sure you want to reset generated reports and report settings?',
              detail:
                'This clears generated A5 HTML/PDFs and resets Period, Issue Date, School Days, and Next Class toggles, then rebuilds fresh from your workspace Consolidation/ folder.',
              confirmLabel: 'Yes, Reset Output',
              cancelLabel: 'No, Cancel',
              danger: true,
            }
      );
      if (!ok) return;

      const afterReset = await api.resetData(mode);
      applyState(afterReset);
      setActiveView('class');
      setResetOpen(false);
      showToast(
        mode === 'full'
          ? 'Full reset complete — add a new Consolidation folder to begin.'
          : 'Output & settings reset cleanly. Rebuilding from Consolidation/...'
      );
      if (mode === 'output_only') {
        const rebuilt = await api.syncNow({ force: true });
        applyState(rebuilt);
        await syncAllHtmlFiles(api, rebuilt.assets);
        showToast('Rebuilt fresh JSX A5 reports from workspace Consolidation/.');
      }
    },
    [api, applyState, confirmAction, showToast]
  );

  if (!state) {
    return null;
  }

  if (!state.outputDir) {
    return (
      <SetupScreen
        logoUri={state.assets.logoDarkDataUri}
        onPickOutputDir={async () => {
          const res = await api.pickOutputDir();
          if (res.ok) {
            applyState(await api.getState());
            showToast(`Output directory set to ${res.outputDir}`);
          }
        }}
      />
    );
  }

  return (
    <div className="app-shell">
      {/* Embed Monotype Corsiva globally for live JSX Preview */}
      {state.assets.corsivaFontFaceCss && <style>{state.assets.corsivaFontFaceCss}</style>}

      <Topbar
        state={state}
        printingAll={printingAll}
        onAddFolder={() => void handleAddFolder()}
        onPrintAll={async () => {
          setPrintingAll(true);
          showToast('Rendering ordered JSX A5 PDF for ALL classes (Primary -> Lower -> Higher)...');
          try {
            const res = await printAllClassesFromJsx(api, null, state.assets);
            applyState(res.state);
            showToast(
              res.ok && !res.error
                ? res.usedHtmlFallback
                  ? `Opened ordered A5 HTML (${res.classCount} classes) — press Cmd+P / Ctrl+P to print.`
                  : `Opened ordered A5 PDF (${res.classCount} classes, ${res.pageCount} pages) — press Cmd+P / Ctrl+P to print.`
                : `Print All error: ${res.error ?? 'Unknown error'}`
            );
          } catch (err) {
            showToast(`Print All failed: ${String(err)}`);
          } finally {
            setPrintingAll(false);
          }
        }}
        onSync={async () => {
          const hasDrive =
            state.driveSources?.includeDriveOnSync &&
            (state.driveSources?.sources?.length ?? 0) > 0;
          if (hasDrive) {
            showToast('Pulling latest Consolidation updates from Google Drive...');
            const drv = await api.syncDriveSources(null);
            applyState(drv.state);
            if (drv.state.classes.length > 0) {
              void syncAllHtmlFiles(api, drv.state.assets).catch(() => {});
            }
            showToast(
              drv.ok
                ? `Synced ${drv.filesDownloaded} file(s) from Google Drive · ${drv.state.auditTotals.totalClasses} classes ready.`
                : `Drive sync warning: ${drv.error ?? 'Fallback to local sync'}`
            );
            return;
          }
          showToast('Checking managed Consolidation folders for updates...');
          const next = await api.syncNow({ force: false });
          applyState(next);
          if (next.classes.length > 0) {
            void syncAllHtmlFiles(api, next.assets).catch(() => {});
          }
          const last = next.syncRuns[0];
          if (last) showToast(last.summary);
        }}
        onOpenOutput={async () => {
          if (!state.outputDir) return;
          const res = await api.openPath(state.outputDir);
          if (!res.ok && res.error) showToast(`Could not open output directory: ${res.error}`);
        }}
      />

      <div className="workspace">
        <Sidebar
          state={state}
          activeView={activeView}
          selectedGrade={selectedGrade}
          searchQuery={searchQuery}
          onSearchChange={setSearchQuery}
          onChangeView={setActiveView}
          onSelectClass={(gradeCode) => {
            setSelectedGrade(gradeCode);
            setActiveView('class');
          }}
          onAddFolder={() => void handleAddFolder()}
          onOpenResetModal={() => setResetOpen(true)}
        />

        <main>
          {toast && (
            <div className="toast-bar show">
              <span>{toast}</span>
              <button className="btn ghost sm" onClick={() => setToast(null)}>
                Dismiss
              </button>
            </div>
          )}

          {activeView === 'class' && (
            <ClassView
              api={api}
              state={state}
              selectedGrade={selectedGrade}
              searchQuery={searchQuery}
              onStateChange={applyState}
              onToast={showToast}
              onConfirm={confirmAction}
              onAddFolder={handleAddFolder}
              onOpenPreview={(students, idx, gradeCode) =>
                void handleOpenPreview(students, idx, gradeCode)
              }
            />
          )}

          {activeView === 'style' && (
            <ReportStyleView
              api={api}
              state={state}
              selectedGrade={selectedGrade}
              onStateChange={applyState}
              onToast={showToast}
              onConfirm={confirmAction}
            />
          )}

          {activeView === 'folders' && (
            <FoldersView
              api={api}
              state={state}
              onStateChange={applyState}
              onToast={showToast}
              onConfirm={confirmAction}
              onAddFolder={handleAddFolder}
            />
          )}

          {activeView === 'drive' && (
            <DriveSourceView
              api={api}
              state={state}
              onStateChange={applyState}
              onToast={showToast}
              onConfirm={confirmAction}
            />
          )}

          {activeView === 'archive' && (
            <ArchiveView
              api={api}
              state={state}
              onStateChange={applyState}
              onToast={showToast}
              onConfirm={confirmAction}
              onInspectArchive={async (dbPath) => {
                try {
                  setInspectData(await api.inspectArchive(dbPath));
                } catch (err) {
                  showToast(`Failed opening archive DB: ${String(err)}`);
                }
              }}
            />
          )}

          {activeView === 'audit' && <AuditView state={state} searchQuery={searchQuery} />}
        </main>
      </div>

      {/* Modals */}
      <PreviewModal
        open={preview.open}
        classData={preview.classData}
        studentNo={preview.studentNo}
        assets={state.assets}
        onClose={() =>
          setPreview({ open: false, gradeCode: '', studentNo: null, classData: null })
        }
        onSelectStudentNo={(nextNo) =>
          setPreview((cur) => ({ ...cur, studentNo: nextNo }))
        }
        onPrint={async (gradeCode, studentNo) => {
          showToast('Rendering JSX A5 3-Paper PDF for printing...');
          try {
            const res = await exportTargetPdfFromJsx(api, gradeCode, studentNo, true, state.assets);
            applyState(res.state);
            showToast(
              res.ok && !res.error
                ? res.usedHtmlFallback
                  ? 'Opened A5 HTML in browser — press Cmd+P / Ctrl+P to print.'
                  : 'Opened A5 3-Paper PDF in viewer — press Cmd+P / Ctrl+P to print.'
                : `Print failed: ${res.error ?? 'Unknown error'}`
            );
          } catch (err) {
            showToast(`Print failed: ${String(err)}`);
          }
        }}
        onSavePdf={async (gradeCode, studentNo) => {
          try {
            const res = await exportTargetPdfFromJsx(api, gradeCode, studentNo, true, state.assets);
            applyState(res.state);
            showToast(
              res.ok && res.pdfPath && !res.error
                ? `Saved & opened A5 PDF: ${res.pdfPath}`
                : `PDF export failed: ${res.error ?? 'Unknown error'}`
            );
          } catch (err) {
            showToast(`PDF export failed: ${String(err)}`);
          }
        }}
        onOpenHtml={async (gradeCode, studentNo) => {
          const res = await openStudentHtmlFromJsx(api, gradeCode, studentNo, state.assets);
          if (!res.ok && res.error) showToast(`Could not open HTML: ${res.error}`);
        }}
      />

      <ResetModal
        open={resetOpen}
        classCount={state.classes.length}
        studentCount={state.auditTotals.totalStudents}
        onClose={() => setResetOpen(false)}
        onRunReset={handleRunReset}
      />

      <ArchiveInspectModal data={inspectData} onClose={() => setInspectData(null)} />

      <ConfirmModal
        options={confirmState?.options ?? null}
        onResolve={handleConfirmResolve}
      />
    </div>
  );
}
