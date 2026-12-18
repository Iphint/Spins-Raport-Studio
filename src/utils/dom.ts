/** Shared DOM & formatting helpers for the Desktop Renderer UI. */

export function esc(s: string | null | undefined): string {
  return String(s ?? '').replace(/[&<>"']/g, (c) =>
    ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c] || c)
  );
}

export function fmtTime(iso: string | null | undefined): string {
  if (!iso) return '—';
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString(undefined, {
    month: 'short',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
  });
}

export function isUserTypingInMain(): boolean {
  const el = document.activeElement;
  if (!el) return false;
  const scroll = document.getElementById('contentScroll');
  return Boolean(scroll && scroll.contains(el) && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA'));
}

export function showToast(msg: string): void {
  const bar = document.getElementById('progressBar')!;
  document.getElementById('progressText')!.textContent = msg;
  bar.classList.add('show');
}

export function hideToast(): void {
  document.getElementById('progressBar')!.classList.remove('show');
}
