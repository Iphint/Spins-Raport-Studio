/**
 * Static HTML generator powered directly by the React JSX `<A5StudentPapers />` component.
 * Produces 100% self-contained offline HTML (embedded Monotype Corsiva font, SpInS seal logo,
 * and ./a5Report.css) for:
 *   - Standalone `.html` files & Class ZIP archives
 *   - Pixel-identical Headless Browser A5 PDF export & OS Print
 */

import { renderToStaticMarkup } from 'react-dom/server';
import type {
  AppAssetsDTO,
  ClassReportDataDTO,
  ResolvedReportOptionsDTO,
  StudentRecordDTO,
} from '../shared/types';
import { A5StudentPapers } from './A5ReportSheet';
import a5ReportCss from './a5Report.css?raw';

export const A5_JSX_TEMPLATE_VERSION = 'jsx_a5_v1';

function escapeTitle(s: string): string {
  return s
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

function wrapStandaloneHtml(
  title: string,
  pagesMarkup: string,
  assets: AppAssetsDTO,
  includeToolbar: boolean
): string {
  const toolbar = includeToolbar
    ? `<div class="a5-screen-bar"><div class="title">${escapeTitle(title)} <span class="meta-pill">A5 &middot; 3 Papers</span></div><div class="actions"><button onclick="window.print()">Print A5 / Save PDF</button></div></div>`
    : '';

  return `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>${escapeTitle(title)}</title>
<style>
${assets.corsivaFontFaceCss}
html, body { margin: 0; padding: 0; background: #f3f4f6; }
${a5ReportCss}
</style>
</head>
<body>
<div class="a5-doc">
${toolbar}
${pagesMarkup}
</div>
</body>
</html>`;
}

export function renderStudentA5Html(
  student: StudentRecordDTO,
  options: ResolvedReportOptionsDTO,
  assets: AppAssetsDTO,
  includeToolbar = true
): string {
  const markup = renderToStaticMarkup(
    <A5StudentPapers student={student} options={options} logoSealUri={assets.logoSealDataUri} />
  );
  return wrapStandaloneHtml(
    `${student.name} — ${student.gradeDisplay} (A5 3-Paper)`,
    markup,
    assets,
    includeToolbar
  );
}

export function renderClassA5Html(
  data: ClassReportDataDTO,
  assets: AppAssetsDTO,
  includeToolbar = true
): string {
  const markup = renderToStaticMarkup(
    <>
      {data.students.map((stu) => (
        <A5StudentPapers
          key={`${data.gradeCode}-${stu.no}`}
          student={stu}
          options={data.options}
          logoSealUri={assets.logoSealDataUri}
        />
      ))}
    </>
  );
  return wrapStandaloneHtml(
    `${data.gradeDisplay} — All Students (${data.students.length}) A5 3-Paper`,
    markup,
    assets,
    includeToolbar
  );
}

export function renderMultiClassA5Html(
  title: string,
  classes: ClassReportDataDTO[],
  assets: AppAssetsDTO,
  includeToolbar = false
): string {
  const markup = renderToStaticMarkup(
    <>
      {classes.map((cls) =>
        cls.students.map((stu) => (
          <A5StudentPapers
            key={`${cls.gradeCode}-${stu.no}`}
            student={stu}
            options={cls.options}
            logoSealUri={assets.logoSealDataUri}
          />
        ))
      )}
    </>
  );
  return wrapStandaloneHtml(title, markup, assets, includeToolbar);
}
