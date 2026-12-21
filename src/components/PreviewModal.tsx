import { useEffect, useState } from 'react';
import { A5StudentPapers } from '../reports/A5ReportSheet';
import '../reports/a5Report.css';
import type { AppAssetsDTO, ClassReportDataDTO } from '../shared/types';

interface PreviewModalProps {
  open: boolean;
  classData: ClassReportDataDTO | null;
  studentNo: number | null;
  assets: AppAssetsDTO;
  onClose: () => void;
  onSelectStudentNo: (nextStudentNo: number) => void;
  onPrint: (gradeCode: string, studentNo: number) => Promise<void>;
  onSavePdf: (gradeCode: string, studentNo: number) => Promise<void>;
  onOpenHtml: (gradeCode: string, studentNo: number) => Promise<void>;
}

export function PreviewModal({
  open,
  classData,
  studentNo,
  assets,
  onClose,
  onSelectStudentNo,
  onPrint,
  onSavePdf,
  onOpenHtml,
}: PreviewModalProps) {
  const [printing, setPrinting] = useState(false);
  const [savingPdf, setSavingPdf] = useState(false);

  const students = classData?.students ?? [];
  const currentIdx = Math.max(
    0,
    students.findIndex((s) => s.no === studentNo)
  );
  const student = students[currentIdx];

  useEffect(() => {
    if (!open || students.length === 0) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
      if (e.key === 'ArrowRight') {
        const next = students[(currentIdx + 1) % students.length];
        if (next) onSelectStudentNo(next.no);
      }
      if (e.key === 'ArrowLeft') {
        const prev = students[(currentIdx - 1 + students.length) % students.length];
        if (prev) onSelectStudentNo(prev.no);
      }
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [open, currentIdx, students, onClose, onSelectStudentNo]);

  if (!open || !classData || !student) return null;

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
            {student.name} — Grade {classData.gradeCode} (A5 · 3 Papers · Live JSX)
          </span>
          <div className="p-actions">
            <button
              className="btn sm"
              onClick={() => {
                const prev = students[(currentIdx - 1 + students.length) % students.length];
                if (prev) onSelectStudentNo(prev.no);
              }}
            >
              &larr; Prev
            </button>
            <button
              className="btn sm"
              onClick={() => {
                const next = students[(currentIdx + 1) % students.length];
                if (next) onSelectStudentNo(next.no);
              }}
            >
              Next &rarr;
            </button>
            <button
              className="btn primary sm"
              disabled={printing}
              onClick={async () => {
                setPrinting(true);
                try {
                  await onPrint(classData.gradeCode, student.no);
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
                  await onSavePdf(classData.gradeCode, student.no);
                } finally {
                  setSavingPdf(false);
                }
              }}
            >
              {savingPdf ? 'Saving PDF...' : 'Save PDF'}
            </button>
            <button
              className="btn sm"
              onClick={() => void onOpenHtml(classData.gradeCode, student.no)}
            >
              Open HTML
            </button>
            <button className="btn ghost sm" onClick={onClose}>
              Close
            </button>
          </div>
        </div>

        {/* Live React JSX A5 3-Paper Canvas — instant HMR when editing A5ReportSheet.tsx / a5Report.css */}
        <div className="preview-jsx-canvas">
          <div className="a5-doc">
            <A5StudentPapers
              student={student}
              options={classData.options}
              logoSealUri={assets.logoSealDataUri}
            />
          </div>
        </div>
      </div>
    </div>
  );
}
