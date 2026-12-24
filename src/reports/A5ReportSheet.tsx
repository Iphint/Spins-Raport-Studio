/**
 * SpInS Official A5 3-Paper Report Card — 100% React JSX Template.
 *
 * Edit this file (and ./a5Report.css) to customize the report layout, text,
 * spacing, or styling. Changes automatically apply everywhere:
 *   - Live Preview Modal (instant HMR hot-reload)
 *   - Standalone HTML files & Class ZIP exports
 *   - Print (Single, Print All Class, Print All Classes)
 *   - Saved A5 PDF files (exact pixel-identical render)
 */

import type { ReportStyleConfig, ResolvedReportOptionsDTO, StudentRecordDTO } from '../shared/types';
import {
  formatAttendanceSentence,
  formatMark,
  formatPeriodParens,
  isNonCoreSubject,
  resolveSubjectLabel,
} from './reportFormatters';
import { reportStyleToCssVars, resolvePaperStyle } from './reportStyleCss';

export interface A5StudentPapersProps {
  student: StudentRecordDTO;
  options: ResolvedReportOptionsDTO;
  logoSealUri: string;
  styleOverride?: Partial<ReportStyleConfig> | null;
}

export function A5StudentPapers({
  student,
  options,
  logoSealUri,
  styleOverride,
}: A5StudentPapersProps) {
  const activeStyle = styleOverride ?? options.style;
  const scopeVars = reportStyleToCssVars(activeStyle);
  const p1Vars = reportStyleToCssVars(resolvePaperStyle(activeStyle, 'paper1'));
  const p2Vars = reportStyleToCssVars(resolvePaperStyle(activeStyle, 'paper2'));
  const p3Vars = reportStyleToCssVars(resolvePaperStyle(activeStyle, 'paper3'));
  const academicYear = student.academicYear || 'Academic Year 2026 - 2027';
  const reportTitle =
    options.reportTitle?.trim() || student.reportTitle.trim() || 'HALF YEARLY REPORT CARD';
  const spinsSubtitle =
    options.spinsSubtitle?.trim() || 'SpInS Integrated Subject (SpInS)';
  const periodDisp = formatPeriodParens(options.reportPeriod);
  const issueDate = options.issueDate.trim();
  const promotionText = options.promotionEnabled ? options.promotionText.trim() : '';

  // Separate Core (numeric marks /100) vs Non-Core (letter grade only) honoring per-class config.
  // Omit any subject lesson that has no score/grade entered for this student.
  const majorSubjects = student.subjects.filter(
    (s) => !isNonCoreSubject(s.name, options.subjectModes) && s.markDisplay.trim() !== ''
  );
  const gradeOnlySubjects = student.subjects.filter(
    (s) => isNonCoreSubject(s.name, options.subjectModes) && s.grade.trim() !== ''
  );
  const visibleSubjectsCount = majorSubjects.length + gradeOnlySubjects.length;

  const validMajorMarks = majorSubjects
    .map((s) => s.markValue)
    .filter((m): m is number => m !== null && m !== undefined && Number.isFinite(m));

  const maxTotalDisp = validMajorMarks.length > 0 ? String(validMajorMarks.length * 100) : '';
  const grandTotalSum = validMajorMarks.reduce((acc, n) => acc + n, 0);
  const grandTotalDisp = validMajorMarks.length > 0 ? formatMark(grandTotalSum) : '';
  const pctDisp =
    validMajorMarks.length > 0
      ? `${((grandTotalSum / (validMajorMarks.length * 100)) * 100).toFixed(2)}%`
      : '';

  const p1TableCls =
    visibleSubjectsCount >= 13
      ? 'a5-table dense'
      : visibleSubjectsCount >= 10
        ? 'a5-table compact'
        : 'a5-table';

  const attSentence = formatAttendanceSentence(student, options.totalSchoolDays);
  const attLine = attSentence ? `Attendance: ${attSentence}` : 'Attendance:';

  // Paper 2 SpInS & intra-curricular rows (omit SpInS subjects without grade; minimum 5 intra rows)
  const visibleSpinsPrograms = student.spinsPrograms.filter((p) => p.grade.trim() !== '');
  const maxIntra = Math.max(student.extracurriculars.length, student.activities.length, 5);
  const denseP2 = visibleSpinsPrograms.length > 0 && maxIntra >= 6;
  const p2TableCls = denseP2 ? 'a5-table compact' : 'a5-table';

  const puncTxt = student.punctuality ? `Punctuality: ${student.punctuality}` : 'Punctuality:';
  const condTxt = student.conduct ? `Conduct: ${student.conduct}` : 'Conduct:';
  const neatTxt = student.neatness ? `Neatness: ${student.neatness}` : 'Neatness:';

  return (
    <div className="a5-student-scope" style={scopeVars}>
      {/* ==================== PAPER 1: Achievement Record ==================== */}
      <div className="a5-page" style={p1Vars}>
        <div className="a5-top">
          <div className="a5-emblem">
            <img src={logoSealUri} alt="SpInS" />
          </div>
          <div className="a5-head-bold">Achievement Record</div>
          <div className="a5-year">{academicYear}</div>

          <div className="a5-student-row">
            <span>Name: {student.name}</span>
            <span>Grade: {student.gradeCode}</span>
          </div>

          <div className="a5-report-title">{reportTitle}</div>
          {periodDisp && <div className="a5-period">{periodDisp}</div>}

          <table className={p1TableCls}>
            <thead>
              <tr>
                <th style={{ width: '60%' }}>
                  MAJOR
                  <br />
                  SUBJECTS
                </th>
                <th style={{ width: '20%' }}>Max. Marks</th>
                <th style={{ width: '20%' }}>
                  Marks
                  <br />
                  Obtained
                </th>
              </tr>
            </thead>
            <tbody>
              {majorSubjects.map((subj, idx) => (
                <tr key={`maj-${idx}`}>
                  <td className="subj-cell">
                    {resolveSubjectLabel(subj.name, options.subjectLabels)}
                  </td>
                  <td className="max-cell">100</td>
                  <td className="obt-cell">{subj.markDisplay}</td>
                </tr>
              ))}
              {gradeOnlySubjects.map((subj, idx) => (
                <tr key={`grd-${idx}`}>
                  <td className="subj-cell">
                    {resolveSubjectLabel(subj.name, options.subjectLabels)}
                  </td>
                  <td className="max-cell" />
                  <td className="obt-cell">{subj.grade}</td>
                </tr>
              ))}
              <tr>
                <td className="total-lbl">Grand Total</td>
                <td className="total-max">{maxTotalDisp}</td>
                <td className="total-obt">{grandTotalDisp}</td>
              </tr>
              <tr>
                <td className="total-lbl">Percentage</td>
                <td className="total-max" />
                <td className="total-obt">{pctDisp}</td>
              </tr>
            </tbody>
          </table>

          <div className="a5-box att-box">
            <div>{attLine}</div>
            {promotionText && <div className="a5-promo-line">{promotionText}</div>}
          </div>
        </div>

        <div className="a5-sig-wrap">
          <div className="a5-sig-block">
            <div className="a5-sig-line">
              <div className="a5-sig-role">Principal</div>
              {issueDate && <div className="a5-sig-date">{issueDate}</div>}
            </div>
          </div>
        </div>
      </div>

      {/* ==================== PAPER 2: Intra-Curricular & SpInS ==================== */}
      <div className="a5-page" style={p2Vars}>
        <div className="a5-top">
          <div className="a5-emblem">
            <img src={logoSealUri} alt="SpInS" />
          </div>
          <div className="a5-year">{academicYear}</div>

          <div className="a5-student-row">
            <span>Name: {student.name}</span>
            <span>Grade: {student.gradeCode}</span>
          </div>

          <div className="a5-report-title p2-title">{reportTitle}</div>
          {spinsSubtitle && <div className="a5-subtitle">{spinsSubtitle}</div>}
          {periodDisp && <div className="a5-period p2-period">{periodDisp}</div>}

          {visibleSpinsPrograms.length > 0 && (
            <table className={p2TableCls}>
              <thead>
                <tr>
                  <th className="italic-hdr">Academics</th>
                  <th className="italic-hdr" style={{ width: '22%' }}>
                    Grades
                    <br />
                    Achieved
                  </th>
                </tr>
              </thead>
              <tbody>
                {visibleSpinsPrograms.map((p, idx) => (
                  <tr key={`sp-${idx}`}>
                    <td className="subj-cell">{p.name}</td>
                    <td className="grade-blk" style={{ width: '22%' }}>
                      {p.grade}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}

          <div className="a5-intra-title">INTRA-CURRICULAR MARKS</div>
          <table className={p2TableCls}>
            <thead>
              <tr>
                <th className="italic-hdr" style={{ width: '32%' }}>
                  Academics
                </th>
                <th className="italic-hdr" style={{ width: '16%' }}>
                  Grades
                  <br />
                  Achieved
                </th>
                <th className="italic-hdr" style={{ width: '36%' }}>
                  Non Academics
                </th>
                <th className="italic-hdr" style={{ width: '16%' }}>
                  Grades
                  <br />
                  Achieved
                </th>
              </tr>
            </thead>
            <tbody>
              {Array.from({ length: maxIntra }).map((_, i) => {
                const ex = student.extracurriculars[i];
                const ac = student.activities[i];
                return (
                  <tr key={`intra-${i}`}>
                    <td className="extra-cell" style={{ width: '32%' }}>
                      {ex?.name ?? ''}
                    </td>
                    <td className="grade-blk" style={{ width: '16%' }}>
                      {ex?.grade ?? ''}
                    </td>
                    <td className="extra-cell" style={{ width: '36%' }}>
                      {ac?.name ?? ''}
                    </td>
                    <td className="grade-blk" style={{ width: '16%' }}>
                      {ac?.grade ?? ''}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>

          <div className="a5-box">
            <div className="a5-attitude-row">
              <span>{puncTxt}</span>
              <span>{condTxt}</span>
              <span>{neatTxt}</span>
            </div>
          </div>
        </div>

        <div className="a5-sig-wrap homeroom">
          <div className="a5-sig-block">
            <div className="a5-sig-line">
              <div className="a5-sig-role">Homeroom Teacher</div>
            </div>
          </div>
        </div>
      </div>

      {/* ==================== PAPER 3: Comments ==================== */}
      <div className="a5-page" style={p3Vars}>
        <div className="a5-top">
          <div className="a5-emblem">
            <img src={logoSealUri} alt="SpInS" />
          </div>
          <div className="a5-head-bold p3-title">{reportTitle}</div>
          <div className="a5-year p3-year">{academicYear}</div>

          <div className="a5-student-row">
            <span>Name: {student.name}</span>
            <span>Grade: {student.gradeCode}</span>
          </div>

          <div className="a5-comments-heading">Comments</div>
          <div className="a5-comments-box">
            <div className="a5-comments-text">{student.comment}</div>
          </div>
        </div>
      </div>
    </div>
  );
}
