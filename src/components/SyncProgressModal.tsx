import { useEffect, useRef, useState } from 'react';
import { CloudIcon, RefreshIcon } from './Icons';

export interface SyncLogItem {
  id: number;
  time: string;
  text: string;
  kind: 'info' | 'updated' | 'unchanged' | 'parsed' | 'warn' | 'err';
}

export interface SyncProgressState {
  open: boolean;
  minimized: boolean;
  mode: 'drive' | 'local';
  title: string;
  running: boolean;
  stage: string;
  current: number;
  total: number;
  message: string;
  startedAt: number;
  finishedAt: number | null;
  filesDownloaded: number;
  filesSkipped: number;
  totalClasses: number;
  totalStudents: number;
  htmlFilesBuilt: number;
  warnings: string[];
  error: string | null;
  logs: SyncLogItem[];
}

export const INITIAL_SYNC_PROGRESS: SyncProgressState = {
  open: false,
  minimized: false,
  mode: 'drive',
  title: 'Syncing Data',
  running: false,
  stage: 'idle',
  current: 0,
  total: 0,
  message: '',
  startedAt: 0,
  finishedAt: null,
  filesDownloaded: 0,
  filesSkipped: 0,
  totalClasses: 0,
  totalStudents: 0,
  htmlFilesBuilt: 0,
  warnings: [],
  error: null,
  logs: [],
};

interface SyncProgressModalProps {
  sync: SyncProgressState;
  onMinimize: () => void;
  onRestore: () => void;
  onClose: () => void;
}

function fmtElapsed(ms: number): string {
  const sec = Math.max(0, Math.floor(ms / 1000));
  const m = Math.floor(sec / 60);
  const s = sec % 60;
  return `${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`;
}

function computePercent(sync: SyncProgressState): number {
  if (sync.stage === 'done') return 100;
  if (sync.stage === 'error') return Math.max(8, computeStepRatio(sync.current, sync.total) * 100);
  const ratio = computeStepRatio(sync.current, sync.total);

  if (sync.mode === 'drive') {
    switch (sync.stage) {
      case 'drive-scan':
        return Math.min(12, 5 + sync.current * 2);
      case 'drive-download':
      case 'drive-sync':
        return Math.round(12 + ratio * 56); // 12% -> 68%
      case 'sync-scan':
        return 70;
      case 'sync-parse':
      case 'sync':
        return Math.round(72 + ratio * 18); // 72% -> 90%
      case 'sync-done':
        return 90;
      case 'html-build':
        return Math.round(90 + ratio * 10); // 90% -> 100%
      default:
        return 5;
    }
  }

  switch (sync.stage) {
    case 'sync-scan':
      return 12;
    case 'sync-parse':
    case 'sync':
      return Math.round(15 + ratio * 60); // 15% -> 75%
    case 'sync-done':
      return 78;
    case 'html-build':
      return Math.round(78 + ratio * 22); // 78% -> 100%
    default:
      return 8;
  }
}

function computeStepRatio(current: number, total: number): number {
  if (total <= 0) return 0;
  return Math.min(1, Math.max(0, current / total));
}

function activePhaseIndex(sync: SyncProgressState): number {
  if (sync.stage === 'done') return 3;
  if (sync.mode === 'drive') {
    if (sync.stage === 'drive-scan') return 0;
    if (sync.stage === 'drive-download' || sync.stage === 'drive-sync') return 1;
    return 2; // sync-scan, sync-parse, sync-done, html-build
  }
  if (sync.stage === 'sync-scan') return 0;
  if (sync.stage === 'sync-parse' || sync.stage === 'sync') return 1;
  return 2; // sync-done, html-build
}

