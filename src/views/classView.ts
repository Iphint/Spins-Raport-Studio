/** Selected class view (A5 3-Paper Only): Print/PDF actions, All Classes meta bar, Next Class bar, and student table. */

import { api, store } from '../state';
import { esc, showToast } from '../utils/dom';
import { renderHeader } from './chrome';
import { confirmAction, openPreview } from './modals';

export interface ClassViewCallbacks {
  onRenderAll: () => void;
  onAddFolder: () => Promise<void>;
}

export function renderClassView(cbs: ClassViewCallbacks): void {
  const state = store.state;
  if (!state) return;
  const cls = state.classes.find((c) => c.gradeCode === store.selectedGrade) ?? state.classes[0];

  if (!cls) {
    document.getElementById('mainHead')!.innerHTML = `
      <div class="main-head-info">
        <h1>No Classes Synced Yet</h1>
        <div class="sub">Output directory: <code>${esc(state.outputDir)}</code></div>
      </div>`;
    document.getElementById('contentScroll')!.innerHTML = `
      <div class="empty-box">
        <h2>Add Consolidation Folders to Generate A5 Reports</h2>
        <p>Select Primary, Lower, or Higher Consolidation folders (or drag-and-drop them into the window). Files are copied into <code>Consolidation/</code> inside your output directory and watched automatically.</p>
        <button id="emptyAddBtn" class="btn primary">Add Consolidation Folder</button>
      </div>`;
    document.getElementById('emptyAddBtn')?.addEventListener('click', () => void cbs.onAddFolder());
    return;
  }

  const q = (document.getElementById('searchInput') as HTMLInputElement).value.trim().toLowerCase();
  const students =
    q && !cls.gradeDisplay.toLowerCase().includes(q)
      ? cls.students.filter((s) => s.name.toLowerCase().includes(q))
      : cls.students;

  store.previewStudents = students;

  document.getElementById('mainHead')!.innerHTML = `
    <div class="main-head-info">
      <h1>${esc(cls.gradeDisplay)}</h1>
      <div class="sub">${esc(cls.level)} &middot; ${cls.students.length} students &middot; <strong>A5 &middot; 3 Papers</strong> &middot; <code>${esc(cls.folderPath)}</code></div>
    </div>
    <div class="head-actions">
      <button id="printClassBtn" class="btn primary" title="Generate 1 ordered A5 PDF containing all students in this class (#01..#N) and open ready to print">Print All (Class)</button>
      <button id="exportClassPdfBtn" class="btn">Export All PDFs</button>
      <button id="openClassPdfBtn" class="btn" title="Open or generate class A5 PDF bundle">${cls.bundlePdfExists ? 'Open Class PDF' : 'Class PDF'}</button>
      <button id="exportZipBtn" class="btn">ZIP</button>
      <button id="editExcelBtn" class="btn" title="Open managed Excel file inside Consolidation/ to edit scores">Edit Excel</button>
      <button id="openClassDirBtn" class="btn">Folder</button>
      <button id="deleteClassBtn" class="btn danger-ghost" title="Delete this class's workspace copy and generated reports">Delete</button>
    </div>`;

  // Print Class -> generates fresh A5 3-Paper PDF via native Typst & opens in PDF viewer ready to print
  document.getElementById('printClassBtn')?.addEventListener('click', async (ev) => {
    const btn = ev.currentTarget as HTMLButtonElement;
    btn.disabled = true;
    btn.textContent = 'Preparing Print...';
    showToast(`Generating fresh A5 3-Paper PDF for ${cls.gradeDisplay} (${cls.students.length * 3} pages)...`);
    try {
      const res = await api.printReport(cls.gradeCode, null);
      if (res.state) store.state = res.state;
      cbs.onRenderAll();
      if (res.ok && !res.error) {
        showToast(`Opened ${cls.gradeDisplay} A5 PDF (${cls.students.length * 3} pages) — press Cmd+P / Ctrl+P to print.`);
      } else {
        showToast(`Print error: ${res.error ?? 'Unknown error'}`);
      }
    } catch (err) {
      showToast(`Print failed: ${String(err)}`);
    } finally {
      btn.disabled = false;
      btn.textContent = 'Print All (Class)';
    }
  });

  // Open Class PDF -> opens existing or generates on the fly via Typst
  document.getElementById('openClassPdfBtn')?.addEventListener('click', async (ev) => {
    const btn = ev.currentTarget as HTMLButtonElement;
    btn.disabled = true;
    const origTxt = btn.textContent;
    btn.textContent = 'Opening PDF...';
    try {
      const res = await api.exportTargetPdf(cls.gradeCode, null, true);
      if (res.state) store.state = res.state;
      cbs.onRenderAll();
      if (res.ok && !res.error) {
        showToast(`Opened class A5 PDF: ${res.pdfPath}`);
      } else {
        showToast(`PDF error: ${res.error ?? 'Unknown error'}`);
      }
    } catch (err) {
      showToast(`PDF error: ${String(err)}`);
    } finally {
      btn.disabled = false;
      btn.textContent = origTxt;
    }
  });

  // Export All PDFs (Class Bundle + every individual student A5 PDF in parallel)
  document.getElementById('exportClassPdfBtn')?.addEventListener('click', async (ev) => {
    const btn = ev.currentTarget as HTMLButtonElement;
    btn.disabled = true;
    btn.textContent = 'Exporting PDFs...';
    showToast(`Exporting A5 3-Paper PDFs (class bundle + ${cls.students.length} students) for ${cls.gradeDisplay}...`);
    try {
      const res = await api.exportClassPdf(cls.gradeCode, 'both', false);
      store.state = res.state;
      cbs.onRenderAll();
      showToast(
        res.ok
          ? `Exported ${res.pdfCount} A5 PDF files for ${cls.gradeDisplay} into PDF_A5/.`
          : `PDF export failed: ${res.error}`
      );
    } catch (err) {
      showToast(`PDF export failed: ${String(err)}`);
    } finally {
      btn.disabled = false;
      btn.textContent = 'Export All PDFs';
    }
  });

  document.getElementById('editExcelBtn')?.addEventListener('click', async () => {
    const res = await api.openPath(cls.sourceFilePath);
    if (res.ok) {
      showToast(`Opened ${cls.fileName} from Consolidation/. Save (Cmd+S / Ctrl+S) to auto-update reports.`);
    } else {
      showToast(`Could not open Excel: ${res.error}`);
    }
  });

  document.getElementById('openClassDirBtn')?.addEventListener('click', async () => {
    const res = await api.openPath(cls.folderPath);
    if (!res.ok && res.error) showToast(`Could not open folder: ${res.error}`);
  });

  document.getElementById('exportZipBtn')?.addEventListener('click', async () => {
    try {
      const res = await api.exportClassZip(cls.levelSlug, cls.gradeSlug);
      if (res.ok && res.zipPath) showToast(`Saved A5 ZIP archive to ${res.zipPath}`);
      else if (res.error) showToast(`ZIP export error: ${res.error}`);
    } catch (err) {
      showToast(`ZIP export error: ${String(err)}`);
    }
  });

  document.getElementById('deleteClassBtn')?.addEventListener('click', async () => {
    const ok = await confirmAction({
      title: `Delete ${cls.gradeDisplay}`,
      message: `Are you sure you want to delete ${cls.gradeDisplay} (${cls.fileName})?`,
      detail:
        'This removes the managed Excel copy from Consolidation/ and deletes its generated A5 HTML/PDF reports. Your original external backup outside the workspace is untouched.',
      confirmLabel: 'Yes, Delete Class',
      cancelLabel: 'No, Cancel',
      danger: true,
    });
    if (!ok) return;
    const res = await api.deleteClass(cls.gradeCode, true);
    store.state = res.state;
    cbs.onRenderAll();
    showToast(res.ok ? `Deleted ${cls.gradeDisplay} from workspace Consolidation/.` : `Delete failed: ${res.error}`);
  });

  const rows = students
    .map((s, idx) => {
      const stCls = s.assessed === 0 ? 'empty' : '';
      const stTxt = s.assessed === 0 ? 'Empty' : `${s.assessed}/${s.totalSubjects}`;
      const pdfCls = s.pdfExists ? 'act-link pdf-ready' : 'act-link';
      return `<tr>
        <td class="num muted" style="width:42px;">${s.no}</td>
        <td><strong>${esc(s.name)}</strong></td>
        <td class="center"><span class="st-text ${stCls}">${stTxt}</span></td>
        <td class="num">${esc(s.avg)}</td>
        <td class="center"><strong>${esc(s.grade)}</strong></td>
        <td class="num">${esc(s.attendance)}</td>
        <td class="num" style="white-space:nowrap;">
          <button class="act-link" data-preview="${idx}">Preview</button>
          <span class="act-sep">&middot;</span>
          <button class="act-link" data-print-stu="${s.no}" data-stu-name="${esc(s.name)}">Print</button>
          <span class="act-sep">&middot;</span>
          <button class="${pdfCls}" data-pdf-stu="${s.no}" data-stu-name="${esc(s.name)}" title="Generate & open 3-page A5 PDF">PDF</button>
          <span class="act-sep">&middot;</span>
          <button class="act-link" data-open="${esc(s.htmlPath)}">HTML</button>
        </td>
      </tr>`;
    })
    .join('');

  const meta = state.reportMeta;
  const autoDaysPh = state.inferredSchoolDays ? `Auto: ${state.inferredSchoolDays}` : 'e.g. 98';
  const promoEntry = meta.gradePromotions[cls.gradeCode];
  const promoOn = Boolean(promoEntry?.enabled);
  const promoTextVal = promoEntry?.text || cls.defaultPromotionText || '';

  const scroll = document.getElementById('contentScroll')!;
  scroll.innerHTML = `
    <div class="sig-bar meta-bar">
      <span class="sig-bar-tag">All Classes</span>
      <div class="sig-field">
        <label for="reportPeriodInput">Report Period (below Title)</label>
        <input id="reportPeriodInput" type="text" value="${esc(meta.reportPeriod)}" placeholder="e.g. June 2026" />
      </div>
      <div class="sig-field">
        <label for="issueDateInput">Principal Issue Date</label>
        <input id="issueDateInput" type="text" value="${esc(meta.issueDate)}" placeholder="e.g. 20 June 2026" />
      </div>
      <div class="sig-field narrow">
        <label for="schoolDaysInput">School Days</label>
        <input id="schoolDaysInput" type="text" inputmode="numeric" value="${esc(meta.totalSchoolDays)}" placeholder="${esc(autoDaysPh)}" />
      </div>
      <button id="saveMetaBtn" class="btn primary">Save</button>
    </div>

    <div class="sig-bar">
      <span class="sig-bar-tag">Next Class</span>
      <button id="promoToggleBtn" class="btn ${promoOn ? 'promo-on' : ''}">
        ${promoOn ? 'Next Class: ON' : 'Next Class: OFF'}
      </button>
      <div class="sig-field">
        <label for="promoTextInput">Promotion Text (${esc(cls.gradeDisplay)} — OFF for Half Yearly)</label>
        <input id="promoTextInput" type="text" value="${esc(promoTextVal)}" placeholder="${esc(cls.defaultPromotionText || 'PROMOTION GRANTED TO GRADE ...')}" ${promoOn ? '' : 'style="opacity:0.55;"'} />
      </div>
      <button id="promoSaveTextBtn" class="btn">Update</button>
      <button id="promoAllOnBtn" class="btn" title="Enable auto Next Class promotion for all classes">All ON</button>
      <button id="promoAllOffBtn" class="btn ghost" title="Disable promotion for all classes (Half Yearly)">All OFF</button>
    </div>

    <div class="panel-card">
      <div class="table-wrap">
        <table>
          <thead>
            <tr>
              <th class="num">#</th>
              <th>Student</th>
              <th class="center">Subjects</th>
              <th class="num">Average</th>
              <th class="center">Grade</th>
              <th class="num">Attendance</th>
              <th class="num">A5 Report</th>
            </tr>
          </thead>
          <tbody>${rows}</tbody>
        </table>
      </div>
    </div>`;

  const saveMetaHandler = async (silent = false) => {
    if (store.metaAutoSaveTimer) {
      clearTimeout(store.metaAutoSaveTimer);
      store.metaAutoSaveTimer = null;
    }
    const btn = document.getElementById('saveMetaBtn') as HTMLButtonElement | null;
    const pEl = document.getElementById('reportPeriodInput') as HTMLInputElement | null;
    const dEl = document.getElementById('issueDateInput') as HTMLInputElement | null;
    const sEl = document.getElementById('schoolDaysInput') as HTMLInputElement | null;
    if (!pEl || !dEl || !sEl) return;
    const pVal = pEl.value.trim();
    const dVal = dEl.value.trim();
    const sVal = sEl.value.trim();
    if (!silent && btn) {
      btn.disabled = true;
      btn.textContent = 'Saving...';
    }
    try {
      store.state = await api.saveReportMeta(pVal, dVal, sVal);
      if (!silent) cbs.onRenderAll();
      else renderHeader();
      const pTxt = pVal ? `(${pVal.replace(/^\(|\)$/g, '')})` : 'blank';
      const dTxt = dVal || 'blank';
      const sdTxt = sVal || (store.state.inferredSchoolDays ? `auto ${store.state.inferredSchoolDays}` : 'auto');
      showToast(`Updated all classes — Period: ${pTxt} · Date: ${dTxt} · School Days: ${sdTxt}`);
    } finally {
      if (!silent && btn) {
        btn.disabled = false;
        btn.textContent = 'Save';
      }
    }
  };

  document.getElementById('saveMetaBtn')?.addEventListener('click', () => void saveMetaHandler(false));
  ['reportPeriodInput', 'issueDateInput', 'schoolDaysInput'].forEach((id) => {
    const el = document.getElementById(id);
    el?.addEventListener('input', () => {
      if (store.metaAutoSaveTimer) clearTimeout(store.metaAutoSaveTimer);
      store.metaAutoSaveTimer = setTimeout(() => void saveMetaHandler(true), 600);
    });
    el?.addEventListener('keydown', (ev) => {
      if ((ev as KeyboardEvent).key === 'Enter') void saveMetaHandler(false);
    });
  });

  const savePromo = async (nextEnabled: boolean) => {
    const tEl = document.getElementById('promoTextInput') as HTMLInputElement | null;
    const text = tEl ? tEl.value.trim() : '';
    store.state = await api.saveGradePromotion(cls.gradeCode, nextEnabled, text);
    cbs.onRenderAll();
    showToast(
      nextEnabled
        ? `Next Class ON for ${cls.gradeDisplay}: ${text || cls.defaultPromotionText}`
        : `Next Class OFF for ${cls.gradeDisplay} (Half Yearly mode)`
    );
  };

  document.getElementById('promoToggleBtn')?.addEventListener('click', () => void savePromo(!promoOn));
  document.getElementById('promoSaveTextBtn')?.addEventListener('click', () => void savePromo(promoOn));
  document.getElementById('promoTextInput')?.addEventListener('keydown', (ev) => {
    if ((ev as KeyboardEvent).key === 'Enter') void savePromo(promoOn);
  });
  document.getElementById('promoAllOnBtn')?.addEventListener('click', async () => {
    showToast('Enabling auto Next Class promotion for all classes...');
    store.state = await api.saveAllPromotions(true);
    cbs.onRenderAll();
    showToast('Next Class promotion ON for all classes (auto Grade N -> N+1).');
  });
  document.getElementById('promoAllOffBtn')?.addEventListener('click', async () => {
    showToast('Disabling Next Class promotion for all classes...');
    store.state = await api.saveAllPromotions(false);
    cbs.onRenderAll();
    showToast('Next Class promotion OFF for all classes (Half Yearly mode).');
  });

  // Student row actions
  scroll.querySelectorAll<HTMLButtonElement>('[data-preview]').forEach((btn) => {
    btn.addEventListener('click', () => void openPreview(Number(btn.dataset.preview), cls.gradeCode));
  });

  scroll.querySelectorAll<HTMLButtonElement>('[data-print-stu]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      const no = Number(btn.dataset.printStu);
      const name = btn.dataset.stuName || `Student #${no}`;
      btn.disabled = true;
      showToast(`Preparing A5 3-Paper PDF for ${name}...`);
      try {
        const res = await api.printReport(cls.gradeCode, no);
        if (res.state) store.state = res.state;
        cbs.onRenderAll();
        if (res.ok && !res.error) {
          showToast(`Opened A5 PDF for ${name} — press Cmd+P / Ctrl+P to print.`);
        } else {
          showToast(`Print error: ${res.error ?? 'Unknown error'}`);
        }
      } catch (err) {
        showToast(`Print failed: ${String(err)}`);
      } finally {
        btn.disabled = false;
      }
    });
  });

  scroll.querySelectorAll<HTMLButtonElement>('[data-pdf-stu]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      const no = Number(btn.dataset.pdfStu);
      const name = btn.dataset.stuName || `Student #${no}`;
      btn.disabled = true;
      showToast(`Generating & opening A5 3-Paper PDF for ${name}...`);
      try {
        const res = await api.exportTargetPdf(cls.gradeCode, no, true);
        if (res.state) store.state = res.state;
        cbs.onRenderAll();
        if (res.ok && !res.error) {
          showToast(`Saved & opened A5 PDF: ${res.pdfPath}`);
        } else {
          showToast(`PDF error: ${res.error ?? 'Unknown error'}`);
        }
      } catch (err) {
        showToast(`PDF failed: ${String(err)}`);
      } finally {
        btn.disabled = false;
      }
    });
  });

  scroll.querySelectorAll<HTMLButtonElement>('[data-open]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      if (!btn.dataset.open) return;
      const res = await api.openPath(btn.dataset.open);
      if (!res.ok && res.error) showToast(`Could not open file: ${res.error}`);
    });
  });
}
