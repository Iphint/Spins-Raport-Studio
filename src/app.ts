/**
 * SpInS Report Studio — Tauri v2 Renderer Entrypoint (A5 3-Paper Only).
 * Delegates rendering to modular views/* and state management to state.ts.
 */

import { api, store } from './state';
import { hideToast, isUserTypingInMain, showToast } from './utils/dom';
import { renderArchiveView } from './views/archiveView';
import { renderAuditView } from './views/auditView';
import { renderHeader, renderSidebar } from './views/chrome';
import { renderClassView } from './views/classView';
import { renderFoldersView } from './views/foldersView';
import {
  closeArchiveInspector,
  closePreview,
  closeResetModal,
  openPreview,
  openResetModal,
  refreshOpenPreviewIfNeeded,
  runResetData,
} from './views/modals';

function renderMain(): void {
  if (!store.state) return;
  if (store.activeView === 'folders') {
    renderFoldersView({ onRenderAll: () => renderAll(), onAddFolder: handleAddFolder });
    return;
  }
  if (store.activeView === 'archive') {
    renderArchiveView({ onRenderAll: () => renderAll() });
    return;
  }
  if (store.activeView === 'audit') {
    renderAuditView();
    return;
  }
  renderClassView({ onRenderAll: () => renderAll(), onAddFolder: handleAddFolder });
}

function renderAll(skipMainIfTyping = false): void {
  const state = store.state;
  if (!state) return;

  const logoUri = state.assets.logoDarkDataUri;
  if (logoUri) {
    (document.getElementById('setupLogo') as HTMLImageElement).src = logoUri;
    (document.getElementById('brandLogo') as HTMLImageElement).src = logoUri;
  }

  const setupEl = document.getElementById('setupScreen')!;
  const shellEl = document.getElementById('appShell')!;
  if (!state.outputDir) {
    setupEl.style.display = 'flex';
    shellEl.style.display = 'none';
    return;
  }
  setupEl.style.display = 'none';
  shellEl.style.display = 'flex';

  if (!store.selectedGrade && state.classes.length > 0) {
    store.selectedGrade = state.classes[0].gradeCode;
  }
  if (store.selectedGrade && !state.classes.some((c) => c.gradeCode === store.selectedGrade)) {
    store.selectedGrade = state.classes[0]?.gradeCode ?? null;
  }

  renderHeader();
  renderSidebar((gradeCode) => {
    store.selectedGrade = gradeCode;
    store.activeView = 'class';
    renderAll();
  });

  if (state.openExcelFiles.length > 0) {
    showToast(
      `Excel file open (${state.openExcelFiles.join(', ')}). Press Save (Cmd+S / Ctrl+S) in Excel so reports update automatically.`
    );
  }

  if (skipMainIfTyping && isUserTypingInMain()) return;
  renderMain();
}

async function handleAddFolder(): Promise<void> {
  const res = await api.addSourceFolderDialog();
  if (res.error) {
    showToast(`Add folder error: ${res.error}`);
    return;
  }
  if (res.ok && res.added > 0) {
    store.state = res.state;
    store.activeView = 'class';
    renderAll();
    showToast(`Copied ${res.added} folder(s) into Consolidation/ and synced A5 reports.`);
  }
}

// Setup & Topbar / Sidebar Navigation Listeners
document.getElementById('setupPickBtn')!.addEventListener('click', async () => {
  const res = await api.pickOutputDir();
  if (res.ok) {
    store.state = await api.getState();
    renderAll();
    showToast(`Output directory set to ${res.outputDir}`);
  }
});

document.getElementById('addFolderBtn')!.addEventListener('click', () => void handleAddFolder());

