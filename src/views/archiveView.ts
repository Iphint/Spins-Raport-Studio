/** Archive view: Academic Year manager (+ Add Year / Auto Next Year) & Dual SQLite Term DBs (Half Yearly + Semester 2). */

import type { ArchiveEntryDTO } from '../shared/types';
import { api, store } from '../state';
import { esc, fmtTime, showToast } from '../utils/dom';
import { confirmAction, openArchiveInspector } from './modals';

export interface ArchiveViewCallbacks {
  onRenderAll: () => void;
}

function fmtSize(bytes: number): string {
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
  if (bytes >= 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${bytes} B`;
}

function suggestNextAcademicYear(years: string[]): string {
  let maxStart = 2026;
  for (const y of years) {
    const m = y.match(/(\d{4})/);
    if (m) {
      const n = parseInt(m[1], 10);
      if (n >= maxStart) maxStart = n;
    }
  }
  return `${maxStart + 1} - ${maxStart + 2}`;
}

export function renderArchiveView(cbs: ArchiveViewCallbacks): void {
  const state = store.state;
  if (!state) return;

  const years =
    state.academicYears && state.academicYears.length > 0
      ? state.academicYears
      : [state.detectedAcademicYear || '2026 - 2027'];
  const defaultYear = state.detectedAcademicYear || years[0];
  const nextYearSuggestion = suggestNextAcademicYear(years);

  document.getElementById('mainHead')!.innerHTML = `
    <div class="main-head-info">
      <h1>Archive</h1>
      <div class="sub">Simpan arsip raport per <strong>Academic Year</strong> (2 database SQLite terpisah: <strong>Half Yearly</strong> &amp; <strong>Semester 2</strong> + snapshot Excel Consolidation).</div>
    </div>
    <div class="head-actions">
      <button id="openArchivesDirBtn" class="btn">Open Archives Folder</button>
    </div>`;

  document.getElementById('openArchivesDirBtn')?.addEventListener('click', () => {
    if (state.outputDir) void api.openPath(`${state.outputDir}/Archives`);
  });

  // Group saved archives by Academic Year (including all registered years!)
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

  const renderSlot = (year: string, term: 'half_yearly' | 'semester_2', entry?: ArchiveEntryDTO) => {
    const label = term === 'half_yearly' ? 'Half Yearly (Semester 1)' : 'Semester 2 (Final / Yearly)';
    if (!entry) {
      return `
        <div class="term-slot empty-slot">
          <div class="term-slot-top">
            <span class="term-title">${label}</span>
            <span class="term-pill empty">Not Saved</span>
          </div>
          <div class="term-meta">Belum ada database SQLite tersimpan untuk ${esc(year)} (${label}).</div>
          <div class="term-actions">
            <button class="btn sm primary" data-quick-save-year="${esc(year)}" data-quick-save-term="${term}">Save Current Data Here</button>
          </div>
        </div>`;
    }
    return `
      <div class="term-slot">
        <div class="term-slot-top">
          <span class="term-title">${label}</span>
          <span class="term-pill saved">Saved &middot; SQLite + Excel</span>
        </div>
        <div class="term-meta">
          <strong>${entry.totalClasses} classes</strong> &middot; <strong>${entry.totalStudents} students</strong> &middot; DB ${fmtSize(entry.dbSizeBytes)}<br>
          Saved: ${esc(fmtTime(entry.savedAt))}${entry.reportPeriod ? ` &middot; (${esc(entry.reportPeriod)})` : ''}<br>
          <code>${esc(entry.dbPath)}</code>
        </div>
        <div class="term-actions">
          <button class="btn sm primary" data-inspect-db="${esc(entry.dbPath)}">Inspect Data</button>
          <button class="btn sm" data-restore-arch="${esc(entry.folderPath)}" data-arch-lbl="${esc(`${year} · ${entry.termLabel}`)}" title="Load this archive's Consolidation Excel back into the active workspace">Restore</button>
          <button class="btn sm" data-open-arch="${esc(entry.folderPath)}">Open Folder</button>
          <button class="btn sm danger-ghost" data-del-arch="${esc(entry.folderPath)}" data-del-lbl="${esc(`${year} · ${entry.termLabel}`)}">Delete</button>
        </div>
      </div>`;
  };

  const sortedYears = Array.from(byYear.entries()).sort((a, b) => b[0].localeCompare(a[0]));
  const yearOptionsHtml = sortedYears
    .map(
      ([y]) =>
        `<option value="${esc(y)}" ${y === defaultYear ? 'selected' : ''}>Academic Year ${esc(y)}</option>`
    )
    .join('');

  const yearCardsHtml = sortedYears
    .map(([year, pair]) => {
      const hasAnyArchive = Boolean(pair.half || pair.sem2);
      const isDetected = year === state.detectedAcademicYear;
      const removeBtn =
        !hasAnyArchive && !isDetected
          ? `<button class="btn sm danger-ghost" data-rem-year="${esc(year)}">Remove Year</button>`
          : `<span class="setting-desc" style="margin:0;">2 SQLite Term Databases + Excel Snapshot</span>`;
      return `
      <div class="year-card">
        <div class="year-card-head">
          <h3>Academic Year ${esc(year)} ${isDetected ? '<span class="pill-badge" style="margin-left:6px;">Active Excel</span>' : ''}</h3>
          ${removeBtn}
        </div>
        <div class="term-grid">
          ${renderSlot(year, 'half_yearly', pair.half)}
          ${renderSlot(year, 'semester_2', pair.sem2)}
        </div>
      </div>`;
    })
    .join('');

  const scroll = document.getElementById('contentScroll')!;
  scroll.innerHTML = `
    <div class="sig-bar">
      <span class="sig-bar-tag">Academic Year</span>
      <div class="sig-field narrow" style="flex: 1 1 200px;">
        <label for="newYearInput">Add New Academic Year (for specific archive saves)</label>
        <input id="newYearInput" type="text" placeholder="e.g. ${esc(nextYearSuggestion)}" />
      </div>
      <button id="addYearBtn" class="btn primary">+ Add Year</button>
      <button id="quickNextYearBtn" class="btn" title="Auto-add the next academic year">+ Next Year (${esc(nextYearSuggestion)})</button>
    </div>

    <div class="sig-bar meta-bar">
      <span class="sig-bar-tag">Save Snapshot</span>
      <div class="sig-field narrow" style="flex: 0 1 200px;">
        <label for="archYearSelect">Select Academic Year</label>
        <select id="archYearSelect" class="arch-select">${yearOptionsHtml}</select>
      </div>
      <div class="sig-field narrow" style="flex: 0 1 200px;">
        <label for="archTermSelect">Semester / Database Slot</label>
        <select id="archTermSelect" class="arch-select">
          <option value="half_yearly">Half Yearly (Semester 1)</option>
          <option value="semester_2">Semester 2 (Final / Yearly)</option>
        </select>
      </div>
      <label class="chk-inline" style="align-self:center;">
        <input type="checkbox" id="archCopyReportsChk" checked />
        Also copy A5 HTML/PDFs
      </label>
      <button id="saveArchiveBtn" class="btn primary">Save to Archive</button>
    </div>

    ${yearCardsHtml}`;

  // Add New Academic Year handlers
  const handleAddYear = async (rawYear: string) => {
    const cleaned = rawYear.trim();
    if (!cleaned) {
      showToast('Please enter an Academic Year (e.g. 2027 - 2028).');
      return;
    }
    store.state = await api.addAcademicYear(cleaned);
    cbs.onRenderAll();
    showToast(`Added Academic Year ${cleaned} (ready for Half Yearly & Semester 2 saves).`);
  };

  document.getElementById('addYearBtn')?.addEventListener('click', () => {
    const val = (document.getElementById('newYearInput') as HTMLInputElement).value;
    void handleAddYear(val);
  });
  document.getElementById('newYearInput')?.addEventListener('keydown', (ev) => {
    if ((ev as KeyboardEvent).key === 'Enter') {
      void handleAddYear((ev.currentTarget as HTMLInputElement).value);
    }
  });
  document.getElementById('quickNextYearBtn')?.addEventListener('click', () => {
    void handleAddYear(nextYearSuggestion);
  });

  scroll.querySelectorAll<HTMLButtonElement>('[data-rem-year]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      const y = btn.dataset.remYear;
      if (!y) return;
      const ok = await confirmAction({
        title: 'Remove Academic Year',
        message: `Remove empty Academic Year "${y}" from the archive list?`,
        confirmLabel: 'Yes, Remove',
        cancelLabel: 'No, Cancel',
        danger: true,
      });
      if (!ok) return;
      store.state = await api.removeAcademicYear(y);
      cbs.onRenderAll();
      showToast(`Removed Academic Year ${y}.`);
    });
  });

  // Save Archive handler
  const doSaveArchive = async (year: string, term: 'half_yearly' | 'semester_2') => {
    const copyRep =
      (document.getElementById('archCopyReportsChk') as HTMLInputElement | null)?.checked ?? true;
    const termLbl = term === 'half_yearly' ? 'Half Yearly' : 'Semester 2';
    const existing = state.archives.find((a) => a.academicYear === year.trim() && a.term === term);
    if (existing) {
      const ok = await confirmAction({
        title: 'Overwrite Existing Archive?',
        message: `Archive for Academic Year ${year} · ${termLbl} already exists.`,
        detail: `Replacing it will update ${existing.dbPath} with your currently synced ${state.classes.length} class(es). Continue?`,
        confirmLabel: 'Yes, Overwrite Archive',
        cancelLabel: 'No, Cancel',
        danger: false,
      });
      if (!ok) return;
    }

    showToast(`Saving SQLite + Excel archive for Academic Year ${year} (${termLbl})...`);
    try {
      const res = await api.saveArchive(year, term, copyRep);
      store.state = res.state;
      cbs.onRenderAll();
      if (res.ok && res.entry) {
        showToast(
          `Saved archive: ${res.entry.academicYear} · ${res.entry.termLabel} (${res.entry.totalClasses} classes, ${res.entry.totalStudents} students).`
        );
      } else {
        showToast(`Archive failed: ${res.error ?? 'Unknown error'}`);
      }
    } catch (err) {
      showToast(`Archive failed: ${String(err)}`);
    }
  };

  document.getElementById('saveArchiveBtn')?.addEventListener('click', () => {
    const y = (document.getElementById('archYearSelect') as HTMLSelectElement).value || defaultYear;
    const t = (document.getElementById('archTermSelect') as HTMLSelectElement).value as
      | 'half_yearly'
      | 'semester_2';
    void doSaveArchive(y, t);
  });

  scroll.querySelectorAll<HTMLButtonElement>('[data-quick-save-year]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const y = btn.dataset.quickSaveYear || defaultYear;
      const t = (btn.dataset.quickSaveTerm || 'half_yearly') as 'half_yearly' | 'semester_2';
      void doSaveArchive(y, t);
    });
  });

  scroll.querySelectorAll<HTMLButtonElement>('[data-inspect-db]').forEach((btn) => {
    btn.addEventListener('click', () => {
      if (btn.dataset.inspectDb) void openArchiveInspector(btn.dataset.inspectDb);
    });
  });

  scroll.querySelectorAll<HTMLButtonElement>('[data-restore-arch]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      const fp = btn.dataset.restoreArch;
      const lbl = btn.dataset.archLbl || 'this archive';
      if (!fp) return;
      const ok = await confirmAction({
        title: 'Restore Archive to Active Workspace',
        message: `Load "${lbl}" back into your active Consolidation/ workspace?`,
        detail:
          'This replaces your active workspace Consolidation/ Excel files with the frozen Excel snapshot from this archive and regenerates A5 reports. (All saved Archives remain safe.)',
        confirmLabel: 'Yes, Restore to Workspace',
        cancelLabel: 'No, Cancel',
        danger: true,
      });
      if (!ok) return;
      showToast(`Restoring Consolidation Excel from "${lbl}" and rebuilding A5 reports...`);
      try {
        const res = await api.restoreArchive(fp);
        store.state = res.state;
        cbs.onRenderAll();
        if (res.ok) {
          showToast(`Restored ${res.restoredFiles} Excel file(s) from "${lbl}" into active workspace.`);
        } else {
          showToast(`Restore failed: ${res.error ?? 'Unknown error'}`);
        }
      } catch (err) {
        showToast(`Restore failed: ${String(err)}`);
      }
    });
  });

  scroll.querySelectorAll<HTMLButtonElement>('[data-open-arch]').forEach((btn) => {
    btn.addEventListener('click', () => {
      if (btn.dataset.openArch) void api.openPath(btn.dataset.openArch);
    });
  });

  scroll.querySelectorAll<HTMLButtonElement>('[data-del-arch]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      const fp = btn.dataset.delArch;
      const lbl = btn.dataset.delLbl || 'this archive';
      if (!fp) return;
      const ok = await confirmAction({
        title: 'Delete Archive Database',
        message: `Are you sure you want to delete archive "${lbl}"?`,
        detail: 'This deletes the archived SQLite database and frozen snapshot folder inside Archives/.',
        confirmLabel: 'Yes, Delete Archive',
        cancelLabel: 'No, Cancel',
        danger: true,
      });
      if (!ok) return;
      try {
        store.state = await api.deleteArchive(fp);
        cbs.onRenderAll();
        showToast(`Deleted archive: ${lbl}`);
      } catch (err) {
        showToast(`Delete archive failed: ${String(err)}`);
      }
    });
  });
}
