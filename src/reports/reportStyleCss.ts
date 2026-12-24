import type { CSSProperties } from 'react';
import type {
  PaperKey,
  PaperStyleOverrides,
  ReportStyleBase,
  ReportStyleConfig,
  ReportStylePatch,
} from '../shared/types';

export const PAPER_KEYS: PaperKey[] = ['paper1', 'paper2', 'paper3'];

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

const BASE_STYLE_KEYS = Object.keys(DEFAULT_REPORT_STYLE) as (keyof ReportStyleBase)[];

function cleanPaperPatch(patch?: ReportStylePatch | null): ReportStylePatch | undefined {
  if (!patch || typeof patch !== 'object') return undefined;
  const cleaned: Record<string, number | boolean> = {};
  for (const k of BASE_STYLE_KEYS) {
    const v = patch[k];
    if (v !== undefined && v !== null) {
      cleaned[k] = v;
    }
  }
  return Object.keys(cleaned).length > 0 ? (cleaned as ReportStylePatch) : undefined;
}

function cleanPaperOverrides(overrides?: PaperStyleOverrides | null): PaperStyleOverrides | undefined {
  if (!overrides || typeof overrides !== 'object') return undefined;
  const out: PaperStyleOverrides = {};
  for (const pk of PAPER_KEYS) {
    const p = cleanPaperPatch(overrides[pk]);
    if (p) out[pk] = p;
  }
  return Object.keys(out).length > 0 ? out : undefined;
}

export function mergeWithDefaultStyle(style?: Partial<ReportStyleConfig> | null): ReportStyleConfig {
  const merged: ReportStyleConfig = { ...DEFAULT_REPORT_STYLE };
  if (style) {
    for (const k of BASE_STYLE_KEYS) {
      if (style[k] !== undefined && style[k] !== null) {
        (merged as unknown as Record<string, number | boolean>)[k] = style[k] as number | boolean;
      }
    }
    const po = cleanPaperOverrides(style.paperOverrides);
    if (po) merged.paperOverrides = po;
  }
  return merged;
}

/**
 * Resolves the effective style for one specific paper (Paper 1, Paper 2, or Paper 3):
 * Base ("All Papers") style overlaid with that paper's custom overrides.
 */
export function resolvePaperStyle(
  style: Partial<ReportStyleConfig> | null | undefined,
  paperKey: PaperKey
): ReportStyleBase {
  const base = mergeWithDefaultStyle(style);
  const patch = base.paperOverrides?.[paperKey];
  if (!patch) return base;
  return { ...base, ...patch };
}

export function getPaperOverrideCount(
  style: Partial<ReportStyleConfig> | null | undefined,
  paperKey: PaperKey
): number {
  const patch = style?.paperOverrides?.[paperKey];
  if (!patch) return 0;
  return Object.keys(patch).filter((k) => patch[k as keyof ReportStyleBase] !== undefined).length;
}

export function patchPaperStyle(
  style: ReportStyleConfig,
  paperKey: PaperKey,
  patch: ReportStylePatch
): ReportStyleConfig {
  const base = mergeWithDefaultStyle(style);
  const nextPaperPatch = cleanPaperPatch({
    ...(base.paperOverrides?.[paperKey] ?? {}),
    ...patch,
  });
  const nextOverrides = cleanPaperOverrides({
    ...(base.paperOverrides ?? {}),
    [paperKey]: nextPaperPatch,
  });
  const out: ReportStyleConfig = { ...base };
  if (nextOverrides) out.paperOverrides = nextOverrides;
  else delete out.paperOverrides;
  return out;
}

export function clearPaperOverride(style: ReportStyleConfig, paperKey: PaperKey): ReportStyleConfig {
  const base = mergeWithDefaultStyle(style);
  if (!base.paperOverrides?.[paperKey]) return base;
  const nextOverrides = cleanPaperOverrides({
    ...base.paperOverrides,
    [paperKey]: undefined,
  });
  const out: ReportStyleConfig = { ...base };
  if (nextOverrides) out.paperOverrides = nextOverrides;
  else delete out.paperOverrides;
  return out;
}

/**
 * Converts a ReportStyleBase into scoped `--a5-*` CSS custom properties.
 * Applied on `.a5-student-scope` (base) and overridden per `.a5-page` for Paper 1 / 2 / 3.
 */
export function reportStyleToCssVars(style?: Partial<ReportStyleBase> | null): CSSProperties {
  const s = mergeWithDefaultStyle(style);
  const extraTight = s.tablePadYDeltaPx < -6 ? (s.tablePadYDeltaPx + 6) * 0.013 : 0;
  const lhNormal = Math.max(0.92, Number((1.24 + extraTight).toFixed(3)));
  const lhCompact = Math.max(0.92, Number((1.2 + extraTight).toFixed(3)));
  const lhDense = Math.max(0.9, Number((1.16 + extraTight).toFixed(3)));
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
    '--a5-table-lh': `${lhNormal}`,
    '--a5-table-lh-compact': `${lhCompact}`,
    '--a5-table-lh-dense': `${lhDense}`,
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
  for (const k of BASE_STYLE_KEYS) {
    if (a[k] !== b[k]) return false;
  }
  const poA = cleanPaperOverrides(a.paperOverrides);
  const poB = cleanPaperOverrides(b.paperOverrides);
  for (const pk of PAPER_KEYS) {
    const pA = poA?.[pk];
    const pB = poB?.[pk];
    if (!pA && !pB) continue;
    if (!pA || !pB) return false;
    for (const k of BASE_STYLE_KEYS) {
      if (pA[k] !== pB[k]) return false;
    }
  }
  return true;
}