document.getElementById('printAllHeaderBtn')!.addEventListener('click', async (ev) => {
  const btn = ev.currentTarget as HTMLButtonElement;
  const lbl = btn.querySelector('.btn-lbl');
  btn.disabled = true;
  if (lbl) lbl.textContent = 'Preparing...';
  showToast('Compiling ordered A5 PDF for ALL classes (Primary -> Lower -> Higher)...');
  try {
    const res = await api.printAllClasses(null);
    store.state = res.state;
    renderAll();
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
    if (lbl) lbl.textContent = 'Print All';
  }
});

document.getElementById('syncBtn')!.addEventListener('click', async () => {
  showToast('Checking managed Consolidation folders for updates...');
  store.state = await api.syncNow({ force: false });
  renderAll();
  const last = store.state.syncRuns[0];
  if (last) showToast(last.summary);
});

document.getElementById('classesNavBtn')!.addEventListener('click', () => {
  store.activeView = 'class';
  renderAll();
});
document.getElementById('foldersNavBtn')!.addEventListener('click', () => {
  store.activeView = 'folders';
  renderAll();
});
document.getElementById('archiveNavBtn')!.addEventListener('click', () => {
  store.activeView = 'archive';
  renderAll();
});
document.getElementById('auditNavBtn')!.addEventListener('click', () => {
  store.activeView = 'audit';
  renderAll();
});

document.getElementById('closeArchiveInspectBtn')!.addEventListener('click', closeArchiveInspector);
document.getElementById('archiveInspectModal')!.addEventListener('click', (e) => {
  if (e.target === e.currentTarget) closeArchiveInspector();
});

document.getElementById('openOutBtn')!.addEventListener('click', async () => {
  if (!store.state?.outputDir) return;
  const res = await api.openPath(store.state.outputDir);
  if (!res.ok && res.error) showToast(`Could not open output directory: ${res.error}`);
});

document.getElementById('resetDataBtn')!.addEventListener('click', openResetModal);
document.getElementById('closeResetModalBtn')!.addEventListener('click', closeResetModal);
document.getElementById('resetModal')!.addEventListener('click', (e) => {
  if (e.target === e.currentTarget) closeResetModal();
});
document.getElementById('resetOutputBtn')!.addEventListener('click', () =>
  void runResetData('output_only', () => renderAll())
);
document.getElementById('resetFullBtn')!.addEventListener('click', () =>
  void runResetData('full', () => renderAll())
);
document.getElementById('dismissToastBtn')!.addEventListener('click', hideToast);
document.getElementById('searchInput')!.addEventListener('input', () => renderAll());

// Preview Modal Listeners (Print & Save PDF via native Typst!)
document.getElementById('closePreviewBtn')!.addEventListener('click', closePreview);
document.getElementById('previewModal')!.addEventListener('click', (e) => {
  if (e.target === e.currentTarget) closePreview();
});
document.getElementById('prevStudentBtn')!.addEventListener('click', () => {
  if (!store.previewStudents.length) return;
  void openPreview(
    (store.previewIndex - 1 + store.previewStudents.length) % store.previewStudents.length,
    store.previewGradeCode
  );
});
document.getElementById('nextStudentBtn')!.addEventListener('click', () => {
  if (!store.previewStudents.length) return;
  void openPreview((store.previewIndex + 1) % store.previewStudents.length, store.previewGradeCode);
});

document.getElementById('printPreviewBtn')!.addEventListener('click', async (ev) => {
  if (!store.previewGradeCode || !store.previewStudentNo) return;
  const btn = ev.currentTarget as HTMLButtonElement;
  btn.disabled = true;
  btn.textContent = 'Preparing...';
  showToast('Generating A5 3-Paper PDF for printing...');
  try {
    const res = await api.printReport(store.previewGradeCode, store.previewStudentNo);
    if (res.state) store.state = res.state;
    if (res.ok && !res.error) {
      showToast('Opened A5 3-Paper PDF in viewer — press Cmd+P / Ctrl+P to print.');
    } else {
      showToast(`Print failed: ${res.error ?? 'Unknown error'}`);
    }
  } catch (err) {
    showToast(`Print failed: ${String(err)}`);
  } finally {
    btn.disabled = false;
    btn.textContent = 'Print (A5)';
  }
});

