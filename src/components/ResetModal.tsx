import { useEffect, useState } from 'react';

interface ResetModalProps {
  open: boolean;
  classCount: number;
  studentCount: number;
  onClose: () => void;
  onRunReset: (mode: 'output_only' | 'full') => Promise<void>;
}

export function ResetModal({
  open,
  classCount,
  studentCount,
  onClose,
  onRunReset,
}: ResetModalProps) {
  const [busyMode, setBusyMode] = useState<'output_only' | 'full' | null>(null);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [open, onClose]);

  if (!open) return null;

  const trigger = async (mode: 'output_only' | 'full') => {
    setBusyMode(mode);
    try {
      await onRunReset(mode);
    } finally {
      setBusyMode(null);
    }
  };

  return (
    <div
      className="preview-backdrop open"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="dialog-modal">
        <div className="dialog-head">
          <span className="dialog-title">Reset &amp; Clear Data</span>
          <button className="btn ghost sm" onClick={onClose}>
            Close
          </button>
        </div>
        <div className="dialog-body">
          <p className="dialog-desc">
            Currently loaded: {classCount} class(es), {studentCount} student(s). Choose how you
            want to reset:
          </p>

          <div className="reset-opt">
            <div className="reset-opt-info">
              <strong>Reset Output &amp; Settings Only</strong>
              <div className="reset-opt-sub">
                Clears generated A5 reports &amp; PDFs and resets Period, Issue Date, School Days,
                and Next Class toggles, then rebuilds fresh from your <code>Consolidation/</code>{' '}
                folder.
              </div>
            </div>
            <button
              className="btn"
              disabled={busyMode !== null}
              onClick={() => void trigger('output_only')}
            >
              {busyMode === 'output_only' ? 'Resetting...' : 'Reset Output'}
            </button>
          </div>

          <div className="reset-opt danger-opt">
            <div className="reset-opt-info">
              <strong>Full Reset (Delete Workspace Consolidation &amp; Upload Ulang)</strong>
              <div className="reset-opt-sub">
                Deletes the copied Excel files inside <code>&lt;OutputDir&gt;/Consolidation/</code>,
                clears all generated A5 reports &amp; PDFs, and resets all settings so you can
                upload a brand-new folder. (Your original external folders outside the workspace are
                never touched.)
              </div>
            </div>
            <button
              className="btn danger-solid"
              disabled={busyMode !== null}
              onClick={() => void trigger('full')}
            >
              {busyMode === 'full' ? 'Resetting...' : 'Clear All & Reset'}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
