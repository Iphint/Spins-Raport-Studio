import { useState } from 'react';
import type { AppStateSnapshot } from '../shared/types';
import { fmtTime } from '../utils/format';
import { ArchiveIcon, AuditIcon, ClassesIcon, CloudIcon, FolderIcon, SearchIcon, SlidersIcon } from './Icons';

export type ActiveView = 'class' | 'style' | 'folders' | 'drive' | 'archive' | 'audit';

interface SidebarProps {
  state: AppStateSnapshot;
  activeView: ActiveView;
  selectedGrade: string | null;
  searchQuery: string;
  onSearchChange: (q: string) => void;
  onChangeView: (view: ActiveView) => void;
  onSelectClass: (gradeCode: string) => void;
  onAddFolder: () => void;
  onOpenResetModal: () => void;
}

const LEVELS = ['Primary', 'Lower', 'Higher', 'Other'] as const;

export function Sidebar({
  state,
  activeView,
  selectedGrade,
  searchQuery,
  onSearchChange,
  onChangeView,
  onSelectClass,
  onAddFolder,
  onOpenResetModal,
}: SidebarProps) {
  const [dragOver, setDragOver] = useState(false);
  const q = searchQuery.trim().toLowerCase();
  const t = state.auditTotals;
  const lastRun = state.syncRuns[0];

  const grouped = LEVELS.map((lvl) => ({
    level: lvl,
    items: state.classes.filter((c) => {
      if (c.level !== lvl) return false;
      if (!q) return true;
      return (
        c.gradeDisplay.toLowerCase().includes(q) ||
        c.students.some((s) => s.name.toLowerCase().includes(q))
      );
    }),
  })).filter((g) => g.items.length > 0);

  return (
    <aside>
      <nav className="side-nav" aria-label="Workspace Navigation">
        <button
          className={`nav-item ${activeView === 'class' ? 'active' : ''}`}
          onClick={() => onChangeView('class')}
        >
          <span className="nav-left">
            <ClassesIcon />
            <span>Classes</span>
          </span>
          <span className="nav-count">{t.totalClasses}</span>
        </button>

        <button
          className={`nav-item ${activeView === 'style' ? 'active' : ''}`}
          onClick={() => onChangeView('style')}
        >
          <span className="nav-left">
            <SlidersIcon />
            <span>Report Style</span>
          </span>
          {Object.keys(state.reportStyle?.classOverrides ?? {}).length > 0 && (
            <span className="nav-count" title="Custom per-class overrides active">
              {Object.keys(state.reportStyle.classOverrides).length}
            </span>
          )}
        </button>

        <button
          className={`nav-item ${activeView === 'folders' ? 'active' : ''}`}
          onClick={() => onChangeView('folders')}
        >
          <span className="nav-left">
            <FolderIcon />
            <span>Folders &amp; Sync</span>
          </span>
          <span className="nav-count">{state.sourceFolders.length}</span>
        </button>

        <button
          className={`nav-item ${activeView === 'drive' ? 'active' : ''}`}
          onClick={() => onChangeView('drive')}
        >
          <span className="nav-left">
            <CloudIcon />
            <span>Drive Source</span>
          </span>
          {(state.driveSources?.sources?.length ?? 0) > 0 && (
            <span className="nav-count" title="Attached Google Drive live sources">
              {state.driveSources.sources.length}
            </span>
          )}
        </button>

        <button
          className={`nav-item ${activeView === 'archive' ? 'active' : ''}`}
          onClick={() => onChangeView('archive')}
        >
          <span className="nav-left">
            <ArchiveIcon />
            <span>Archive</span>
          </span>
          <span className="nav-count">{state.archives.length}</span>
        </button>

        <button
          className={`nav-item ${activeView === 'audit' ? 'active' : ''}`}
          onClick={() => onChangeView('audit')}
        >
          <span className="nav-left">
            <AuditIcon />
            <span>Data Audit</span>
          </span>
          {t.errors > 0 && <span className="err-count">{t.errors}</span>}
        </button>
      </nav>

      <div className="side-top">
        <div className="search-wrap">
          <SearchIcon />
          <input
            className="search-input"
            type="text"
            placeholder="Search student or grade..."
            value={searchQuery}
            onChange={(e) => onSearchChange(e.target.value)}
          />
        </div>
        <div
          className={`drop-compact ${dragOver ? 'dragover' : ''}`}
          onClick={onAddFolder}
          onDragOver={(e) => {
            e.preventDefault();
            setDragOver(true);
          }}
          onDragLeave={() => setDragOver(false)}
          onDrop={(e) => {
            e.preventDefault();
            setDragOver(false);
          }}
        >
          Drop Consolidation folder or .xlsx
        </div>
      </div>

      <div className="class-list">
        {grouped.length === 0 ? (
          <div style={{ padding: 14, color: '#94a3b8', fontSize: 12 }}>
            {state.sourceFolders.length === 0
              ? 'Add a Consolidation folder to start'
              : 'No matching classes'}
          </div>
        ) : (
          grouped.map((g) => (
            <div key={g.level}>
              <div className="grp-lbl">{g.level}</div>
              {g.items.map((c) => {
                const hasIncomplete = c.students.some((s) => s.assessed < s.totalSubjects);
                const dotCls =
                  c.errorCount > 0 ? 'err' : hasIncomplete || c.warningCount > 0 ? 'warn' : 'ok';
                const isAct = activeView === 'class' && c.gradeCode === selectedGrade;
                return (
                  <div
                    key={c.gradeCode}
                    className={`cls-item ${isAct ? 'active' : ''}`}
                    onClick={() => onSelectClass(c.gradeCode)}
                  >
                    <span>{c.gradeDisplay}</span>
                    <span className="cls-right">
                      {c.students.length}
                      <span className={`dot ${dotCls}`} />
                    </span>
                  </div>
                );
              })}
            </div>
          ))
        )}
      </div>

      <div className="side-foot">
        <div className="status-line">
          {lastRun
            ? `${fmtTime(lastRun.finishedAt)} · ${lastRun.summary}`
            : `Output: ${state.outputDir ?? ''}`}
        </div>
        <button
          className="foot-reset-btn"
          title="Reset generated reports or clear all recorded folders to upload again"
          onClick={onOpenResetModal}
        >
          Reset Data
        </button>
      </div>
    </aside>
  );
}
