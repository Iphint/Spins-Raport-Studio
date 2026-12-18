/** Top bar header & left sidebar navigation/class list rendering. */

import { store } from '../state';
import { esc, fmtTime } from '../utils/dom';

export function renderHeader(): void {
  const state = store.state;
  if (!state) return;
  const t = state.auditTotals;
  const watchTxt = state.autoWatch ? 'Auto-Watch' : 'Watch Paused';
  const dotCls = state.autoWatch ? '' : 'paused';
  document.getElementById('liveMeta')!.innerHTML =
    `<span class="live-dot ${dotCls}"></span> ${watchTxt} &middot; ${t.totalClasses} classes &middot; ${t.totalStudents} students`;

  const syncBtn = document.getElementById('syncBtn') as HTMLButtonElement;
  syncBtn.disabled = state.isSyncing;
  const lbl = syncBtn.querySelector('.btn-lbl');
  if (lbl) lbl.textContent = state.isSyncing ? 'Syncing...' : 'Sync';

  const navClassCount = document.getElementById('navClassCount');
  if (navClassCount) navClassCount.textContent = String(t.totalClasses);
  const navFolderCount = document.getElementById('navFolderCount');
  if (navFolderCount) navFolderCount.textContent = String(state.sourceFolders.length);
  const navArchiveCount = document.getElementById('navArchiveCount');
  if (navArchiveCount) navArchiveCount.textContent = String(state.archives.length);

  const eb = document.getElementById('errBadge')!;
  if (t.errors > 0) {
    eb.textContent = String(t.errors);
    eb.style.display = 'inline';
  } else {
    eb.style.display = 'none';
  }

  document.getElementById('classesNavBtn')?.classList.toggle('active', store.activeView === 'class');
  document.getElementById('foldersNavBtn')?.classList.toggle('active', store.activeView === 'folders');
  document.getElementById('archiveNavBtn')?.classList.toggle('active', store.activeView === 'archive');
  document.getElementById('auditNavBtn')?.classList.toggle('active', store.activeView === 'audit');

  const lastRun = state.syncRuns[0];
  document.getElementById('sideFootText')!.textContent = lastRun
    ? `${fmtTime(lastRun.finishedAt)} · ${lastRun.summary}`
    : `Output: ${state.outputDir}`;
}

export function renderSidebar(onSelectClass: (gradeCode: string) => void): void {
  const state = store.state;
  if (!state) return;
  const q = (document.getElementById('searchInput') as HTMLInputElement).value.trim().toLowerCase();
  const levels = ['Primary', 'Lower', 'Higher', 'Other'];
  let html = '';

  for (const lvl of levels) {
    const group = state.classes.filter((c) => {
      if (c.level !== lvl) return false;
      if (!q) return true;
      return (
        c.gradeDisplay.toLowerCase().includes(q) ||
        c.students.some((s) => s.name.toLowerCase().includes(q))
      );
    });
    if (group.length === 0) continue;
    html += `<div class="grp-lbl">${lvl}</div>`;
    for (const c of group) {
      const hasIncomplete = c.students.some((s) => s.assessed < s.totalSubjects);
      let dotCls = 'ok';
      if (c.errorCount > 0) dotCls = 'err';
      else if (hasIncomplete || c.warningCount > 0) dotCls = 'warn';
      const isAct = store.activeView === 'class' && c.gradeCode === store.selectedGrade;
      html += `<div class="cls-item ${isAct ? 'active' : ''}" data-grade="${esc(c.gradeCode)}">
        <span>${esc(c.gradeDisplay)}</span>
        <span class="cls-right">${c.students.length}<span class="dot ${dotCls}"></span></span>
      </div>`;
    }
  }

  const listEl = document.getElementById('classList')!;
  listEl.innerHTML =
    html ||
    `<div style="padding:14px;color:#94a3b8;font-size:12px;">${
      state.sourceFolders.length === 0 ? 'Add a Consolidation folder to start' : 'No matching classes'
    }</div>`;

  listEl.querySelectorAll<HTMLElement>('.cls-item').forEach((el) => {
    el.addEventListener('click', () => {
      if (el.dataset.grade) onSelectClass(el.dataset.grade);
    });
  });
}
