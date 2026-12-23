import type { CSSProperties } from 'react';
import type { ReportStyleConfig } from '../shared/types';

export const DEFAULT_REPORT_STYLE: ReportStyleConfig = {
  logoSizePx: 78,
  headingSizePx: 17.5,
  headingBold: true,
  yearSizePx: 15,
  yearBold: true,
  studentRowSizePx: 16.5,
  studentRowBold: false,
  reportTitleSizePx: 14,
  reportTitleBold: true,
  spinsSubtitleSizePx: 13,
  spinsSubtitleBold: true,
  periodSizePx: 15.5,
  periodBold: true,
  titleToPeriodGapPx: 5,
  periodToTableGapPx: 7,
  tableFontDeltaPx: 0,
  tablePadYDeltaPx: 0,
  subjectBold: true,
  marksBold: true,
  boxFontSizePx: 11.4,
  boxBold: true,
  commentsSizePx: 12.8,
  commentsLineHeight: 1.65,
  commentsBold: false,
  sigRoleSizePx: 12,
  sigRoleBold: true,
  sigDateSizePx: 11,
  sigDateBold: true,
};

export function mergeWithDefaultStyle(style?: Partial<ReportStyleConfig> | null): ReportStyleConfig {
  return { ...DEFAULT_REPORT_STYLE, ...(style ?? {}) };
}

/**
 * Converts a ReportStyleConfig into scoped `--a5-*` CSS custom properties.
 * Applied on `.a5-student-scope` so even multi-class ordered bundles respect
 * per-class custom overrides alongside global massive defaults!
 */
export function reportStyleToCssVars(style?: Partial<ReportStyleConfig> | null): CSSProperties {
  const s = mergeWithDefaultStyle(style);
  return {
    '--a5-logo-size': `${s.logoSizePx}px`,
    '--a5-heading-size': `${s.headingSizePx}px`,
    '--a5-heading-weight': s.headingBold ? '700' : '400',
    '--a5-year-size': `${s.yearSizePx}px`,
    '--a5-year-weight': s.yearBold ? '700' : '400',
    '--a5-student-row-size': `${s.studentRowSizePx}px`,
    '--a5-student-row-weight': s.studentRowBold ? '700' : '400',
    '--a5-student-row-stroke': s.studentRowBold ? '0.2px currentColor' : '0px transparent',
    '--a5-report-title-size': `${s.reportTitleSizePx}px`,
    '--a5-report-title-weight': s.reportTitleBold ? '700' : '400',
    '--a5-spins-subtitle-size': `${s.spinsSubtitleSizePx}px`,
    '--a5-spins-subtitle-weight': s.spinsSubtitleBold ? '700' : '400',
    '--a5-period-size': `${s.periodSizePx}px`,
    '--a5-period-weight': s.periodBold ? '700' : '400',
    '--a5-period-stroke': s.periodBold ? '0.2px currentColor' : '0px transparent',
    '--a5-title-period-gap': `${s.titleToPeriodGapPx}px`,
    '--a5-period-table-gap': `${s.periodToTableGapPx}px`,
    '--a5-table-font-delta': `${s.tableFontDeltaPx}px`,
    '--a5-table-pady-delta': `${s.tablePadYDeltaPx}px`,
    '--a5-subject-weight': s.subjectBold ? '700' : '400',
    '--a5-marks-weight': s.marksBold ? '700' : '400',
    '--a5-box-size': `${s.boxFontSizePx}px`,
    '--a5-box-weight': s.boxBold ? '700' : '400',
    '--a5-comments-size': `${s.commentsSizePx}px`,
    '--a5-comments-lh': `${s.commentsLineHeight}`,
    '--a5-comments-weight': s.commentsBold ? '700' : '400',
    '--a5-sig-role-size': `${s.sigRoleSizePx}px`,
    '--a5-sig-role-weight': s.sigRoleBold ? '700' : '400',
    '--a5-sig-date-size': `${s.sigDateSizePx}px`,
    '--a5-sig-date-weight': s.sigDateBold ? '700' : '400',
    '--a5-sig-date-stroke': s.sigDateBold ? '0.15px currentColor' : '0px transparent',
  } as CSSProperties;
}

export function stylesEqual(a: ReportStyleConfig, b: ReportStyleConfig): boolean {
  return (
    a.logoSizePx === b.logoSizePx &&
    a.headingSizePx === b.headingSizePx &&
    a.headingBold === b.headingBold &&
    a.yearSizePx === b.yearSizePx &&
    a.yearBold === b.yearBold &&
    a.studentRowSizePx === b.studentRowSizePx &&
    a.studentRowBold === b.studentRowBold &&
    a.reportTitleSizePx === b.reportTitleSizePx &&
    a.reportTitleBold === b.reportTitleBold &&
    a.spinsSubtitleSizePx === b.spinsSubtitleSizePx &&
    a.spinsSubtitleBold === b.spinsSubtitleBold &&
    a.periodSizePx === b.periodSizePx &&
    a.periodBold === b.periodBold &&
    a.titleToPeriodGapPx === b.titleToPeriodGapPx &&
    a.periodToTableGapPx === b.periodToTableGapPx &&
    a.tableFontDeltaPx === b.tableFontDeltaPx &&
    a.tablePadYDeltaPx === b.tablePadYDeltaPx &&
    a.subjectBold === b.subjectBold &&
    a.marksBold === b.marksBold &&
    a.boxFontSizePx === b.boxFontSizePx &&
    a.boxBold === b.boxBold &&
    a.commentsSizePx === b.commentsSizePx &&
    a.commentsLineHeight === b.commentsLineHeight &&
    a.commentsBold === b.commentsBold &&
    a.sigRoleSizePx === b.sigRoleSizePx &&
    a.sigRoleBold === b.sigRoleBold &&
    a.sigDateSizePx === b.sigDateSizePx &&
    a.sigDateBold === b.sigDateBold
  );
}
