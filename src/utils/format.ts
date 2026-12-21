/** Pure formatting helpers for React views. */

export function fmtTime(iso: string | null | undefined): string {
  if (!iso) return 'Never';
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString(undefined, {
    month: 'short',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  });
}

export function fmtSize(bytes: number): string {
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
  if (bytes >= 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${bytes} B`;
}

export function suggestNextAcademicYear(years: string[]): string {
  let maxStart = 2026;
  for (const y of years) {
    const m = y.match(/(\d{4})/);
    if (m) {
      const n = parseInt(m[1], 10);
      if (n >= maxStart) maxStart = n;
    }
  }
  return `${maxStart + 1} - ${maxStart + 2}`;
}