export function SyncProgressModal({
  sync,
  onMinimize,
  onRestore,
  onClose,
}: SyncProgressModalProps) {
  const [now, setNow] = useState(() => Date.now());
  const logRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!sync.open || !sync.running) return;
    setNow(Date.now());
    const id = setInterval(() => setNow(Date.now()), 500);
    return () => clearInterval(id);
  }, [sync.open, sync.running]);

  useEffect(() => {
    if (logRef.current) {
      logRef.current.scrollTop = logRef.current.scrollHeight;
    }
  }, [sync.logs.length]);

  if (!sync.open) return null;

  const pct = computePercent(sync);
  const elapsedMs = (sync.finishedAt ?? now) - (sync.startedAt || now);
  const elapsedTxt = fmtElapsed(elapsedMs);
  const phaseIdx = activePhaseIndex(sync);
  const isError = sync.stage === 'error' || Boolean(sync.error);
  const isDone = !sync.running && !isError;

  const steps =
    sync.mode === 'drive'
      ? ['1. Scan Drive', '2. Download Excel', '3. Parse & Build Data']
      : ['1. Scan Folders', '2. Parse Excel', '3. Build Report Data'];

  // Minimized floating status chip in bottom-right corner
  if (sync.minimized) {
    return (
      <button
        type="button"
        className={`sync-mini-pill ${isError ? 'err' : isDone ? 'done' : ''}`}
        onClick={onRestore}
        title="Click to open sync progress details"
      >
        <span className={`sync-mini-dot ${sync.running ? 'pulse' : ''}`} />
        <span className="sync-mini-text">
          {sync.running
            ? `${sync.mode === 'drive' ? 'Syncing Drive' : 'Syncing Data'} · ${pct}%`
            : isError
              ? 'Sync Failed — View Details'
              : `Sync Complete · ${sync.totalClasses} classes`}
        </span>
        <span className="sync-mini-time">{elapsedTxt}</span>
      </button>
    );
  }

  return (
    <div
      className="preview-backdrop open"
      style={{ zIndex: 280 }}
      onClick={(e) => {
        if (e.target === e.currentTarget && !sync.running) onClose();
      }}
    >
      <div className="dialog-modal sync-modal">
        <div className="dialog-head sync-dialog-head">
          <div className="sync-modal-title-wrap">
            <span className={`sync-head-icon ${sync.running ? 'spinning' : isDone ? 'done' : isError ? 'err' : ''}`}>
              {sync.mode === 'drive' ? <CloudIcon /> : <RefreshIcon />}
            </span>
            <div>
              <h2 className="sync-modal-h2">{sync.title}</h2>
              <div className="sync-head-sub">
                {sync.running
                  ? sync.mode === 'drive'
                    ? 'Menarik data Consolidation dari Google Drive & membangun data raport...'
                    : 'Memeriksa file Excel & membangun data raport terbaru...'
                  : isError
                    ? 'Proses sinkronisasi dihentikan karena error.'
                    : 'Semua data kelas & file raport A5 selesai diperbarui.'}
              </div>
            </div>
          </div>
          {!sync.running && (
            <button className="btn ghost sm" onClick={onClose}>
              Close
            </button>
          )}
        </div>

        <div className="dialog-body sync-modal-body">
          {/* 3-Step Phase Indicator */}
          <div className="sync-steps">
            {steps.map((label, idx) => {
              const stateCls =
                isDone || idx < phaseIdx
                  ? 'done'
                  : idx === phaseIdx && sync.running
                    ? 'active'
                    : idx === phaseIdx && isError
                      ? 'err'
                      : '';
              return (
                <div key={label} className={`sync-step ${stateCls}`}>
                  <span className="sync-step-dot" />
                  <span>{label}</span>
                </div>
              );
            })}
          </div>

          {/* Progress Bar + Live Message */}
          <div className="sync-progress-box">
            <div className="sync-progress-top">
              <span className="sync-current-msg" title={sync.message}>
                {sync.message || 'Menyiapkan sinkronisasi...'}
              </span>
              <span className="sync-pct-label">
                {sync.running && sync.stage === 'drive-scan' ? 'Scanning...' : `${pct}%`}
              </span>
            </div>
            <div className="sync-bar-track">
              <div
                className={`sync-bar-fill ${sync.running && sync.stage === 'drive-scan' ? 'indeterminate' : ''} ${isError ? 'err' : isDone ? 'done' : ''}`}
                style={{ width: `${Math.max(4, pct)}%` }}
              />
            </div>
          </div>

          {/* Compact Live Data Metrics */}
          <div className="sync-metrics-grid">
            <div className="sync-metric">
              <span className="sync-metric-lbl">
                {sync.mode === 'drive' ? 'Downloaded / Skip' : 'Updated'}
              </span>
              <span className="sync-metric-val">
                {sync.mode === 'drive'
                  ? sync.running
                    ? sync.stage === 'drive-download'
                      ? `${sync.current}/${sync.total || '?'}`
                      : '—'
                    : sync.filesSkipped > 0
                      ? `${sync.filesDownloaded} / ${sync.filesSkipped}`
                      : sync.filesDownloaded
                  : sync.total > 0
                    ? `${sync.current}/${sync.total}`
                    : sync.totalClasses || '—'}
              </span>
            </div>
            <div className="sync-metric">
              <span className="sync-metric-lbl">Classes Ready</span>
              <span className="sync-metric-val">{sync.totalClasses || '—'}</span>
            </div>
            <div className="sync-metric">
              <span className="sync-metric-lbl">Students</span>
              <span className="sync-metric-val">{sync.totalStudents || '—'}</span>
            </div>
            <div className="sync-metric">
              <span className="sync-metric-lbl">Elapsed</span>
              <span className="sync-metric-val">{elapsedTxt}</span>
            </div>
          </div>

          {/* Error or Warning Box */}
          {sync.error && (
            <div className="sync-alert err">
              <strong>Sync Error:</strong> {sync.error}
            </div>
          )}
          {!sync.error && sync.warnings.length > 0 && (
            <div className="sync-alert warn">
              <strong>{sync.warnings.length} Catatan:</strong> {sync.warnings[0]}
            </div>
          )}

          {/* Live File Activity Feed */}
          <div className="sync-log-wrap">
            <div className="sync-log-head">
              <span>Live Activity Log</span>
              <span>{sync.logs.length} event(s)</span>
            </div>
            <div ref={logRef} className="sync-log-list">
              {sync.logs.length === 0 ? (
                <div className="sync-log-empty">Menunggu respons dari server...</div>
              ) : (
                sync.logs.map((item) => (
                  <div key={item.id} className={`sync-log-row ${item.kind}`}>
                    <span className="sync-log-time">{item.time}</span>
                    <span className="sync-log-text">{item.text}</span>
                  </div>
                ))
              )}
            </div>
          </div>
        </div>

        <div className="dialog-foot">
          {sync.running ? (
            <>
              <span className="sync-foot-hint">
                Koneksi paralel aktif — kamu bisa lanjut kerja di background.
              </span>
              <button className="btn" onClick={onMinimize}>
                Run in Background
              </button>
            </>
          ) : (
            <>
              <span className="sync-foot-hint">
                {isDone
                  ? `${sync.totalClasses} kelas · ${sync.totalStudents} siswa siap cetak A5${
                      sync.htmlFilesBuilt > 0 ? ` (${sync.htmlFilesBuilt} file HTML dibangun)` : ''
                    }`
                  : 'Periksa koneksi internet atau akses sharing link Google Drive.'}
              </span>
              <button className="btn primary" onClick={onClose}>
                Done
              </button>
            </>
          )}
        </div>
      </div>
    </div>
  );
}