document.getElementById('saveStudentPdfBtn')!.addEventListener('click', async (ev) => {
  if (!store.previewGradeCode || !store.previewStudentNo) return;
  const btn = ev.currentTarget as HTMLButtonElement;
  btn.disabled = true;
  btn.textContent = 'Saving PDF...';
  try {
    const res = await api.exportTargetPdf(store.previewGradeCode, store.previewStudentNo, true);
    if (res.state) {
      store.state = res.state;
      renderAll(true);
    }
    if (res.ok && res.pdfPath && !res.error) {
      showToast(`Saved & opened A5 PDF: ${res.pdfPath}`);
    } else {
      showToast(`PDF export failed: ${res.error ?? 'Unknown error'}`);
    }
  } catch (err) {
    showToast(`PDF export failed: ${String(err)}`);
  } finally {
    btn.disabled = false;
    btn.textContent = 'Save PDF';
  }
});

document.getElementById('openFileBtn')!.addEventListener('click', async () => {
  if (!store.previewCurrentPath) return;
  const res = await api.openPath(store.previewCurrentPath);
  if (!res.ok && res.error) showToast(`Could not open HTML: ${res.error}`);
});

// Drag & Drop folders or .xlsx onto window / sidebar dropzone (Tauri v2 native drop)
const dropZone = document.getElementById('dropZone')!;
dropZone.addEventListener('click', () => void handleAddFolder());
dropZone.addEventListener('dragover', (e) => {
  e.preventDefault();
  dropZone.classList.add('dragover');
});
dropZone.addEventListener('dragleave', () => dropZone.classList.remove('dragover'));
dropZone.addEventListener('drop', (e) => {
  e.preventDefault();
  dropZone.classList.remove('dragover');
});
api.onNativeDrop(async (paths) => {
  dropZone.classList.remove('dragover');
  if (!paths.length) return;
  showToast(`Adding ${paths.length} dropped item(s) and syncing...`);
  const res = await api.addDroppedPaths(paths);
  store.state = res.state;
  store.activeView = 'class';
  renderAll();
  showToast(
    res.ok
      ? `Copied ${res.added} source(s) into Consolidation/ and synced A5 reports.`
      : `Import failed: ${res.error}`
  );
});

// Keyboard shortcuts
document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape' && document.getElementById('archiveInspectModal')!.classList.contains('open')) {
    closeArchiveInspector();
    return;
  }
  if (e.key === 'Escape' && document.getElementById('resetModal')!.classList.contains('open')) {
    closeResetModal();
    return;
  }
  if (!document.getElementById('previewModal')!.classList.contains('open')) return;
  if (e.key === 'Escape') closePreview();
  if (e.key === 'ArrowRight' && store.previewStudents.length) {
    void openPreview((store.previewIndex + 1) % store.previewStudents.length, store.previewGradeCode);
  }
  if (e.key === 'ArrowLeft' && store.previewStudents.length) {
    void openPreview(
      (store.previewIndex - 1 + store.previewStudents.length) % store.previewStudents.length,
      store.previewGradeCode
    );
  }
});

// Live state & progress listeners from Rust backend
api.onStateUpdated((nextState) => {
  store.state = nextState;
  renderAll(true);
  void refreshOpenPreviewIfNeeded();
});
api.onProgress((ev) => showToast(ev.message));

// Initial bootstrap (auto-sync seamlessly if folders exist after A5-only schema migration)
void api.getState().then(async (initial) => {
  store.state = initial;
  renderAll();
  if (initial.outputDir && initial.sourceFolders.length > 0 && initial.classes.length === 0) {
    showToast('Refreshing A5 reports from workspace Consolidation/...');
    store.state = await api.syncNow({ force: true });
    renderAll();
    const last = store.state.syncRuns[0];
    if (last) showToast(last.summary);
  }
});
