/**
 * Pure formatting helpers for SpInS A5 3-Paper Report Cards (Empty-Data Guard compliant).
 * Mirrors Rust backend domain rules so JSX Preview, HTML, Print, and PDF stay 100% consistent.
 */

import type { StudentRecordDTO } from '../shared/types';

const GRADE_ONLY_SUBJECTS = new Set([
  'mandarin',
  'hindi',
  'hindi / mandarin',
  'bahasa indonesia',
  'theology',
  'ppkn',
  'social studies & citizenship (ppkn)',
  'physical education (pe)',
  'physical education',
  'pe',
  'community service',
  'comunity service',
]);

export function isGradeOnlySubject(name: string): boolean {
  return GRADE_ONLY_SUBJECTS.has(name.trim().toLowerCase());
}

/**
 * Determines whether a subject is Non-Core (letter grade only, excluded from Grand Total)
 * or Core (numeric mark /100, included in Grand Total & Percentage), honoring per-class overrides.
 */
export function isNonCoreSubject(
  name: string,
  subjectModes?: Record<string, string> | null
): boolean {
  const key = name.trim().toLowerCase();
  const explicit = subjectModes?.[key];
  if (explicit === 'core') return false;
  if (explicit === 'non_core') return true;
  return isGradeOnlySubject(name);
}

export function a5SubjectLabel(name: string): string {
  const low = name.trim().toLowerCase();
  if (low === 'ppkn') return 'Social Studies & Citizenship (PPKN)';
  if (low === 'physical education (pe)' || low === 'pe') return 'Physical Education';
  return name;
}

/**
 * Resolves the printed subject display label for a specific class, preferring any
 * per-class custom subject label override over the default formatted Excel label.
 */
export function resolveSubjectLabel(
  name: string,
  subjectLabels?: Record<string, string> | null
): string {
  const key = name.trim().toLowerCase();
  const custom = subjectLabels?.[key]?.trim();
  if (custom) return custom;
  return a5SubjectLabel(name);
}

export function formatPeriodParens(raw: string): string {
  const inner = raw.trim().replace(/^\(+/, '').replace(/\)+$/, '').trim();
  if (!inner) return '';
  return `( ${inner} )`;
}

export function formatMark(mark: number | null | undefined): string {
  if (mark === null || mark === undefined || !Number.isFinite(mark)) return '';
  if (Math.abs(mark - Math.round(mark)) < 1e-9) {
    return String(Math.round(mark));
  }
  return mark.toFixed(1);
}

export function formatAttendanceSentence(
  student: StudentRecordDTO,
  totalSchoolDays: number | null | undefined
): string {
  if (!student.attendance) return '';
  const low = student.attendance.toLowerCase();
  if (low.includes('out of') || low.includes('days') || student.attendance.includes('%')) {
    return student.attendance;
  }
  if (student.attendanceDays !== null && student.attendanceDays !== undefined) {
    const d = student.attendanceDays;
    const unit = d === 1 ? 'day' : 'days';
    if (totalSchoolDays && totalSchoolDays > 0) {
      return `${d} ${unit} present out of ${totalSchoolDays} school days`;
    }
    return `${d} ${unit} present`;
  }
  return student.attendance;
}
