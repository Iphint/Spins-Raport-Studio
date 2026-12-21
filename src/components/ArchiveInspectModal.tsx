import { useEffect } from 'react';
import type { ArchiveInspectDTO } from '../shared/types';
import { fmtTime } from '../utils/format';

interface ArchiveInspectModalProps {
  data: ArchiveInspectDTO | null;
  onClose: () => void;
}

export function ArchiveInspectModal({ data, onClose }: ArchiveInspectModalProps) {
  useEffect(() => {
    if (!data) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [data, onClose]);

  if (!data) return null;

  const totalStu = data.classes.reduce((sum, c) => sum + c.studentCount, 0);

  return (
    <div
      className="preview-backdrop open"
      style={{ zIndex: 250 }}
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="preview-modal" style={{ height: '86vh' }}>
        <div className="preview-bar">
          <span className="p-title">
            Archive DB — Academic Year {data.academicYear} · {data.termLabel}
          </span>
          <div className="p-actions">
            <button className="btn ghost sm" onClick={onClose}>
              Close
            </button>
          </div>
        </div>
        <div className="content-scroll" style={{ background: 'var(--bg)' }}>
          <div className="sig-bar meta-bar" style={{ alignItems: 'center', justifyContent: 'space-between' }}>
            <div>
              <strong>
                Academic Year {data.academicYear} &middot; {data.termLabel}
              </strong>
              <div className="setting-desc">
                Saved: {fmtTime(data.savedAt)} &middot; {data.classes.length} classes &middot;{' '}
                {totalStu} students
                {data.reportPeriod ? ` · ( ${data.reportPeriod} )` : ''}
                {data.issueDate ? ` · Date: ${data.issueDate}` : ''}
              </div>
              <div className="setting-desc">
                <code>{data.dbPath}</code>
              </div>
            </div>
          </div>

          {data.classes.map((c) => (
            <div className="panel-card" key={c.gradeCode}>
              <div className="panel-card-head">
                <h2>
                  {c.gradeDisplay} ({c.level}) &middot; {c.studentCount} students
                </h2>
                {c.promotionText && <span className="pill-badge">{c.promotionText}</span>}
              </div>
              <div className="table-wrap">
                <table>
                  <thead>
                    <tr>
                      <th className="num">#</th>
                      <th>Student</th>
                      <th className="center">Subjects</th>
                      <th className="num">Avg</th>
                      <th className="center">Grade</th>
                      <th className="num">Attendance</th>
                    </tr>
                  </thead>
                  <tbody>
                    {c.students.map((s) => (
                      <tr key={s.no}>
                        <td className="num muted" style={{ width: 42 }}>
                          {s.no}
                        </td>
                        <td>
                          <strong>{s.name}</strong>
                        </td>
                        <td className="center">
                          {s.assessed}/{s.totalSubjects}
                        </td>
                        <td className="num">{s.avg}</td>
                        <td className="center">
                          <strong>{s.grade}</strong>
                        </td>
                        <td className="num">{s.attendance}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
