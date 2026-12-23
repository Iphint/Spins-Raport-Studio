/**
 * Orchestrates Fully JSX A5 Report generation (HTML files, ZIP prep, single/batch PDF, Print All).
 * Lazily loads `renderA5Html` (`react-dom/server`) on first export so app startup stays fast & lean.
 */

import type { TauriDesktopBridge } from '../api/tauriBridge';
import type {
  AppAssetsDTO,
  BatchPdfResult,
  ClassReportDataDTO,
  HtmlWriteEntry,
  PdfRenderJobDTO,
  RenderedPdfResult,
} from '../shared/types';

type RenderModule = typeof import('./renderA5Html');
let renderModPromise: Promise<RenderModule> | null = null;

function loadRenderer(): Promise<RenderModule> {
  if (!renderModPromise) {
    renderModPromise = import('./renderA5Html');
  }
  return renderModPromise;
}

function buildClassHtmlEntries(
  renderer: RenderModule,
  data: ClassReportDataDTO,
  assets: AppAssetsDTO
): HtmlWriteEntry[] {
  const entries: HtmlWriteEntry[] = [
    {
      filePath: data.bundleHtmlPath,
      html: renderer.renderClassA5Html(data, assets, true),
    },
  ];
  data.students.forEach((stu, idx) => {
    const htmlPath = data.studentHtmlPaths[idx];
    if (htmlPath) {
      entries.push({
        filePath: htmlPath,
        html: renderer.renderStudentA5Html(stu, data.options, assets, true),
      });
    }
  });
  return entries;
}

/** Writes fresh JSX-rendered HTML files for one class into Reports_A5/<Level>/<Grade>/. */
export async function syncClassHtmlFiles(
  api: TauriDesktopBridge,
  gradeCode: string,
  assets: AppAssetsDTO
): Promise<ClassReportDataDTO> {
  const [renderer, data] = await Promise.all([loadRenderer(), api.getClassReportData(gradeCode)]);
  const entries = buildClassHtmlEntries(renderer, data, assets);
  await api.writeRenderedHtmlFiles(entries);
  return data;
}

/**
 * Rebuilds JSX A5 HTML files ONLY for the specified changed grade codes (incremental delta build).
 * Avoids rewriting hundreds of unchanged student HTML files on every sync.
 */
export async function syncSelectedHtmlFiles(
  api: TauriDesktopBridge,
  gradeCodes: string[],
  assets: AppAssetsDTO,
  onProgress?: (doneClasses: number, totalClasses: number, message: string) => void
): Promise<number> {
  if (gradeCodes.length === 0) return 0;
  const renderer = await loadRenderer();
  const totalClasses = gradeCodes.length;
  onProgress?.(0, totalClasses, `Rebuilding A5 HTML for ${totalClasses} changed class(es)...`);
  let totalFiles = 0;
  let doneClasses = 0;
  for (const gc of gradeCodes) {
    const data = await api.getClassReportData(gc);
    const entries = buildClassHtmlEntries(renderer, data, assets);
    if (entries.length > 0) {
      totalFiles += await api.writeRenderedHtmlFiles(entries);
    }
    doneClasses += 1;
    onProgress?.(
      doneClasses,
      totalClasses,
      `Built report HTML: ${data.gradeDisplay} (${doneClasses}/${totalClasses} changed · ${totalFiles} files)`
    );
  }
  return totalFiles;
}

/** Writes fresh JSX-rendered HTML files for all synced classes in batched IPC chunks. */
export async function syncAllHtmlFiles(
  api: TauriDesktopBridge,
  assets: AppAssetsDTO,
  onProgress?: (doneClasses: number, totalClasses: number, message: string) => void
): Promise<number> {
  const [renderer, all] = await Promise.all([loadRenderer(), api.getAllReportData(null)]);
  const totalClasses = all.length;
  onProgress?.(0, totalClasses, `Building A5 HTML reports for ${totalClasses} class(es)...`);
  let totalFiles = 0;
  let doneClasses = 0;
  const CHUNK_CLASSES = 4;
  for (let i = 0; i < all.length; i += CHUNK_CLASSES) {
    const chunk = all.slice(i, i + CHUNK_CLASSES);
    const batchEntries: HtmlWriteEntry[] = [];
    for (const cls of chunk) {
      batchEntries.push(...buildClassHtmlEntries(renderer, cls, assets));
    }
    if (batchEntries.length > 0) {
      totalFiles += await api.writeRenderedHtmlFiles(batchEntries);
    }
    doneClasses += chunk.length;
    const lastName = chunk[chunk.length - 1]?.gradeDisplay ?? '';
    onProgress?.(
      doneClasses,
      totalClasses,
      `Built report HTML: ${lastName} (${doneClasses}/${totalClasses} classes · ${totalFiles} files)`
    );
  }
  return totalFiles;
}

/** Regenerates a single student's HTML from JSX and opens it in the system browser. */
export async function openStudentHtmlFromJsx(
  api: TauriDesktopBridge,
  gradeCode: string,
  studentNo: number,
  assets: AppAssetsDTO
): Promise<{ ok: boolean; error?: string }> {
  const [renderer, data] = await Promise.all([loadRenderer(), api.getClassReportData(gradeCode)]);
  const idx = data.students.findIndex((s) => s.no === studentNo);
  if (idx < 0) return { ok: false, error: `Student #${studentNo} not found in ${gradeCode}` };
  const stu = data.students[idx];
  const htmlPath = data.studentHtmlPaths[idx];
  const html = renderer.renderStudentA5Html(stu, data.options, assets, true);
  await api.writeRenderedHtmlFiles([{ filePath: htmlPath, html }]);
  return api.openPath(htmlPath);
}

