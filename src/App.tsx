import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { createTauriApi } from './api/tauriBridge';
import { ArchiveInspectModal } from './components/ArchiveInspectModal';
import { ConfirmModal, type ConfirmOptions } from './components/ConfirmModal';
import { PreviewModal } from './components/PreviewModal';
import { ResetModal } from './components/ResetModal';
import { SetupScreen } from './components/SetupScreen';
import { Sidebar, type ActiveView } from './components/Sidebar';
import { Topbar } from './components/Topbar';
import type {
  AppStateSnapshot,
  ArchiveInspectDTO,
  StudentSummaryDTO,
} from './shared/types';
import { ArchiveView } from './views/ArchiveView';
import { AuditView } from './views/AuditView';
import { ClassView } from './views/ClassView';
import { FoldersView } from './views/FoldersView';

interface PreviewState {
  open: boolean;
  gradeCode: string;
  students: StudentSummaryDTO[];
  index: number;
  htmlDoc: string;
  currentPath: string;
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
    students: [],
    index: 0,
    htmlDoc: '',
    currentPath: '',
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

  // Keep selectedGrade valid whenever state.classes changes
  const applyState = useCallback((next: AppStateSnapshot) => {
    setState(next);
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
            ? 'Updating A5 report layout templates...'
            : 'Refreshing A5 reports from workspace Consolidation/...'
        );
        const synced = await api.syncNow({ force: true });
        if (!active) return;
        applyState(synced);
        const last = synced.syncRuns[0];
        if (last) setToast(last.summary);
      }
    });

    const unlistenState = api.onStateUpdated((next) => {
      applyState(next);
      const pv = previewRef.current;
      if (pv.open && pv.currentPath) {
        void api
          .readReportHtml(pv.currentPath, true)
          .then((fresh) => {
            if (fresh) {
              setPreview((cur) => (cur.open ? { ...cur, htmlDoc: fresh } : cur));
            }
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
      showToast(`Copied ${res.added} folder(s) into Consolidation/ and synced A5 reports.`);
    }
  }, [api, applyState, showToast]);

  const handleOpenPreview = useCallback(
    async (students: StudentSummaryDTO[], index: number, gradeCode: string) => {
      const s = students[index];
      if (!s) return;
      try {
        const htmlDoc = await api.readReportHtml(s.htmlPath, true);
        setPreview({
          open: true,
          gradeCode,
          students,
          index,
          htmlDoc,
          currentPath: s.htmlPath,
        });
      } catch (err) {
        showToast(`Could not load preview: ${String(err)}`);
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
        showToast('Rebuilt fresh A5 reports from workspace Consolidation/.');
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
      <Topbar
        state={state}
        printingAll={printingAll}
        onAddFolder={() => void handleAddFolder()}
        onPrintAll={async () => {
          setPrintingAll(true);
          showToast('Compiling ordered A5 PDF for ALL classes (Primary -> Lower -> Higher)...');
          try {
            const res = await api.printAllClasses(null);
            applyState(res.state);
            showToast(
              res.ok && !res.error
                ? `Opened ordered A5 PDF (${res.classCount} classes, ${res.pageCount} pages) — press Cmd+P / Ctrl+P to print.`
                : `Print All error: ${res.error ?? 'Unknown error'}`
            );
          } catch (err) {
            showToast(`Print All failed: ${String(err)}`);
          } finally {
            setPrintingAll(false);
          }
        }}
        onSync={async () => {
          showToast('Checking managed Consolidation folders for updates...');
          const next = await api.syncNow({ force: false });
          applyState(next);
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
        gradeCode={preview.gradeCode}
        students={preview.students}
        index={preview.index}
        htmlDoc={preview.htmlDoc}
        onClose={() =>
          setPreview((cur) => ({ ...cur, open: false, htmlDoc: '', currentPath: '' }))
        }
        onNavigate={(nextIdx) =>
          void handleOpenPreview(preview.students, nextIdx, preview.gradeCode)
        }
        onPrint={async (gradeCode, studentNo) => {
          showToast('Generating A5 3-Paper PDF for printing...');
          try {
            const res = await api.printReport(gradeCode, studentNo);
            if (res.state) applyState(res.state);
            showToast(
              res.ok && !res.error
                ? 'Opened A5 3-Paper PDF in viewer — press Cmd+P / Ctrl+P to print.'
                : `Print failed: ${res.error ?? 'Unknown error'}`
            );
          } catch (err) {
            showToast(`Print failed: ${String(err)}`);
          }
        }}
        onSavePdf={async (gradeCode, studentNo) => {
          try {
            const res = await api.exportTargetPdf(gradeCode, studentNo, true);
            if (res.state) applyState(res.state);
            showToast(
              res.ok && res.pdfPath && !res.error
                ? `Saved & opened A5 PDF: ${res.pdfPath}`
                : `PDF export failed: ${res.error ?? 'Unknown error'}`
            );
          } catch (err) {
            showToast(`PDF export failed: ${String(err)}`);
          }
        }}
        onOpenHtml={async (htmlPath) => {
          const res = await api.openPath(htmlPath);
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

      <ConfirmModal options={confirmState?.options ?? null} onResolve={handleConfirmResolve} />
    </div>
  );
}
