/** Empty-Data Guard Data Audit view. */

import { store } from '../state';
import { esc } from '../utils/dom';

export function renderAuditView(): void {
  const state = store.state;
  if (!state) return;
  const t = state.auditTotals;

  document.getElementById('mainHead')!.innerHTML = `
    <div class="main-head-info">
      <h1>Data Audit</h1>
      <div class="sub">Empty-Data Guard active &middot; Empty, dash, and malformed cells remain strictly blank on report cards.</div>
    </div>
    <div class="head-actions">
      <button id="fltIssuesBtn" class="btn ${store.auditFilter === 'ISSUES' ? 'active-tab' : ''}">Errors &amp; Warnings (${t.errors + t.warnings})</button>
      <button id="fltAllBtn" class="btn ${store.auditFilter === 'ALL' ? 'active-tab' : ''}">All Items (${state.issues.length})</button>
    </div>`;

  document.getElementById('fltIssuesBtn')?.addEventListener('click', () => {
    store.auditFilter = 'ISSUES';
    renderAuditView();
  });
  document.getElementById('fltAllBtn')?.addEventListener('click', () => {
    store.auditFilter = 'ALL';
    renderAuditView();
  });

  const q = (document.getElementById('searchInput') as HTMLInputElement).value.trim().toLowerCase();
  const order: Record<string, number> = { ERROR: 0, WARNING: 1, INFO: 2 };
  const list = state.issues
    .filter((i) => store.auditFilter === 'ALL' || i.severity !== 'INFO')
    .filter((i) => !q || `${i.grade} ${i.student} ${i.field} ${i.code} ${i.message}`.toLowerCase().includes(q))
    .sort((a, b) => (order[a.severity] ?? 9) - (order[b.severity] ?? 9));

  const rows =
    list
      .slice(0, 400)
      .map(
        (i) => `<tr>
          <td><span class="sev-tag ${esc(i.severity)}">${esc(i.severity)}</span></td>
          <td><strong>${esc(i.grade)}</strong></td>
          <td>${esc(i.student)}</td>
          <td>${esc(i.field)}</td>
          <td class="muted" style="font-family:monospace;font-size:11.5px;">${esc(i.cell)}</td>
          <td>${esc(i.message)}</td>
        </tr>`
      )
      .join('') || `<tr><td colspan="6" class="muted">No audit items match the current filter.</td></tr>`;

  document.getElementById('contentScroll')!.innerHTML = `
    <div class="audit-stats">
      <span class="c-err"><strong>${t.errors}</strong> Errors</span>
      <span class="c-warn"><strong>${t.warnings}</strong> Warnings</span>
      <span><strong>${t.emptyMarks}</strong> Empty Marks</span>
      <span><strong>${t.emptyComments}</strong> Empty Comments</span>
      <span><strong>${t.emptyAttendance}</strong> Empty Attendance</span>
    </div>
    <div class="panel-card">
      <div class="table-wrap">
        <table>
          <thead><tr><th>Severity</th><th>Grade</th><th>Student</th><th>Field</th><th>Cell</th><th>Details</th></tr></thead>
          <tbody>${rows}</tbody>
        </table>
      </div>
    </div>`;
}
