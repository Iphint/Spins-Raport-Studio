/** Live A5 Report Preview modal, Yes/No Confirm modal, Reset modal, and Archive Inspector modal. */

import { api, store } from '../state';
import { esc, fmtTime, showToast } from '../utils/dom';

export interface ConfirmOptions {
  title: string;
  message: string;
  detail?: string;
  confirmLabel?: string;
  cancelLabel?: string;
  danger?: boolean;
}

/**
 * Reliable cross-platform Yes/No confirmation dialog (replaces browser window.confirm
 * which WKWebView/Tauri v2 suppresses).
 */
export function confirmAction(opts: ConfirmOptions): Promise<boolean> {
  return new Promise((resolve) => {
    const backdrop = document.getElementById('confirmModal')!;
    const titleEl = document.getElementById('confirmTitle')!;
    const msgEl = document.getElementById('confirmMessage')!;
    const detailEl = document.getElementById('confirmDetail')!;
    const yesBtn = document.getElementById('confirmYesBtn') as HTMLButtonElement;
    const noBtn = document.getElementById('confirmNoBtn') as HTMLButtonElement;
    const closeX = document.getElementById('confirmCloseX') as HTMLButtonElement;

    titleEl.textContent = opts.title;
    msgEl.textContent = opts.message;
    if (opts.detail) {
      detailEl.textContent = opts.detail;
      detailEl.style.display = 'block';
    } else {
      detailEl.textContent = '';
      detailEl.style.display = 'none';
    }

    yesBtn.textContent = opts.confirmLabel ?? 'Yes, Continue';
    noBtn.textContent = opts.cancelLabel ?? 'No, Cancel';
    yesBtn.className = opts.danger === false ? 'btn primary' : 'btn danger-solid';

    const cleanup = (answer: boolean) => {
      backdrop.classList.remove('open');
      yesBtn.removeEventListener('click', onYes);
      noBtn.removeEventListener('click', onNo);
      closeX.removeEventListener('click', onNo);
      backdrop.removeEventListener('click', onBackdrop);
      document.removeEventListener('keydown', onKey);
      resolve(answer);
    };

    const onYes = () => cleanup(true);
    const onNo = () => cleanup(false);
    const onBackdrop = (e: MouseEvent) => {
      if (e.target === backdrop) cleanup(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        cleanup(false);
      }
    };

    yesBtn.addEventListener('click', onYes);
    noBtn.addEventListener('click', onNo);
    closeX.addEventListener('click', onNo);
    backdrop.addEventListener('click', onBackdrop);
    document.addEventListener('keydown', onKey);
    backdrop.classList.add('open');
    noBtn.focus();
  });
}

export async function openPreview(idx: number, gradeCode?: string): Promise<void> {
  const s = store.previewStudents[idx];
  if (!s) return;
  store.previewIndex = idx;
  store.previewGradeCode = gradeCode ?? store.selectedGrade ?? '';
  store.previewStudentNo = s.no;
  store.previewCurrentPath = s.htmlPath;
  document.getElementById('previewTitle')!.textContent =
    `${s.name} — Grade ${store.previewGradeCode} (A5 · 3 Papers)`;
  try {
    const htmlDoc = await api.readReportHtml(s.htmlPath, true);
    const frame = document.getElementById('previewFrame') as HTMLIFrameElement;
    frame.srcdoc = htmlDoc;
    document.getElementById('previewModal')!.classList.add('open');
  } catch (err) {
    showToast(`Could not load preview: ${String(err)}`);
  }
}

export function closePreview(): void {
  document.getElementById('previewModal')!.classList.remove('open');
  (document.getElementById('previewFrame') as HTMLIFrameElement).srcdoc = '';
}

export async function refreshOpenPreviewIfNeeded(): Promise<void> {
  if (document.getElementById('previewModal')?.classList.contains('open') && store.previewCurrentPath) {
    try {
      const freshHtml = await api.readReportHtml(store.previewCurrentPath, true);
      if (freshHtml) {
        (document.getElementById('previewFrame') as HTMLIFrameElement).srcdoc = freshHtml;
      }
    } catch {
      // ignore if file removed
    }
  }
}

export function openResetModal(): void {
  const clsCount = store.state?.classes.length ?? 0;
  const stuCount = store.state?.auditTotals.totalStudents ?? 0;
  document.getElementById('resetSummaryText')!.textContent =
    `Currently loaded: ${clsCount} class(es), ${stuCount} student(s). Choose how you want to reset:`;
  document.getElementById('resetModal')!.classList.add('open');
}

