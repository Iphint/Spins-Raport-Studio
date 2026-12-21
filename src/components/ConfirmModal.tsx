import { useEffect, useRef } from 'react';

export interface ConfirmOptions {
  title: string;
  message: string;
  detail?: string;
  confirmLabel?: string;
  cancelLabel?: string;
  danger?: boolean;
}

interface ConfirmModalProps {
  options: ConfirmOptions | null;
  onResolve: (confirmed: boolean) => void;
}

export function ConfirmModal({ options, onResolve }: ConfirmModalProps) {
  const noBtnRef = useRef<HTMLButtonElement | null>(null);

  useEffect(() => {
    if (!options) return;
    noBtnRef.current?.focus();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        onResolve(false);
      }
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [options, onResolve]);

  if (!options) return null;

  return (
    <div
      className="preview-backdrop open"
      style={{ zIndex: 300 }}
      onClick={(e) => {
        if (e.target === e.currentTarget) onResolve(false);
      }}
    >
      <div className="dialog-modal confirm-modal">
        <div className="dialog-head">
          <span className="dialog-title">{options.title}</span>
          <button className="btn ghost sm" onClick={() => onResolve(false)}>
            Close
          </button>
        </div>
        <div className="dialog-body">
          <p className="confirm-msg">{options.message}</p>
          {options.detail && <p className="dialog-desc">{options.detail}</p>}
          <div className="confirm-actions">
            <button ref={noBtnRef} className="btn" onClick={() => onResolve(false)}>
              {options.cancelLabel ?? 'No, Cancel'}
            </button>
            <button
              className={options.danger === false ? 'btn primary' : 'btn danger-solid'}
              onClick={() => onResolve(true)}
            >
              {options.confirmLabel ?? 'Yes, Continue'}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
