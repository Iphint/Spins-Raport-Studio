import { useState } from 'react';
import type { TauriDesktopBridge } from '../api/tauriBridge';
import type { ConfirmOptions } from '../components/ConfirmModal';
import type { AppStateSnapshot } from '../shared/types';
import {
  exportAllClassPdfsFromJsx,
  exportClassPdfFromJsx,
  exportClassZipFromJsx,
  exportTargetPdfFromJsx,
  printAllClassesFromJsx,
  syncAllHtmlFiles,
} from '../reports/jsxReportService';
import { fmtTime } from '../utils/format';

interface FoldersViewProps {
  api: TauriDesktopBridge;
  state: AppStateSnapshot;
  onStateChange: (next: AppStateSnapshot) => void;
  onToast: (msg: string) => void;
  onConfirm: (opts: ConfirmOptions) => Promise<boolean>;
  onAddFolder: () => Promise<void>;
}

const LEVEL_FILTERS = ['All', 'Primary', 'Lower', 'Higher'] as const;
type LevelFilter = (typeof LEVEL_FILTERS)[number];

export function FoldersView({
  api,
  state,
  onStateChange,
  onToast,
  onConfirm,
  onAddFolder,
}: FoldersViewProps) {
  const [levelFilter, setLevelFilter] = useState<LevelFilter>('All');
  const [exportingAll, setExportingAll] = useState(false);
  const [printingLevel, setPrintingLevel] = useState(false);
  const [busyKey, setBusyKey] = useState<string | null>(null);

  const filteredClasses = state.classes.filter(
    (c) => levelFilter === 'All' || c.level === levelFilter
  );

  return (
    <>
      <div className="main-head">
        <div className="main-head-info">
          <h1>Folders, Export &amp; Sync</h1>
          <div className="sub">
            Export/Print A5 raport per kelas, kelola folder Consolidation, dan pantau riwayat
            sinkronisasi.
          </div>
        </div>
        <div className="head-actions">
          <button
            className="btn"
            onClick={async () => {
              onToast('Rebuilding all JSX A5 3-Paper report cards from managed Consolidation folders...');
              const next = await api.syncNow({ force: true });
              onStateChange(next);
              await syncAllHtmlFiles(api, next.assets);
              onToast('Full JSX A5 rebuild complete.');
            }}
          >
            Force Rebuild All
          </button>
          <button
            className="btn primary"
            disabled={exportingAll || state.classes.length === 0}
            onClick={async () => {
              setExportingAll(true);
              onToast('Exporting JSX A5 3-Paper PDFs for all classes...');
              try {
                const res = await exportAllClassPdfsFromJsx(api, state.assets);
                onStateChange(res.state);
                onToast(
                  res.ok
                    ? `Exported ${res.pdfCount} A5 class PDF files into PDF_A5/.`
                    : `PDF export failed: ${res.error}`
                );
              } catch (err) {
                onToast(`PDF export failed: ${String(err)}`);
              } finally {
                setExportingAll(false);
              }
            }}
          >
            {exportingAll ? 'Exporting All...' : 'Export All Class PDFs'}
          </button>
        </div>
      </div>

      <div className="content-scroll">
        {/* Per-Class Export & Print All Menu */}
        <div className="panel-card">
          <div className="panel-card-head" style={{ flexWrap: 'wrap' }}>
            <h2>Export &amp; Print All per Class ({filteredClasses.length})</h2>
            <div className="head-actions">
              {LEVEL_FILTERS.map((lvl) => (
                <button
                  key={lvl}
                  className={`btn sm ${levelFilter === lvl ? 'active-tab' : ''}`}
                  onClick={() => setLevelFilter(lvl)}
                >
                  {lvl}
                </button>
              ))}
              <button
                className="btn primary sm"
                disabled={printingLevel || filteredClasses.length === 0}
                onClick={async () => {
                  setPrintingLevel(true);
                  const target = levelFilter === 'All' ? null : levelFilter;
                  onToast(
                    `Compiling ordered A5 PDF for ${target ?? 'ALL classes'}...`
                  );
                  try {
                    const res = await printAllClassesFromJsx(api, target, state.assets);
                    onStateChange(res.state);
                    onToast(
                      res.ok && !res.error
                        ? res.usedHtmlFallback
                          ? `Opened ordered A5 HTML (${res.classCount} classes) — press Cmd+P / Ctrl+P to print.`
                          : `Opened ordered A5 PDF (${res.classCount} classes, ${res.pageCount} pages) — press Cmd+P / Ctrl+P to print.`
                        : `Print All error: ${res.error ?? 'Unknown error'}`
                    );
                  } catch (err) {
                    onToast(`Print All failed: ${String(err)}`);
                  } finally {
                    setPrintingLevel(false);
                  }
                }}
              >
                {printingLevel
                  ? 'Preparing...'
                  : `Print ${levelFilter === 'All' ? 'All Classes' : levelFilter} (Ordered)`}
              </button>
            </div>
          </div>
          <div className="table-wrap">
            <table>
              <thead>
                <tr>
                  <th>Class</th>
                  <th>Level</th>
                  <th className="num">Students</th>
                  <th className="center">PDF Status</th>
                  <th className="num">Export / Print Actions</th>
                </tr>
              </thead>
              <tbody>
                {filteredClasses.length === 0 ? (
                  <tr>
                    <td colSpan={5} className="muted">
                      No synced classes yet. Add a Consolidation folder to start.
                    </td>
                  </tr>
                ) : (
                  filteredClasses.map((c) => (
                    <tr key={c.gradeCode}>
                      <td>
                        <strong>{c.gradeDisplay}</strong>
                      </td>
                      <td>{c.level}</td>
                      <td className="num">{c.students.length}</td>
                      <td className="center">
                        <span className={`term-pill ${c.bundlePdfExists ? 'saved' : 'empty'}`}>
                          {c.bundlePdfExists ? 'PDF Ready' : 'Not Exported'}
                        </span>
                      </td>
                      <td className="num" style={{ whiteSpace: 'nowrap' }}>
                        <button
                          className="act-link"
                          disabled={busyKey === `print:${c.gradeCode}`}
                          onClick={async () => {
                            setBusyKey(`print:${c.gradeCode}`);
                            onToast(`Preparing ordered A5 PDF for ${c.gradeDisplay}...`);
                            try {
                              const res = await exportTargetPdfFromJsx(
                                api,
                                c.gradeCode,
                                null,
                                true,
                                state.assets
                              );
                              onStateChange(res.state);
                              onToast(
                                res.ok && !res.error
                                  ? `Opened ${c.gradeDisplay} A5 PDF — press Cmd+P / Ctrl+P to print.`
                                  : `Print error: ${res.error ?? 'Unknown error'}`
                              );
                            } finally {
                              setBusyKey(null);
                            }
                          }}
                        >
                          Print All
                        </button>
                        <span className="act-sep">&middot;</span>
                        <button
                          className="act-link"
                          disabled={busyKey === `exp:${c.gradeCode}`}
                          onClick={async () => {
                            setBusyKey(`exp:${c.gradeCode}`);
                            onToast(
                              `Exporting A5 PDFs (class bundle + all students) for ${c.gradeDisplay}...`
                            );
                            try {
                              const res = await exportClassPdfFromJsx(
                                api,
                                c.gradeCode,
                                'both',
                                false,
                                state.assets
                              );
                              onStateChange(res.state);
                              onToast(
                                res.ok
                                  ? `Exported ${res.pdfCount} A5 PDF files for ${c.gradeDisplay} into PDF_A5/.`
                                  : `Export failed: ${res.error}`
                              );
                            } finally {
                              setBusyKey(null);
                            }
                          }}
                        >
                          Export PDF
                        </button>
                        <span className="act-sep">&middot;</span>
                        <button
                          className="act-link"
                          disabled={busyKey === `open:${c.gradeCode}`}
                          onClick={async () => {
                            setBusyKey(`open:${c.gradeCode}`);
                            try {
                              const res = await exportTargetPdfFromJsx(
                                api,
                                c.gradeCode,
                                null,
                                true,
                                state.assets
                              );
                              onStateChange(res.state);
                              onToast(
                                res.ok && !res.error
                                  ? `Opened ${c.gradeDisplay} A5 PDF.`
                                  : `Open PDF error: ${res.error}`
                              );
                            } finally {
                              setBusyKey(null);
                            }
                          }}
                        >
                          Open PDF
                        </button>
                        <span className="act-sep">&middot;</span>
                        <button
                          className="act-link"
                          disabled={busyKey === `zip:${c.gradeCode}`}
                          onClick={async () => {
                            setBusyKey(`zip:${c.gradeCode}`);
                            try {
                              const res = await exportClassZipFromJsx(
                                api,
                                c.gradeCode,
                                c.levelSlug,
                                c.gradeSlug,
                                state.assets
                              );
                              if (res.ok && res.zipPath) {
                                onToast(`Saved ${c.gradeDisplay} A5 ZIP to ${res.zipPath}`);
                              } else if (res.error) {
                                onToast(`ZIP error: ${res.error}`);
                              }
                            } finally {
                              setBusyKey(null);
                            }
                          }}
                        >
                          ZIP
                        </button>
                      </td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          </div>
        </div>

        {/* Output Directory & Preferences */}
        <div className="panel-card">
          <div className="panel-card-head">
            <h2>Output Directory &amp; Sync Preferences</h2>
          </div>
          <div className="panel-card-body">
            <div className="setting-row">
              <div>
                <div className="setting-title">Output / Workspace Directory</div>
                <div className="setting-desc">
                  <code>{state.outputDir}</code>
                </div>
              </div>
              <div className="head-actions">
                <button
                  className="btn sm"
                  onClick={() => {
                    if (state.outputDir) void api.openPath(state.outputDir);
                  }}
                >
                  Open
                </button>
                <button
                  className="btn sm"
                  onClick={async () => {
                    const res = await api.pickOutputDir();
                    if (res.ok) {
                      onStateChange(await api.getState());
                      onToast(`Output directory updated: ${res.outputDir}`);
                    }
                  }}
                >
                  Change Directory
                </button>
              </div>
            </div>
            <div className="setting-row">
              <div>
                <div className="setting-title">Auto-Watch Managed Consolidation Folders</div>
                <div className="setting-desc">
                  Automatically detect added or updated Excel files inside{' '}
                  <code>Consolidation/</code> and regenerate A5 reports.
                </div>
              </div>
              <label className="chk-inline">
                <input
                  type="checkbox"
                  checked={state.autoWatch}
                  onChange={async (e) => {
                    onStateChange(await api.setPreferences({ autoWatch: e.target.checked }));
                  }}
                />
                Enabled
              </label>
            </div>
            <div className="setting-row">
              <div>
                <div className="setting-title">Auto-Export A5 Class PDF on Sync</div>
                <div className="setting-desc">
                  Automatically generate A5 3-Paper class bundle PDF whenever a workbook changes.
                </div>
              </div>
              <label className="chk-inline">
                <input
                  type="checkbox"
                  checked={state.autoPdfOnSync}
                  onChange={async (e) => {
                    onStateChange(await api.setPreferences({ autoPdfOnSync: e.target.checked }));
                  }}
                />
                Enabled
              </label>
            </div>
          </div>
        </div>

        {/* Managed Consolidation Folders */}
        <div className="panel-card">
          <div className="panel-card-head">
            <h2>Managed Consolidation Folders ({state.sourceFolders.length})</h2>
            <button className="btn primary sm" onClick={() => void onAddFolder()}>
              Add Folder
            </button>
          </div>
          <div
            className="panel-card-body"
            style={{ paddingBottom: 8, paddingTop: 10, borderBottom: '1px solid #f1f3f5' }}
          >
            <div className="setting-desc">
              Uploaded folders are copied into <code>{state.outputDir}/Consolidation/</code>. Edit
              Excel files inside these folders and save (Cmd+S / Ctrl+S) to automatically update
              reports.
            </div>
          </div>
          <div className="table-wrap">
            <table>
              <thead>
                <tr>
                  <th>Folder</th>
                  <th>Level</th>
                  <th>Path</th>
                  <th className="num">Files</th>
                  <th>Last Synced</th>
                  <th className="num">Actions</th>
                </tr>
              </thead>
              <tbody>
                {state.sourceFolders.length === 0 ? (
                  <tr>
                    <td colSpan={6} className="muted">
                      No managed Consolidation folders yet.
                    </td>
                  </tr>
                ) : (
                  state.sourceFolders.map((f) => (
                    <tr key={f.id}>
                      <td>
                        <strong>{f.label}</strong>
                      </td>
                      <td>{f.levelHint}</td>
                      <td className="muted" style={{ fontFamily: 'monospace', fontSize: 11 }}>
                        {f.folderPath}
                      </td>
                      <td className="num">{f.fileCount}</td>
                      <td className="muted">{fmtTime(f.lastSyncedAt)}</td>
                      <td className="num" style={{ whiteSpace: 'nowrap' }}>
                        <button
                          className="act-link"
                          onClick={() => void api.openPath(f.folderPath)}
                        >
                          Open
                        </button>
                        <span className="act-sep">&middot;</span>
                        <button
                          className="act-link"
                          style={{ color: '#dc2626' }}
                          onClick={async () => {
                            const ok = await onConfirm({
                              title: 'Remove Consolidation Folder',
                              message: `Are you sure you want to remove "${f.label}" from workspace?`,
                              detail:
                                'This removes the copied Excel files from <OutputDir>/Consolidation/ and clears its classes from the app. Your original external folder stays safe.',
                              confirmLabel: 'Yes, Remove Folder',
                              cancelLabel: 'No, Cancel',
                              danger: true,
                            });
                            if (!ok) return;
                            onStateChange(await api.removeSourceFolder(f.id));
                            onToast(`Removed folder "${f.label}" from workspace.`);
                          }}
                        >
                          Remove
                        </button>
                      </td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          </div>
        </div>

        {/* Recent Sync History */}
        <div className="panel-card">
          <div className="panel-card-head">
            <h2>Recent Sync History (SQLite)</h2>
          </div>
          <div className="table-wrap">
            <table>
              <thead>
                <tr>
                  <th>Timestamp</th>
                  <th>Trigger</th>
                  <th>Summary</th>
                  <th className="num">Err / Warn</th>
                  <th className="center">Status</th>
                </tr>
              </thead>
              <tbody>
                {state.syncRuns.length === 0 ? (
                  <tr>
                    <td colSpan={5} className="muted">
                      No sync runs yet.
                    </td>
                  </tr>
                ) : (
                  state.syncRuns.map((r) => (
                    <tr key={r.id}>
                      <td className="muted">{fmtTime(r.finishedAt)}</td>
                      <td>{r.trigger}</td>
                      <td>{r.summary}</td>
                      <td className="num">
                        {r.errorsCount} / {r.warningsCount}
                      </td>
                      <td className="center">
                        <span
                          className={`sev-tag ${r.status.toUpperCase() === 'OK' ? 'INFO' : 'ERROR'}`}
                        >
                          {r.status.toUpperCase()}
                        </span>
                      </td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          </div>
        </div>
      </div>
    </>
  );
}
