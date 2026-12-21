import { useState } from 'react';
import type { AppStateSnapshot } from '../shared/types';

interface AuditViewProps {
  state: AppStateSnapshot;
  searchQuery: string;
}

const SEV_ORDER: Record<string, number> = { ERROR: 0, WARNING: 1, INFO: 2 };

export function AuditView({ state, searchQuery }: AuditViewProps) {
  const [filter, setFilter] = useState<'ISSUES' | 'ALL'>('ISSUES');
  const t = state.auditTotals;
  const q = searchQuery.trim().toLowerCase();

  const list = state.issues
    .filter((i) => filter === 'ALL' || i.severity !== 'INFO')
    .filter(
      (i) =>
        !q ||
        `${i.grade} ${i.student} ${i.field} ${i.code} ${i.message}`.toLowerCase().includes(q)
    )
    .sort((a, b) => (SEV_ORDER[a.severity] ?? 9) - (SEV_ORDER[b.severity] ?? 9))
    .slice(0, 400);

  return (
    <>
      <div className="main-head">
        <div className="main-head-info">
          <h1>Data Audit</h1>
          <div className="sub">
            Empty-Data Guard active &middot; Empty, dash, and malformed cells remain strictly blank
            on report cards.
          </div>
        </div>
        <div className="head-actions">
          <button
            className={`btn ${filter === 'ISSUES' ? 'active-tab' : ''}`}
            onClick={() => setFilter('ISSUES')}
          >
            Errors &amp; Warnings ({t.errors + t.warnings})
          </button>
          <button
            className={`btn ${filter === 'ALL' ? 'active-tab' : ''}`}
            onClick={() => setFilter('ALL')}
          >
            All Items ({state.issues.length})
          </button>
        </div>
      </div>

      <div className="content-scroll">
        <div className="audit-stats">
          <span className="c-err">
            <strong>{t.errors}</strong> Errors
          </span>
          <span className="c-warn">
            <strong>{t.warnings}</strong> Warnings
          </span>
          <span>
            <strong>{t.emptyMarks}</strong> Empty Marks
          </span>
          <span>
            <strong>{t.emptyComments}</strong> Empty Comments
          </span>
          <span>
            <strong>{t.emptyAttendance}</strong> Empty Attendance
          </span>
        </div>

        <div className="panel-card">
          <div className="table-wrap">
            <table>
              <thead>
                <tr>
                  <th>Severity</th>
                  <th>Grade</th>
                  <th>Student</th>
                  <th>Field</th>
                  <th>Cell</th>
                  <th>Details</th>
                </tr>
              </thead>
              <tbody>
                {list.length === 0 ? (
                  <tr>
                    <td colSpan={6} className="muted">
                      No audit items match the current filter.
                    </td>
                  </tr>
                ) : (
                  list.map((i, idx) => (
                    <tr key={`${i.grade}-${i.cell}-${idx}`}>
                      <td>
                        <span className={`sev-tag ${i.severity}`}>{i.severity}</span>
                      </td>
                      <td>
                        <strong>{i.grade}</strong>
                      </td>
                      <td>{i.student}</td>
                      <td>{i.field}</td>
                      <td className="muted" style={{ fontFamily: 'monospace', fontSize: 11.5 }}>
                        {i.cell}
                      </td>
                      <td>{i.message}</td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          </div>
        </div>
      </div>
    </>
  );
}