export function closeResetModal(): void {
  document.getElementById('resetModal')!.classList.remove('open');
}

export async function runResetData(mode: 'output_only' | 'full', onAfterReset: () => void): Promise<void> {
  const confirmed = await confirmAction(
    mode === 'full'
      ? {
          title: 'Confirm Full Reset',
          message: 'Are you sure you want to delete workspace Consolidation files and clear ALL data?',
          detail:
            'This removes copied Excel files in <OutputDir>/Consolidation/, clears all generated A5 HTML/PDF reports, and resets settings. Your original external folders and Archives/Backups stay safe.',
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
  if (!confirmed) return;

  const btn = document.getElementById(mode === 'full' ? 'resetFullBtn' : 'resetOutputBtn') as HTMLButtonElement;
  const orig = btn.textContent;
  btn.disabled = true;
  btn.textContent = 'Resetting...';
  try {
    store.state = await api.resetData(mode);
    store.selectedGrade = store.state.classes[0]?.gradeCode ?? null;
    store.activeView = 'class';
    closeResetModal();
    onAfterReset();
    showToast(
      mode === 'full'
        ? 'Full reset complete — add a new Consolidation folder to begin.'
        : 'Output & settings reset cleanly. Rebuilding from Consolidation/...'
    );
    if (mode === 'output_only') {
      store.state = await api.syncNow({ force: true });
      store.selectedGrade = store.state.classes[0]?.gradeCode ?? null;
      onAfterReset();
      showToast('Rebuilt fresh A5 reports from workspace Consolidation/.');
    }
  } finally {
    btn.disabled = false;
    btn.textContent = orig;
  }
}

export async function openArchiveInspector(dbPath: string): Promise<void> {
  try {
    const data = await api.inspectArchive(dbPath);
    document.getElementById('archiveInspectTitle')!.textContent =
      `Archive DB — Academic Year ${data.academicYear} · ${data.termLabel}`;

    const totalStu = data.classes.reduce((sum, c) => sum + c.studentCount, 0);
    const body = document.getElementById('archiveInspectBody')!;
    body.innerHTML = `
      <div class="sig-bar meta-bar" style="align-items:center;justify-content:space-between;">
        <div>
          <strong>Academic Year ${esc(data.academicYear)} &middot; ${esc(data.termLabel)}</strong>
          <div class="setting-desc">
            Saved: ${esc(fmtTime(data.savedAt))} &middot; ${data.classes.length} classes &middot; ${totalStu} students
            ${data.reportPeriod ? ` &middot; Period: (${esc(data.reportPeriod)})` : ''}
            ${data.issueDate ? ` &middot; Date: ${esc(data.issueDate)}` : ''}
          </div>
          <div class="setting-desc"><code>${esc(data.dbPath)}</code></div>
        </div>
      </div>
      ${data.classes
        .map(
          (c) => `
        <div class="panel-card">
          <div class="panel-card-head">
            <h2>${esc(c.gradeDisplay)} (${esc(c.level)}) &middot; ${c.studentCount} students</h2>
            ${c.promotionText ? `<span class="pill-badge">${esc(c.promotionText)}</span>` : ''}
          </div>
          <div class="table-wrap">
            <table>
              <thead>
                <tr>
                  <th class="num">#</th>
                  <th>Student</th>
                  <th class="center">Subjects</th>
                  <th class="num">Avg</th>
                  <th class="center">Grade</th>
                  <th class="num">Attendance</th>
                </tr>
              </thead>
              <tbody>
                ${c.students
                  .map(
                    (s) => `<tr>
                      <td class="num muted" style="width:42px;">${s.no}</td>
                      <td><strong>${esc(s.name)}</strong></td>
                      <td class="center">${s.assessed}/${s.totalSubjects}</td>
                      <td class="num">${esc(s.avg)}</td>
                      <td class="center"><strong>${esc(s.grade)}</strong></td>
                      <td class="num">${esc(s.attendance)}</td>
                    </tr>`
                  )
                  .join('')}
              </tbody>
            </table>
          </div>
        </div>`
        )
        .join('')}`;

    document.getElementById('archiveInspectModal')!.classList.add('open');
  } catch (err) {
    showToast(`Failed opening archive DB: ${String(err)}`);
  }
}

export function closeArchiveInspector(): void {
  document.getElementById('archiveInspectModal')!.classList.remove('open');
}
