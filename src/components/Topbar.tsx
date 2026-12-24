import type { AppStateSnapshot } from '../shared/types';
import { FolderIcon, PlusIcon, PrinterIcon, RefreshIcon } from './Icons';

interface TopbarProps {
  state: AppStateSnapshot;
  printingAll: boolean;
  onAddFolder: () => void;
  onPrintAll: () => void;
  onSync: () => void;
  onOpenOutput: () => void;
}

export function Topbar({
  state,
  printingAll,
  onAddFolder,
  onPrintAll,
  onSync,
  onOpenOutput,
}: TopbarProps) {
  const t = state.auditTotals;
  const watchTxt = state.autoWatch ? 'Auto-Watch' : 'Watch Paused';

  return (
    <header className="topbar">
      <div className="brand">
        {state.assets.logoDarkDataUri && <img src={state.assets.logoDarkDataUri} alt="SpInS" />}
        {state.assets.logoItStaffDataUri && (
          <img
            src={state.assets.logoItStaffDataUri}
            className="brand-it-logo"
            alt="SpInS School IT Staff 2026"
            title="SpInS School IT Staff 2026"
          />
        )}
        <div className="vdiv" />
        <span className="app-name">Report Studio</span>
        <span className="pill-badge">A5 &middot; 3 Papers</span>
        <span className="live-meta">
          <span className={`live-dot ${state.autoWatch ? '' : 'paused'}`} /> {watchTxt} &middot;{' '}
          {t.totalClasses} classes &middot; {t.totalStudents} students
        </span>
      </div>
      <div className="hdr-actions">
        <button className="btn primary" onClick={onAddFolder}>
          <PlusIcon />
          <span>Add Folder</span>
        </button>
        <button
          className="btn"
          disabled={printingAll || state.classes.length === 0}
          onClick={onPrintAll}
          title="Combine all synced classes in order (Primary -> Lower -> Higher) into one ready-to-print A5 PDF"
        >
          <PrinterIcon />
          <span className="btn-lbl">{printingAll ? 'Preparing...' : 'Print All'}</span>
        </button>
        <button className="btn" disabled={state.isSyncing} onClick={onSync}>
          <RefreshIcon />
          <span className="btn-lbl">{state.isSyncing ? 'Syncing...' : 'Sync'}</span>
        </button>
        <button className="btn ghost" onClick={onOpenOutput} title="Open Output Workspace Folder">
          <FolderIcon />
          <span className="hide-sm">Output</span>
        </button>
      </div>
    </header>
  );
}