/** Exports a single student (`studentNo != null`) or whole class (`studentNo == null`) A5 PDF from JSX. */
export async function exportTargetPdfFromJsx(
  api: TauriDesktopBridge,
  gradeCode: string,
  studentNo: number | null,
  openAfter: boolean,
  assets: AppAssetsDTO
): Promise<RenderedPdfResult> {
  const [renderer, data] = await Promise.all([loadRenderer(), api.getClassReportData(gradeCode)]);
  if (studentNo !== null) {
    const idx = data.students.findIndex((s) => s.no === studentNo);
    if (idx < 0) {
      const state = await api.getState();
      return {
        ok: false,
        pageCount: 0,
        usedHtmlFallback: false,
        state,
        error: `Student #${studentNo} not found in ${gradeCode}`,
      };
    }
    const stu = data.students[idx];
    const pdfPath = data.studentPdfPaths[idx];
    const htmlPath = data.studentHtmlPaths[idx] ?? null;
    const html = renderer.renderStudentA5Html(stu, data.options, assets, false);
    if (htmlPath) {
      await api.writeRenderedHtmlFiles([
        { filePath: htmlPath, html: renderer.renderStudentA5Html(stu, data.options, assets, true) },
      ]);
    }
    return api.exportRenderedPdf(html, pdfPath, htmlPath, `${stu.name} (A5)`, openAfter);
  }

  const html = renderer.renderClassA5Html(data, assets, false);
  await api.writeRenderedHtmlFiles([
    { filePath: data.bundleHtmlPath, html: renderer.renderClassA5Html(data, assets, true) },
  ]);
  return api.exportRenderedPdf(
    html,
    data.bundlePdfPath,
    data.bundleHtmlPath,
    `${data.gradeDisplay} (A5)`,
    openAfter
  );
}

/** Exports class bundle PDF (and optionally all individual student PDFs) from JSX. */
export async function exportClassPdfFromJsx(
  api: TauriDesktopBridge,
  gradeCode: string,
  mode: 'class' | 'both',
  openAfter: boolean,
  assets: AppAssetsDTO
): Promise<BatchPdfResult> {
  const [renderer, data] = await Promise.all([loadRenderer(), api.getClassReportData(gradeCode)]);
  const jobs: PdfRenderJobDTO[] = [
    {
      html: renderer.renderClassA5Html(data, assets, false),
      pdfPath: data.bundlePdfPath,
      htmlPath: null,
      label: `${data.gradeDisplay} (Class Bundle)`,
    },
  ];

  if (mode === 'both') {
    data.students.forEach((stu, idx) => {
      const pdfPath = data.studentPdfPaths[idx];
      if (pdfPath) {
        jobs.push({
          html: renderer.renderStudentA5Html(stu, data.options, assets, false),
          pdfPath,
          htmlPath: null,
          label: stu.name,
        });
      }
    });
  }

  await api.writeRenderedHtmlFiles(buildClassHtmlEntries(renderer, data, assets));
  return api.exportRenderedPdfBatch(jobs, openAfter ? data.bundlePdfPath : null);
}

/** Exports all synced class bundle PDFs from JSX in parallel. */
export async function exportAllClassPdfsFromJsx(
  api: TauriDesktopBridge,
  assets: AppAssetsDTO
): Promise<BatchPdfResult> {
  const [renderer, all] = await Promise.all([loadRenderer(), api.getAllReportData(null)]);
  const jobs: PdfRenderJobDTO[] = all.map((cls) => ({
    html: renderer.renderClassA5Html(cls, assets, false),
    pdfPath: cls.bundlePdfPath,
    htmlPath: null,
    label: cls.gradeDisplay,
  }));
  return api.exportRenderedPdfBatch(jobs, null);
}

/** Compiles ONE ordered A5 PDF for all classes (Primary -> Lower -> Higher) from JSX and opens it. */
export async function printAllClassesFromJsx(
  api: TauriDesktopBridge,
  levelFilter: string | null,
  assets: AppAssetsDTO
): Promise<RenderedPdfResult & { classCount: number }> {
  const [renderer, classes, paths] = await Promise.all([
    loadRenderer(),
    api.getAllReportData(levelFilter),
    api.resolveOrderedPdfPath(levelFilter),
  ]);
  if (classes.length === 0) {
    const state = await api.getState();
    return {
      ok: false,
      pageCount: 0,
      usedHtmlFallback: false,
      classCount: 0,
      state,
      error: 'No synced classes found for Print All.',
    };
  }
  const scopeLabel = levelFilter && levelFilter !== 'All' ? levelFilter : 'All Classes';
  const html = renderer.renderMultiClassA5Html(
    `SpInS Ordered A5 Report Bundle (${scopeLabel})`,
    classes,
    assets,
    false
  );
  const res = await api.exportRenderedPdf(
    html,
    paths.pdfPath,
    paths.htmlPath,
    `Print All (${scopeLabel})`,
    true
  );
  return { ...res, classCount: classes.length };
}

/** Ensures fresh JSX HTML files are on disk, then creates the class ZIP archive. */
export async function exportClassZipFromJsx(
  api: TauriDesktopBridge,
  gradeCode: string,
  levelSlug: string,
  gradeSlug: string,
  assets: AppAssetsDTO
): Promise<{ ok: boolean; zipPath?: string; error?: string }> {
  await syncClassHtmlFiles(api, gradeCode, assets);
  return api.exportClassZip(levelSlug, gradeSlug);
}
