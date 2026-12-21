import { useEffect, useState } from 'react';
import type { StudentSummaryDTO } from '../shared/types';

interface PreviewModalProps {
  open: boolean;
  gradeCode: string;
  students: StudentSummaryDTO[];
  index: number;
  htmlDoc: string;
  onClose: () => void;
  onNavigate: (nextIndex: number) => void;
  onPrint: (gradeCode: string, studentNo: number) => Promise<void>;
  onSavePdf: (gradeCode: string, studentNo: number) => Promise<void>;
  onOpenHtml: (htmlPath: string) => Promise<void>;
}

export function PreviewModal({
  open,
  gradeCode,
  students,
  index,
  htmlDoc,
  onClose,
  onNavigate,
  onPrint,
  onSavePdf,
  onOpenHtml,
}: PreviewModalProps) {
  const [printing, setPrinting] = useState(false);
  const [savingPdf, setSavingPdf] = useState(false);

  const student = students[index];

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
      if (e.key === 'ArrowRight' && students.length) {
        onNavigate((index + 1) % students.length);
      }
      if (e.key === 'ArrowLeft' && students.length) {
        onNavigate((index - 1 + students.length) % students.length);
      }
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [open, index, students.length, onClose, onNavigate]);

  if (!open || !student) return null;

  return (
    <div
      className="preview-backdrop open"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="preview-modal">
        <div className="preview-bar">
          <span className="p-title">
            {student.name} — Grade {gradeCode} (A5 · 3 Papers)
          </span>
          <div className="p-actions">
            <button
              className="btn sm"
              onClick={() => onNavigate((index - 1 + students.length) % students.length)}
            >
              &larr; Prev
            </button>
            <button
              className="btn sm"
              onClick={() => onNavigate((index + 1) % students.length)}
            >
              Next &rarr;
            </button>
            <button
              className="btn primary sm"
              disabled={printing}
              onClick={async () => {
                setPrinting(true);
                try {
                  await onPrint(gradeCode, student.no);
                } finally {
                  setPrinting(false);
                }
              }}
            >
              {printing ? 'Preparing...' : 'Print (A5)'}
            </button>
            <button
              className="btn sm"
              disabled={savingPdf}
              onClick={async () => {
                setSavingPdf(true);
                try {
                  await onSavePdf(gradeCode, student.no);
                } finally {
                  setSavingPdf(false);
                }
              }}
            >
              {savingPdf ? 'Saving PDF...' : 'Save PDF'}
            </button>
            <button className="btn sm" onClick={() => void onOpenHtml(student.htmlPath)}>
              Open HTML
            </button>
            <button className="btn ghost sm" onClick={onClose}>
              Close
            </button>
          </div>
        </div>
        <iframe className="preview-frame" title="A5 Report Preview" srcDoc={htmlDoc} />
      </div>
    </div>
  );
}
