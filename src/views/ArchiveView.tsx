import { useEffect, useState } from 'react';
import type { TauriDesktopBridge } from '../api/tauriBridge';
import type { ConfirmOptions } from '../components/ConfirmModal';
import type { AppStateSnapshot, ArchiveEntryDTO } from '../shared/types';
import { fmtSize, fmtTime, suggestNextAcademicYear } from '../utils/format';

interface ArchiveViewProps {
  api: TauriDesktopBridge;
  state: AppStateSnapshot;
  onStateChange: (next: AppStateSnapshot) => void;
  onToast: (msg: string) => void;
  onConfirm: (opts: ConfirmOptions) => Promise<boolean>;
  onInspectArchive: (dbPath: string) => Promise<void>;
}

export function ArchiveView({
  api,
  state,
  onStateChange,
  onToast,
  onConfirm,
  onInspectArchive,
}: ArchiveViewProps) {
  const years =
    state.academicYears.length > 0
      ? state.academicYears
      : [state.detectedAcademicYear || '2026 - 2027'];
  const defaultYear = state.detectedAcademicYear || years[0];
  const nextYearSuggestion = suggestNextAcademicYear(years);

  const [newYear, setNewYear] = useState('');
  const [selectedYear, setSelectedYear] = useState(defaultYear);
  const [selectedTerm, setSelectedTerm] = useState<'half_yearly' | 'semester_2'>('half_yearly');
  const [copyReports, setCopyReports] = useState(true);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (!years.includes(selectedYear)) {
      setSelectedYear(defaultYear);
    }
  }, [years, selectedYear, defaultYear]);

  // Group saved archives by Academic Year
  const byYear = new Map<string, { half?: ArchiveEntryDTO; sem2?: ArchiveEntryDTO }>();
  for (const y of years) {
    byYear.set(y, {});
  }
  for (const a of state.archives) {
    const slot = byYear.get(a.academicYear) ?? {};
    if (a.term === 'semester_2') slot.sem2 = a;
    else slot.half = a;
    byYear.set(a.academicYear, slot);
  }
  const sortedYears = Array.from(byYear.entries()).sort((a, b) => b[0].localeCompare(a[0]));

  const handleAddYear = async (raw: string) => {
    const cleaned = raw.trim();
    if (!cleaned) {
      onToast('Please enter an Academic Year (e.g. 2027 - 2028).');
      return;
    }
    const next = await api.addAcademicYear(cleaned);
    onStateChange(next);
    setSelectedYear(cleaned);
    setNewYear('');
    onToast(`Added Academic Year ${cleaned} (ready for Half Yearly & Semester 2 saves).`);
  };

  const handleSaveArchive = async (year: string, term: 'half_yearly' | 'semester_2') => {
    const termLbl = term === 'half_yearly' ? 'Half Yearly' : 'Semester 2';
    const existing = state.archives.find((a) => a.academicYear === year.trim() && a.term === term);
    if (existing) {
      const ok = await onConfirm({
        title: 'Overwrite Existing Archive?',
        message: `Archive for Academic Year ${year} · ${termLbl} already exists.`,
        detail: `Replacing it will update ${existing.dbPath} with your currently synced ${state.classes.length} class(es). Continue?`,
        confirmLabel: 'Yes, Overwrite Archive',
        cancelLabel: 'No, Cancel',
        danger: false,
      });
      if (!ok) return;
    }

    setSaving(true);
    onToast(`Saving SQLite + Excel archive for Academic Year ${year} (${termLbl})...`);
    try {
      const res = await api.saveArchive(year, term, copyReports);
      onStateChange(res.state);
      if (res.ok && res.entry) {
        onToast(
          `Saved archive: ${res.entry.academicYear} · ${res.entry.termLabel} (${res.entry.totalClasses} classes, ${res.entry.totalStudents} students).`
        );
      } else {
        onToast(`Archive failed: ${res.error ?? 'Unknown error'}`);
      }
    } catch (err) {
      onToast(`Archive failed: ${String(err)}`);
    } finally {
      setSaving(false);
    }
  };

  const renderSlot = (
    year: string,
    term: 'half_yearly' | 'semester_2',
    entry?: ArchiveEntryDTO
  ) => {
    const label =
      term === 'half_yearly' ? 'Half Yearly (Semester 1)' : 'Semester 2 (Final / Yearly)';

    if (!entry) {
      return (
        <div className="term-slot empty-slot" key={`${year}-${term}`}>
          <div className="term-slot-top">
            <span className="term-title">{label}</span>
            <span className="term-pill empty">Not Saved</span>
          </div>
          <div className="term-meta">
            Belum ada database SQLite tersimpan untuk {year} ({label}).
          </div>
          <div className="term-actions">
            <button
              className="btn sm primary"
              disabled={saving}
              onClick={() => void handleSaveArchive(year, term)}
            >
              Save Current Data Here
            </button>
          </div>
        </div>
      );
    }

    return (
      <div className="term-slot" key={`${year}-${term}`}>
        <div className="term-slot-top">
          <span className="term-title">{label}</span>
          <span className="term-pill saved">Saved &middot; SQLite + Excel</span>
        </div>
        <div className="term-meta">
          <strong>{entry.totalClasses} classes</strong> &middot;{' '}
          <strong>{entry.totalStudents} students</strong> &middot; DB {fmtSize(entry.dbSizeBytes)}
          <br />
          Saved: {fmtTime(entry.savedAt)}
          {entry.reportPeriod ? ` · ( ${entry.reportPeriod} )` : ''}
          <br />
          <code>{entry.dbPath}</code>
        </div>
        <div className="term-actions">
          <button
            className="btn sm primary"
            onClick={() => void onInspectArchive(entry.dbPath)}
          >
            Inspect Data
          </button>
          <button
            className="btn sm"
            title="Load this archive's Consolidation Excel back into the active workspace"
            onClick={async () => {
              const lbl = `${year} · ${entry.termLabel}`;
              const ok = await onConfirm({
                title: 'Restore Archive to Active Workspace',
                message: `Load "${lbl}" back into your active Consolidation/ workspace?`,
                detail:
                  'This replaces your active workspace Consolidation/ Excel files with the frozen Excel snapshot from this archive and regenerates A5 reports. (All saved Archives remain safe.)',
                confirmLabel: 'Yes, Restore to Workspace',
                cancelLabel: 'No, Cancel',
                danger: true,
              });
              if (!ok) return;
              onToast(`Restoring Consolidation Excel from "${lbl}" and rebuilding A5 reports...`);
              try {
                const res = await api.restoreArchive(entry.folderPath);
                onStateChange(res.state);
                onToast(
                  res.ok
                    ? `Restored ${res.restoredFiles} Excel file(s) from "${lbl}" into active workspace.`
                    : `Restore failed: ${res.error ?? 'Unknown error'}`
                );
              } catch (err) {
                onToast(`Restore failed: ${String(err)}`);
              }
            }}
          >
            Restore
          </button>
          <button className="btn sm" onClick={() => void api.openPath(entry.folderPath)}>
            Open Folder
          </button>
          <button
            className="btn sm danger-ghost"
            onClick={async () => {
              const lbl = `${year} · ${entry.termLabel}`;
              const ok = await onConfirm({
                title: 'Delete Archive Database',
                message: `Are you sure you want to delete archive "${lbl}"?`,
                detail:
                  'This deletes the archived SQLite database and frozen snapshot folder inside Archives/.',
                confirmLabel: 'Yes, Delete Archive',
                cancelLabel: 'No, Cancel',
                danger: true,
              });
              if (!ok) return;
              try {
                onStateChange(await api.deleteArchive(entry.folderPath));
                onToast(`Deleted archive: ${lbl}`);
              } catch (err) {
                onToast(`Delete archive failed: ${String(err)}`);
              }
            }}
          >
            Delete
          </button>
        </div>
      </div>
    );
  };

  return (
    <>
      <div className="main-head">
        <div className="main-head-info">
          <h1>Archive</h1>
          <div className="sub">
            Simpan arsip raport per <strong>Academic Year</strong> (2 database SQLite terpisah:{' '}
            <strong>Half Yearly</strong> &amp; <strong>Semester 2</strong> + snapshot Excel
            Consolidation).
          </div>
        </div>
        <div className="head-actions">
          <button
            className="btn"
            onClick={() => {
              if (state.outputDir) void api.openPath(`${state.outputDir}/Archives`);
            }}
          >
            Open Archives Folder
          </button>
        </div>
      </div>

      <div className="content-scroll">
        {/* Add Academic Year Bar */}
        <div className="sig-bar">
          <span className="sig-bar-tag">Academic Year</span>
          <div className="sig-field narrow" style={{ flex: '1 1 200px' }}>
            <label htmlFor="newYearInput">Add New Academic Year (for specific archive saves)</label>
            <input
              id="newYearInput"
              type="text"
              value={newYear}
              placeholder={`e.g. ${nextYearSuggestion}`}
              onChange={(e) => setNewYear(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === 'Enter') void handleAddYear(newYear);
              }}
            />
          </div>
          <button className="btn primary" onClick={() => void handleAddYear(newYear)}>
            + Add Year
          </button>
          <button
            className="btn"
            title="Auto-add the next academic year"
            onClick={() => void handleAddYear(nextYearSuggestion)}
          >
            + Next Year ({nextYearSuggestion})
          </button>
        </div>

        {/* Save Snapshot Bar */}
        <div className="sig-bar meta-bar">
          <span className="sig-bar-tag">Save Snapshot</span>
          <div className="sig-field narrow" style={{ flex: '0 1 200px' }}>
            <label htmlFor="archYearSelect">Select Academic Year</label>
            <select
              id="archYearSelect"
              className="arch-select"
              value={selectedYear}
              onChange={(e) => setSelectedYear(e.target.value)}
            >
              {sortedYears.map(([y]) => (
                <option key={y} value={y}>
                  Academic Year {y}
                </option>
              ))}
            </select>
          </div>
          <div className="sig-field narrow" style={{ flex: '0 1 200px' }}>
            <label htmlFor="archTermSelect">Semester / Database Slot</label>
            <select
              id="archTermSelect"
              className="arch-select"
              value={selectedTerm}
              onChange={(e) =>
                setSelectedTerm(e.target.value as 'half_yearly' | 'semester_2')
              }
            >
              <option value="half_yearly">Half Yearly (Semester 1)</option>
              <option value="semester_2">Semester 2 (Final / Yearly)</option>
            </select>
          </div>
          <label className="chk-inline" style={{ alignSelf: 'center' }}>
            <input
              type="checkbox"
              checked={copyReports}
              onChange={(e) => setCopyReports(e.target.checked)}
            />
            Also copy A5 HTML/PDFs
          </label>
          <button
            className="btn primary"
            disabled={saving}
            onClick={() => void handleSaveArchive(selectedYear, selectedTerm)}
          >
            {saving ? 'Saving...' : 'Save to Archive'}
          </button>
        </div>

        {/* Academic Year Cards */}
        {sortedYears.map(([year, pair]) => {
          const hasAnyArchive = Boolean(pair.half || pair.sem2);
          const isDetected = year === state.detectedAcademicYear;
          return (
            <div className="year-card" key={year}>
              <div className="year-card-head">
                <h3>
                  Academic Year {year}
                  {isDetected && (
                    <span className="pill-badge" style={{ marginLeft: 8 }}>
                      Active Excel
                    </span>
                  )}
                </h3>
                {!hasAnyArchive && !isDetected ? (
                  <button
                    className="btn sm danger-ghost"
                    onClick={async () => {
                      const ok = await onConfirm({
                        title: 'Remove Academic Year',
                        message: `Remove empty Academic Year "${year}" from the archive list?`,
                        confirmLabel: 'Yes, Remove',
                        cancelLabel: 'No, Cancel',
                        danger: true,
                      });
                      if (!ok) return;
                      onStateChange(await api.removeAcademicYear(year));
                      onToast(`Removed Academic Year ${year}.`);
                    }}
                  >
                    Remove Year
                  </button>
                ) : (
                  <span className="setting-desc" style={{ margin: 0 }}>
                    2 SQLite Term Databases + Excel Snapshot
                  </span>
                )}
              </div>
              <div className="term-grid">
                {renderSlot(year, 'half_yearly', pair.half)}
                {renderSlot(year, 'semester_2', pair.sem2)}
              </div>
            </div>
          );
        })}
      </div>
    </>
  );
}
