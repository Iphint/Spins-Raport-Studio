/** Folders, Per-Class Export & Print Menu, Output Directory, Auto-Watch, and Sync History view. */

import { api, store } from '../state';
import { esc, fmtTime, showToast } from '../utils/dom';
import { renderHeader } from './chrome';
import { confirmAction } from './modals';

export interface FoldersViewCallbacks {
  onRenderAll: () => void;
  onAddFolder: () => Promise<void>;
}

let exportLevelFilter: 'All' | 'Primary' | 'Lower' | 'Higher' = 'All';

export function renderFoldersView(cbs: FoldersViewCallbacks): void {
  const state = store.state;
  if (!state) return;

  document.getElementById('mainHead')!.innerHTML = `
    <div class="main-head-info">
      <h1>Folders, Export &amp; Sync</h1>
      <div class="sub">Export/Print A5 raport per kelas, kelola folder Consolidation, dan pantau riwayat sinkronisasi.</div>
    </div>
    <div class="head-actions">
      <button id="forceSyncBtn" class="btn">Force Rebuild All</button>
      <button id="exportAllPdfBtn" class="btn primary">Export All Class PDFs</button>
    </div>`;

  document.getElementById('forceSyncBtn')?.addEventListener('click', async () => {
    showToast('Rebuilding all A5 3-Paper report cards from managed Consolidation folders...');
    store.state = await api.syncNow({ force: true });
    cbs.onRenderAll();
    showToast('Full A5 rebuild complete.');
  });

  document.getElementById('exportAllPdfBtn')?.addEventListener('click', async (ev) => {
    const btn = ev.currentTarget as HTMLButtonElement;
    btn.disabled = true;
    btn.textContent = 'Exporting All...';
    showToast('Exporting A5 3-Paper PDFs for all classes using native Typst engine...');
    try {
      const res = await api.exportAllClassPdfs();
      store.state = res.state;
      cbs.onRenderAll();
      showToast(res.ok ? `Exported ${res.pdfCount} A5 class PDF files into PDF_A5/.` : `PDF export failed: ${res.error}`);
    } catch (err) {
      showToast(`PDF export failed: ${String(err)}`);
    } finally {
      btn.disabled = false;
      btn.textContent = 'Export All Class PDFs';
    }
  });

  const filteredClasses = state.classes.filter(
    (c) => exportLevelFilter === 'All' || c.level === exportLevelFilter
  );

  const exportClassRows =
    filteredClasses
      .map((c) => {
        const pdfBadge = c.bundlePdfExists
          ? `<span class="term-pill saved">PDF Ready</span>`
          : `<span class="term-pill empty">Not Exported</span>`;
        return `<tr>
          <td><strong>${esc(c.gradeDisplay)}</strong></td>
          <td>${esc(c.level)}</td>
          <td class="num">${c.students.length}</td>
          <td class="center">${pdfBadge}</td>
          <td class="num" style="white-space:nowrap;">
            <button class="act-link" data-cls-print="${esc(c.gradeCode)}" data-cls-lbl="${esc(c.gradeDisplay)}">Print All</button>
            <span class="act-sep">&middot;</span>
            <button class="act-link" data-cls-export="${esc(c.gradeCode)}" data-cls-lbl="${esc(c.gradeDisplay)}">Export PDF</button>
            <span class="act-sep">&middot;</span>
            <button class="act-link" data-cls-open-pdf="${esc(c.gradeCode)}" data-cls-lbl="${esc(c.gradeDisplay)}">Open PDF</button>
            <span class="act-sep">&middot;</span>
            <button class="act-link" data-cls-zip-lvl="${esc(c.levelSlug)}" data-cls-zip-grd="${esc(c.gradeSlug)}" data-cls-lbl="${esc(c.gradeDisplay)}">ZIP</button>
          </td>
        </tr>`;
      })
      .join('') || `<tr><td colspan="5" class="muted">No synced classes yet. Add a Consolidation folder to start.</td></tr>`;

  const folderRows =
    state.sourceFolders
      .map(
        (f) => `<tr>
          <td><strong>${esc(f.label)}</strong></td>
          <td>${esc(f.levelHint)}</td>
          <td class="muted" style="font-family:monospace;font-size:11px;">${esc(f.folderPath)}</td>
          <td class="num">${f.fileCount}</td>
          <td class="muted">${esc(fmtTime(f.lastSyncedAt))}</td>
          <td class="num" style="white-space:nowrap;">
            <button class="act-link" data-open-folder="${esc(f.folderPath)}">Open</button>
            <span class="act-sep">&middot;</span>
            <button class="act-link" style="color:#dc2626;" data-remove-folder="${f.id}">Remove</button>
          </td>
        </tr>`
      )
      .join('') || `<tr><td colspan="6" class="muted">No managed Consolidation folders yet.</td></tr>`;

  const syncRows =
    state.syncRuns
      .map(
        (r) => `<tr>
          <td class="muted">${esc(fmtTime(r.finishedAt))}</td>
          <td>${esc(r.trigger)}</td>
          <td>${esc(r.summary)}</td>
          <td class="num">${r.errorsCount} / ${r.warningsCount}</td>
          <td class="center"><span class="sev-tag ${r.status.toUpperCase() === 'OK' ? 'INFO' : 'ERROR'}">${esc(r.status.toUpperCase())}</span></td>
        </tr>`
      )
      .join('') || `<tr><td colspan="5" class="muted">No sync runs yet.</td></tr>`;

  const levelBtns = (['All', 'Primary', 'Lower', 'Higher'] as const)
    .map(
      (lvl) =>
        `<button class="btn sm ${exportLevelFilter === lvl ? 'active-tab' : ''}" data-exp-filter="${lvl}">${lvl}</button>`
    )
    .join('');

  const scroll = document.getElementById('contentScroll')!;
  scroll.innerHTML = `
    <div class="panel-card">
      <div class="panel-card-head" style="flex-wrap:wrap;">
        <h2>Export &amp; Print All per Class (${filteredClasses.length})</h2>
        <div class="head-actions">
          ${levelBtns}
          <button class="btn primary sm" data-print-level="${exportLevelFilter === 'All' ? 'all' : exportLevelFilter}">
            Print ${exportLevelFilter === 'All' ? 'All Classes' : exportLevelFilter} (Ordered)
          </button>
        </div>
      </div>
      <div class="table-wrap">
        <table>
          <thead>
            <tr>
              <th>Class</th>
              <th>Level</th>
              <th class="num">Students</th>
              <th class="center">PDF Status</th>
              <th class="num">Export / Print Actions</th>
            </tr>
          </thead>
          <tbody>${exportClassRows}</tbody>
        </table>
      </div>
    </div>

    <div class="panel-card">
      <div class="panel-card-head">
        <h2>Output Directory &amp; Sync Preferences</h2>
      </div>
      <div class="panel-card-body">
        <div class="setting-row">
          <div>
            <div class="setting-title">Output / Workspace Directory</div>
            <div class="setting-desc"><code>${esc(state.outputDir)}</code></div>
          </div>
          <div class="head-actions">
            <button id="openOutSetBtn" class="btn sm">Open</button>
            <button id="changeOutBtn" class="btn sm">Change Directory</button>
          </div>
        </div>
        <div class="setting-row">
          <div>
            <div class="setting-title">Auto-Watch Managed Consolidation Folders</div>
            <div class="setting-desc">Automatically detect added or updated Excel files inside <code>Consolidation/</code> and regenerate A5 reports.</div>
          </div>
          <label class="chk-inline"><input type="checkbox" id="autoWatchChk" ${state.autoWatch ? 'checked' : ''} /> Enabled</label>
        </div>
        <div class="setting-row">
          <div>
            <div class="setting-title">Auto-Export A5 Class PDF on Sync</div>
            <div class="setting-desc">Automatically generate A5 3-Paper class bundle PDF whenever a workbook changes.</div>
          </div>
          <label class="chk-inline"><input type="checkbox" id="autoPdfChk" ${state.autoPdfOnSync ? 'checked' : ''} /> Enabled</label>
        </div>
      </div>
    </div>

    <div class="panel-card">
      <div class="panel-card-head">
        <h2>Managed Consolidation Folders (${state.sourceFolders.length})</h2>
        <button id="addFolderInlineBtn" class="btn primary sm">Add Folder</button>
      </div>
      <div class="panel-card-body" style="padding-bottom:8px;padding-top:10px;border-bottom:1px solid #f1f3f5;">
        <div class="setting-desc">Uploaded folders are copied into <code>${esc(state.outputDir)}/Consolidation/</code>. Edit Excel files inside these folders and save (Cmd+S / Ctrl+S) to automatically update reports.</div>
      </div>
      <div class="table-wrap">
        <table>
          <thead>
            <tr><th>Folder</th><th>Level</th><th>Path</th><th class="num">Files</th><th>Last Synced</th><th class="num">Actions</th></tr>
          </thead>
          <tbody>${folderRows}</tbody>
        </table>
      </div>
    </div>

    <div class="panel-card">
      <div class="panel-card-head"><h2>Recent Sync History (SQLite)</h2></div>
      <div class="table-wrap">
        <table>
          <thead>
            <tr><th>Timestamp</th><th>Trigger</th><th>Summary</th><th class="num">Err / Warn</th><th class="center">Status</th></tr>
          </thead>
          <tbody>${syncRows}</tbody>
        </table>
      </div>
    </div>`;

  // Filter tabs for Per-Class Export menu
  scroll.querySelectorAll<HTMLButtonElement>('[data-exp-filter]').forEach((btn) => {
    btn.addEventListener('click', () => {
      exportLevelFilter = (btn.dataset.expFilter as typeof exportLevelFilter) || 'All';
      renderFoldersView(cbs);
    });
  });

  // Per-class Print All (ordered students #01..#N for that class)
  scroll.querySelectorAll<HTMLButtonElement>('[data-cls-print]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      const gc = btn.dataset.clsPrint!;
      const lbl = btn.dataset.clsLbl || gc;
      btn.disabled = true;
      showToast(`Preparing ordered A5 PDF for ${lbl}...`);
      try {
        const res = await api.printReport(gc, null);
        if (res.state) store.state = res.state;
        cbs.onRenderAll();
        showToast(
          res.ok && !res.error
            ? `Opened ${lbl} A5 PDF — press Cmd+P / Ctrl+P to print.`
            : `Print error: ${res.error ?? 'Unknown error'}`
        );
      } catch (err) {
        showToast(`Print failed: ${String(err)}`);
      } finally {
        btn.disabled = false;
      }
    });
  });

  // Per-class Export PDF (bundle + all individual student PDFs)
  scroll.querySelectorAll<HTMLButtonElement>('[data-cls-export]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      const gc = btn.dataset.clsExport!;
      const lbl = btn.dataset.clsLbl || gc;
      btn.disabled = true;
      showToast(`Exporting A5 PDFs (class bundle + all students) for ${lbl}...`);
      try {
        const res = await api.exportClassPdf(gc, 'both', false);
        store.state = res.state;
        cbs.onRenderAll();
        showToast(
          res.ok
            ? `Exported ${res.pdfCount} A5 PDF files for ${lbl} into PDF_A5/.`
            : `Export failed: ${res.error}`
        );
      } catch (err) {
        showToast(`Export failed: ${String(err)}`);
      } finally {
        btn.disabled = false;
      }
    });
  });

  // Per-class Open PDF (opens or generates on the fly)
  scroll.querySelectorAll<HTMLButtonElement>('[data-cls-open-pdf]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      const gc = btn.dataset.clsOpenPdf!;
      const lbl = btn.dataset.clsLbl || gc;
      btn.disabled = true;
      try {
        const res = await api.exportTargetPdf(gc, null, true);
        if (res.state) store.state = res.state;
        cbs.onRenderAll();
        showToast(
          res.ok && !res.error ? `Opened ${lbl} A5 PDF.` : `Open PDF error: ${res.error}`
        );
      } catch (err) {
        showToast(`Open PDF failed: ${String(err)}`);
      } finally {
        btn.disabled = false;
      }
    });
  });

  // Per-class Export ZIP
  scroll.querySelectorAll<HTMLButtonElement>('[data-cls-zip-lvl]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      const lvl = btn.dataset.clsZipLvl!;
      const grd = btn.dataset.clsZipGrd!;
      const lbl = btn.dataset.clsLbl || grd;
      btn.disabled = true;
      try {
        const res = await api.exportClassZip(lvl, grd);
        if (res.ok && res.zipPath) showToast(`Saved ${lbl} A5 ZIP to ${res.zipPath}`);
        else if (res.error) showToast(`ZIP error: ${res.error}`);
      } finally {
        btn.disabled = false;
      }
    });
  });

  // Ordered Print All (All Classes or filtered level)
  scroll.querySelectorAll<HTMLButtonElement>('[data-print-level]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      const lvl = btn.dataset.printLevel || 'all';
      const orig = btn.textContent;
      btn.disabled = true;
      btn.textContent = 'Preparing...';
      showToast(`Compiling ordered A5 PDF for ${lvl === 'all' ? 'ALL classes' : lvl}...`);
      try {
        const res = await api.printAllClasses(lvl === 'all' ? null : lvl);
        store.state = res.state;
        cbs.onRenderAll();
        if (res.ok && !res.error) {
          showToast(
            `Opened ordered A5 PDF (${res.classCount} classes, ${res.pageCount} pages) — press Cmd+P / Ctrl+P to print.`
          );
        } else {
          showToast(`Print All error: ${res.error ?? 'Unknown error'}`);
        }
      } catch (err) {
        showToast(`Print All failed: ${String(err)}`);
      } finally {
        btn.disabled = false;
        btn.textContent = orig;
      }
    });
  });

  document.getElementById('openOutSetBtn')?.addEventListener('click', () => {
    if (store.state?.outputDir) void api.openPath(store.state.outputDir);
  });
  document.getElementById('changeOutBtn')?.addEventListener('click', async () => {
    const res = await api.pickOutputDir();
    if (res.ok) {
      store.state = await api.getState();
      cbs.onRenderAll();
      showToast(`Output directory updated: ${res.outputDir}`);
    }
  });
  document.getElementById('autoWatchChk')?.addEventListener('change', async (ev) => {
    store.state = await api.setPreferences({ autoWatch: (ev.target as HTMLInputElement).checked });
    renderHeader();
  });
  document.getElementById('autoPdfChk')?.addEventListener('change', async (ev) => {
    store.state = await api.setPreferences({ autoPdfOnSync: (ev.target as HTMLInputElement).checked });
    renderHeader();
  });
  document.getElementById('addFolderInlineBtn')?.addEventListener('click', () => void cbs.onAddFolder());

  scroll.querySelectorAll<HTMLButtonElement>('[data-open-folder]').forEach((btn) => {
    btn.addEventListener('click', () => {
      if (btn.dataset.openFolder) void api.openPath(btn.dataset.openFolder);
    });
  });
  scroll.querySelectorAll<HTMLButtonElement>('[data-remove-folder]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      const id = Number(btn.dataset.removeFolder);
      const folder = state.sourceFolders.find((f) => f.id === id);
      const ok = await confirmAction({
        title: 'Remove Consolidation Folder',
        message: `Are you sure you want to remove "${folder?.label ?? 'this folder'}" from workspace?`,
        detail:
          'This removes the copied Excel files from <OutputDir>/Consolidation/ and clears its classes from the app. Your original external folder stays safe.',
        confirmLabel: 'Yes, Remove Folder',
        cancelLabel: 'No, Cancel',
        danger: true,
      });
      if (!ok) return;
      store.state = await api.removeSourceFolder(id);
      cbs.onRenderAll();
      showToast(`Removed folder "${folder?.label ?? id}" from workspace.`);
    });
  });
}
