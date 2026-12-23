import { useEffect, useRef, useState } from 'react';
import type { TauriDesktopBridge } from '../api/tauriBridge';
import type { ConfirmOptions } from '../components/ConfirmModal';
import { PrinterIcon } from '../components/Icons';
import { A5StudentPapers } from '../reports/A5ReportSheet';
import '../reports/a5Report.css';
import { exportTargetPdfFromJsx } from '../reports/jsxReportService';
import {
  DEFAULT_REPORT_STYLE,
  mergeWithDefaultStyle,
  stylesEqual,
} from '../reports/reportStyleCss';
import type {
  AppStateSnapshot,
  ClassReportDataDTO,
  ReportStyleConfig,
} from '../shared/types';

interface ReportStyleViewProps {
  api: TauriDesktopBridge;
  state: AppStateSnapshot;
  selectedGrade: string | null;
  onStateChange: (next: AppStateSnapshot) => void;
  onToast: (msg: string) => void;
  onConfirm: (opts: ConfirmOptions) => Promise<boolean>;
}

interface NumberControlProps {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  unit?: string;
  signed?: boolean;
  onChange: (next: number) => void;
  bold?: boolean;
  onToggleBold?: () => void;
}

function clampRound(val: number, min: number, max: number, step: number): number {
  const clamped = Math.min(max, Math.max(min, val));
  const decimals = step < 1 ? (String(step).split('.')[1]?.length ?? 1) : 0;
  return Number(clamped.toFixed(decimals));
}

function StyleNumberControl({
  label,
  value,
  min,
  max,
  step,
  unit = 'px',
  signed = false,
  onChange,
  bold,
  onToggleBold,
}: NumberControlProps) {
  const [editing, setEditing] = useState(false);
  const [rawText, setRawText] = useState(String(value));

  useEffect(() => {
    if (!editing) {
      setRawText(`${signed && value > 0 ? '+' : ''}${value}`);
    }
  }, [value, editing, signed]);

  const commitText = () => {
    setEditing(false);
    const parsed = Number.parseFloat(rawText.replace(/[^\d.+-]/g, ''));
    if (Number.isFinite(parsed)) {
      onChange(clampRound(parsed, min, max, step));
    } else {
      setRawText(`${signed && value > 0 ? '+' : ''}${value}`);
    }
  };

  return (
    <div className="style-row">
      <div className="style-row-head">
        <span className="style-row-label">{label}</span>
        <div className="style-row-controls">
          <div className="stepper">
            <button
              type="button"
              className="step-btn"
              onClick={() => onChange(clampRound(value - step, min, max, step))}
              title={`Decrease ${label}`}
            >
              &minus;
            </button>
            <span className="step-val-wrap">
              <input
                type="text"
                inputMode="decimal"
                className="step-input"
                value={rawText}
                onFocus={(e) => {
                  setEditing(true);
                  e.target.select();
                }}
                onChange={(e) => setRawText(e.target.value)}
                onBlur={commitText}
                onKeyDown={(e) => {
                  if (e.key === 'Enter') {
                    e.currentTarget.blur();
                  } else if (e.key === 'Escape') {
                    setEditing(false);
                    setRawText(`${signed && value > 0 ? '+' : ''}${value}`);
                    e.currentTarget.blur();
                  }
                }}
                aria-label={label}
              />
              <span className="step-unit">{unit}</span>
            </span>
            <button
              type="button"
              className="step-btn"
              onClick={() => onChange(clampRound(value + step, min, max, step))}
              title={`Increase ${label}`}
            >
              +
            </button>
          </div>
          {onToggleBold && (
            <button
              type="button"
              className={`bold-btn ${bold ? 'on' : ''}`}
              onClick={onToggleBold}
              title={bold ? 'Bold ON (click for Regular)' : 'Regular (click for Bold)'}
            >
              B
            </button>
          )}
        </div>
      </div>
      <input
        className="style-slider"
        type="range"
        min={min}
        max={max}
        step={step}
        value={Math.min(max, Math.max(min, value))}
        onChange={(e) => onChange(clampRound(Number(e.target.value), min, max, step))}
      />
    </div>
  );
}

export function ReportStyleView({
  api,
  state,
  selectedGrade,
  onStateChange,
  onToast,
  onConfirm,
}: ReportStyleViewProps) {
  const styleStore = state.reportStyle ?? {
    global: DEFAULT_REPORT_STYLE,
    classOverrides: {},
  };
  const overrideGrades = Object.keys(styleStore.classOverrides);

  // 'global' = Massive (All Classes) | 'class' = Custom override for 1 specific class
  const [scopeMode, setScopeMode] = useState<'global' | 'class'>('global');
  const [targetGrade, setTargetGrade] = useState<string>(
    selectedGrade ?? state.classes[0]?.gradeCode ?? ''
  );
  const [previewGrade, setPreviewGrade] = useState<string>(
    selectedGrade ?? state.classes[0]?.gradeCode ?? ''
  );
  const [previewData, setPreviewData] = useState<ClassReportDataDTO | null>(null);
  const [previewStudentNo, setPreviewStudentNo] = useState<number>(1);
  const [zoom, setZoom] = useState<number>(0.82);
  const [saving, setSaving] = useState(false);
  const [testingPrint, setTestingPrint] = useState(false);

  const activeGrade = scopeMode === 'class' ? targetGrade : previewGrade;
  const hasClassOverride = Boolean(
    scopeMode === 'class' && targetGrade && styleStore.classOverrides[targetGrade]
  );

  // Resolve initial style for the active scope
  const persistedStyle =
    scopeMode === 'class' && targetGrade && styleStore.classOverrides[targetGrade]
      ? mergeWithDefaultStyle(styleStore.classOverrides[targetGrade])
      : mergeWithDefaultStyle(styleStore.global);

  const [draft, setDraft] = useState<ReportStyleConfig>(persistedStyle);
  const saveTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  // General (All Classes) Report Title, SpInS Subtitle & Period (Half Yearly vs Yearly / Final)
  const [draftReportTitle, setDraftReportTitle] = useState<string>(
    state.reportMeta.reportTitle ?? ''
  );
  const [draftSpinsSubtitle, setDraftSpinsSubtitle] = useState<string>(
    state.reportMeta.spinsSubtitle ?? ''
  );
  const [draftReportPeriod, setDraftReportPeriod] = useState<string>(
    state.reportMeta.reportPeriod ?? ''
  );
  const headingFocusedRef = useRef(false);
  const headingSaveTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  useEffect(() => {
    if (!headingFocusedRef.current) {
      setDraftReportTitle(state.reportMeta.reportTitle ?? '');
      setDraftSpinsSubtitle(state.reportMeta.spinsSubtitle ?? '');
      setDraftReportPeriod(state.reportMeta.reportPeriod ?? '');
    }
  }, [
    state.reportMeta.reportTitle,
    state.reportMeta.spinsSubtitle,
    state.reportMeta.reportPeriod,
  ]);

  const persistReportHeading = async (
    nextTitle: string,
    nextSpinsSub: string,
    nextPeriod: string
  ) => {
    setSaving(true);
    try {
      const nextState = await api.saveReportMeta(
        nextTitle.trim(),
        nextPeriod.trim(),
        state.reportMeta.issueDate,
        state.reportMeta.totalSchoolDays,
        nextSpinsSub.trim()
      );
      onStateChange(nextState);
    } catch (err) {
      onToast(`Failed saving report heading: ${String(err)}`);
    } finally {
      setSaving(false);
    }
  };

  const scheduleHeadingSave = (
    nextTitle: string,
    nextSpinsSub: string,
    nextPeriod: string,
    immediate = false
  ) => {
    if (headingSaveTimerRef.current) clearTimeout(headingSaveTimerRef.current);
    if (immediate) {
      void persistReportHeading(nextTitle, nextSpinsSub, nextPeriod);
      return;
    }
    headingSaveTimerRef.current = setTimeout(() => {
      void persistReportHeading(nextTitle, nextSpinsSub, nextPeriod);
    }, 350);
  };

  // Keep valid target/preview grade when classes list updates
  useEffect(() => {
    if (state.classes.length === 0) return;
    if (!state.classes.some((c) => c.gradeCode === targetGrade)) {
      setTargetGrade(state.classes[0].gradeCode);
    }
    if (!state.classes.some((c) => c.gradeCode === previewGrade)) {
      setPreviewGrade(state.classes[0].gradeCode);
    }
  }, [state.classes, targetGrade, previewGrade]);

  // Sync draft when switching scope or class
  useEffect(() => {
    setDraft(persistedStyle);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [scopeMode, targetGrade, state.reportStyle]);

  // Load real class student data for live A5 Preview
  useEffect(() => {
    if (!activeGrade) {
      setPreviewData(null);
      return;
    }
    let alive = true;
    void api
      .getClassReportData(activeGrade)
      .then((data) => {
        if (!alive) return;
        setPreviewData(data);
        setPreviewStudentNo((cur) =>
          data.students.some((s) => s.no === cur) ? cur : (data.students[0]?.no ?? 1)
        );
      })
      .catch(() => {
        if (alive) setPreviewData(null);
      });
    return () => {
      alive = false;
    };
  }, [api, activeGrade, state.reportMeta]);

  const persistStyle = async (nextStyle: ReportStyleConfig, mode: 'global' | 'class', grade: string) => {
    setSaving(true);
    try {
      const nextState =
        mode === 'global'
          ? await api.saveGlobalReportStyle(nextStyle, false)
          : await api.saveClassReportStyle(grade, nextStyle);
      onStateChange(nextState);
    } catch (err) {
      onToast(`Failed saving report style: ${String(err)}`);
    } finally {
      setSaving(false);
    }
  };

  const updateDraft = (patch: Partial<ReportStyleConfig>) => {
    const next = { ...draft, ...patch };
    setDraft(next);
    if (saveTimerRef.current) clearTimeout(saveTimerRef.current);
    const curMode = scopeMode;
    const curGrade = targetGrade;
    saveTimerRef.current = setTimeout(() => {
      void persistStyle(next, curMode, curGrade);
    }, 220);
  };

  const currentStudent =
    previewData?.students.find((s) => s.no === previewStudentNo) ?? previewData?.students[0] ?? null;

  const isDefault = stylesEqual(draft, DEFAULT_REPORT_STYLE);
  const overflowRisk =
    (currentStudent?.subjects.length ?? 0) >= 12 &&
    (draft.tableFontDeltaPx >= 1.5 || draft.tablePadYDeltaPx >= 1.5 || draft.logoSizePx >= 88);

  return (
    <>
      <div className="main-head">
        <div className="main-head-info">
          <h1>Report Style &amp; Typography</h1>
          <div className="sub">
            Atur ukuran font, <strong>Bold</strong>, dan jarak secara <strong>Massive (Semua Kelas)</strong>{' '}
            atau <strong>Custom per Kelas</strong> — langsung berlaku ke Preview, Print, HTML, &amp; PDF.
          </div>
        </div>
        <div className="head-actions">
          <span className={`style-save-badge ${saving ? 'saving' : ''}`}>
            {saving ? 'Saving...' : 'Auto-Saved'}
          </span>
          {currentStudent && activeGrade && (
            <button
              className="btn primary"
              disabled={testingPrint}
              onClick={async () => {
                setTestingPrint(true);
                if (saveTimerRef.current) {
                  clearTimeout(saveTimerRef.current);
                  await persistStyle(draft, scopeMode, targetGrade);
                }
                onToast(`Generating Test A5 PDF for ${currentStudent.name} (Grade ${activeGrade})...`);
                try {
                  const res = await exportTargetPdfFromJsx(
                    api,
                    activeGrade,
                    currentStudent.no,
                    true,
                    state.assets
                  );
                  onStateChange(res.state);
                  onToast(
                    res.ok && !res.error
                      ? `Opened Test A5 PDF (${res.pageCount || 3} pages) — cek hasil print & skala!`
                      : `Test Print error: ${res.error ?? 'Unknown error'}`
                  );
                } catch (err) {
                  onToast(`Test Print failed: ${String(err)}`);
                } finally {
                  setTestingPrint(false);
                }
              }}
            >
              <PrinterIcon />
              <span>{testingPrint ? 'Preparing...' : 'Test Print (A5)'}</span>
            </button>
          )}
          <button
            className="btn"
            disabled={scopeMode === 'global' ? isDefault && overrideGrades.length === 0 : !hasClassOverride}
            onClick={async () => {
              if (scopeMode === 'class' && targetGrade) {
                const next = await api.saveClassReportStyle(targetGrade, null);
                onStateChange(next);
                onToast(`Grade ${targetGrade} reverted to Global (Massive) report style.`);
                return;
              }
              const ok = await onConfirm({
                title: 'Reset All Report Styles to Official SpInS Default',
                message: 'Kembalikan seluruh pengaturan ukuran font, bold, dan jarak ke default resmi SpInS?',
                detail:
                  'Semua pengaturan Global (Massive) dan Custom per Kelas akan dikembalikan ke standar awal.',
                confirmLabel: 'Yes, Reset Default',
                cancelLabel: 'No, Cancel',
                danger: true,
              });
              if (!ok) return;
              const next = await api.resetReportStyle(null);
              onStateChange(next);
              onToast('Report style reset to official SpInS default.');
            }}
          >
            {scopeMode === 'class' ? 'Revert to Global' : 'Reset Default'}
          </button>
        </div>
      </div>

      {/* Scope Bar: Massive (All Classes) vs Custom per Class */}
      <div className="style-scope-bar">
        <div className="scope-tabs">
          <button
            type="button"
            className={`scope-tab ${scopeMode === 'global' ? 'active' : ''}`}
            onClick={() => setScopeMode('global')}
          >
            All Classes (Massive)
          </button>
          <button
            type="button"
            className={`scope-tab ${scopeMode === 'class' ? 'active' : ''}`}
            disabled={state.classes.length === 0}
            onClick={() => setScopeMode('class')}
          >
            Custom per Class
            {overrideGrades.length > 0 && (
              <span className="scope-pill">{overrideGrades.length} custom</span>
            )}
          </button>
        </div>

        <div className="scope-right">
          {scopeMode === 'global' ? (
            <>
              {overrideGrades.length > 0 && (
                <button
                  type="button"
                  className="btn sm"
                  title="Timpa semua custom per kelas agar seragam mengikuti pengaturan Global ini"
                  onClick={async () => {
                    const ok = await onConfirm({
                      title: 'Apply Massive to ALL Classes',
                      message: `Terapkan style ini secara massive ke SEMUA kelas dan hapus ${overrideGrades.length} custom override?`,
                      detail: `Kelas dengan custom override saat ini: ${overrideGrades.join(', ')}.`,
                      confirmLabel: 'Yes, Apply to All',
                      cancelLabel: 'No, Cancel',
                    });
                    if (!ok) return;
                    const next = await api.saveGlobalReportStyle(draft, true);
                    onStateChange(next);
                    onToast('Applied this style massively to ALL classes.');
                  }}
                >
                  Apply to ALL ({overrideGrades.length} overrides)
                </button>
              )}
              {state.classes.length > 0 && (
                <label className="scope-select-wrap">
                  <span>Preview Class:</span>
                  <select
                    value={previewGrade}
                    onChange={(e) => setPreviewGrade(e.target.value)}
                  >
                    {state.classes.map((c) => (
                      <option key={c.gradeCode} value={c.gradeCode}>
                        {c.gradeDisplay} ({c.students[0]?.totalSubjects ?? 0} mapel)
                      </option>
                    ))}
                  </select>
                </label>
              )}
            </>
          ) : (
            <>
              <label className="scope-select-wrap">
                <span>Target Class:</span>
                <select
                  value={targetGrade}
                  onChange={(e) => setTargetGrade(e.target.value)}
                >
                  {state.classes.map((c) => {
                    const isCust = Boolean(styleStore.classOverrides[c.gradeCode]);
                    return (
                      <option key={c.gradeCode} value={c.gradeCode}>
                        {c.gradeDisplay}
                        {isCust ? ' ★ Custom' : ' (Global)'}
                      </option>
                    );
                  })}
                </select>
              </label>
              <button
                type="button"
                className="btn sm"
                title="Salin style kelas ini menjadi Global Massive untuk semua kelas"
                onClick={async () => {
                  const ok = await onConfirm({
                    title: `Apply Grade ${targetGrade} Style to All Classes`,
                    message: `Jadikan tampilan Grade ${targetGrade} sebagai style Global (Massive) untuk semua kelas?`,
                    confirmLabel: 'Yes, Apply Massive',
                    cancelLabel: 'No, Cancel',
                  });
                  if (!ok) return;
                  const next = await api.saveGlobalReportStyle(draft, true);
                  onStateChange(next);
                  setScopeMode('global');
                  onToast(`Style Grade ${targetGrade} applied massively to all classes.`);
                }}
              >
                Apply to All (Massive)
              </button>
            </>
          )}

          {previewData && previewData.students.length > 0 && (
            <label className="scope-select-wrap">
              <span>Student:</span>
              <select
                value={previewStudentNo}
                onChange={(e) => setPreviewStudentNo(Number(e.target.value))}
              >
                {previewData.students.map((s) => (
                  <option key={s.no} value={s.no}>
                    #{String(s.no).padStart(2, '0')} {s.name}
                  </option>
                ))}
              </select>
            </label>
          )}
        </div>
      </div>

      {/* Main Split-Screen Studio: Left Controls + Right Live A5 Preview */}
      <div className="style-studio-grid">
        <div className="style-controls-pane">
          {scopeMode === 'class' && targetGrade && (
            <div className={`scope-status-banner ${hasClassOverride ? 'custom' : ''}`}>
              {hasClassOverride ? (
                <>
                  <strong>Custom Override Aktif</strong> untuk <strong>Grade {targetGrade}</strong>.
                  Perubahan di sini hanya memengaruhi kelas ini.
                </>
              ) : (
                <>
                  <strong>Grade {targetGrade}</strong> saat ini mengikuti <strong>Global (Massive)</strong>.
                  Ubah slider atau tombol <strong>B</strong> di bawah untuk membuat custom khusus kelas ini.
                </>
              )}
            </div>
          )}

          {overflowRisk && (
            <div className="scope-warn-banner">
              Perhatian: Kelas ini memiliki {currentStudent?.subjects.length} mapel — ukuran tabel/logo
              besar bisa mendekati batas 3 halaman A5. Cek hasil via tombol <strong>Test Print (A5)</strong>.
            </div>
          )}

          {scopeMode === 'global' && (
            <div className="style-card">
              <div className="style-card-title">Report Heading (Half Yearly / Final — All Classes)</div>
              <div className="preset-chip-row">
                {[
                  { label: 'Half Yearly', val: 'HALF YEARLY REPORT CARD' },
                  { label: 'Yearly', val: 'YEARLY REPORT CARD' },
                  { label: 'Final', val: 'FINAL REPORT CARD' },
                  { label: 'Semester 2', val: 'SECOND SEMESTER EXAMINATION' },
                  { label: 'Auto (Excel)', val: '' },
                ].map((preset) => {
                  const active = draftReportTitle.trim().toUpperCase() === preset.val;
                  return (
                    <button
                      key={preset.label}
                      type="button"
                      className={`preset-chip ${active ? 'active' : ''}`}
                      onClick={() => {
                        setDraftReportTitle(preset.val);
                        scheduleHeadingSave(preset.val, draftSpinsSubtitle, draftReportPeriod, true);
                      }}
                    >
                      {preset.label}
                    </button>
                  );
                })}
              </div>
              <div className="style-row">
                <span className="style-row-label">Report Title (Paper 1, 2 &amp; 3)</span>
                <input
                  type="text"
                  className="style-text-input"
                  value={draftReportTitle}
                  placeholder="Auto from Excel (e.g. HALF YEARLY REPORT CARD)"
                  onFocus={() => {
                    headingFocusedRef.current = true;
                  }}
                  onBlur={() => {
                    headingFocusedRef.current = false;
                  }}
                  onChange={(e) => {
                    const v = e.target.value;
                    setDraftReportTitle(v);
                    scheduleHeadingSave(v, draftSpinsSubtitle, draftReportPeriod);
                  }}
                />
              </div>
              <div className="style-row">
                <span className="style-row-label">SpInS Subtitle (Paper 2)</span>
                <input
                  type="text"
                  className="style-text-input"
                  value={draftSpinsSubtitle}
                  placeholder="Default: SpInS Integrated Subject (SpInS)"
                  onFocus={() => {
                    headingFocusedRef.current = true;
                  }}
                  onBlur={() => {
                    headingFocusedRef.current = false;
                  }}
                  onChange={(e) => {
                    const v = e.target.value;
                    setDraftSpinsSubtitle(v);
                    scheduleHeadingSave(draftReportTitle, v, draftReportPeriod);
                  }}
                />
              </div>
              <div className="style-row">
                <span className="style-row-label">Report Period (below Title)</span>
                <input
                  type="text"
                  className="style-text-input"
                  value={draftReportPeriod}
                  placeholder="e.g. December 2026 or June 2026"
                  onFocus={() => {
                    headingFocusedRef.current = true;
                  }}
                  onBlur={() => {
                    headingFocusedRef.current = false;
                  }}
                  onChange={(e) => {
                    const v = e.target.value;
                    setDraftReportPeriod(v);
                    scheduleHeadingSave(draftReportTitle, draftSpinsSubtitle, v);
                  }}
                />
              </div>
            </div>
          )}

          <div className="style-card">
            <div className="style-card-title">Logo &amp; Header</div>
            <StyleNumberControl
              label="SpInS Logo Size"
              value={draft.logoSizePx}
              min={20}
              max={300}
              step={2}
              onChange={(v) => updateDraft({ logoSizePx: v })}
            />
            <StyleNumberControl
              label="Achievement Record"
              value={draft.headingSizePx}
              min={6}
              max={100}
              step={0.5}
              onChange={(v) => updateDraft({ headingSizePx: v })}
              bold={draft.headingBold}
              onToggleBold={() => updateDraft({ headingBold: !draft.headingBold })}
            />
            <StyleNumberControl
              label="Academic Year"
              value={draft.yearSizePx}
              min={6}
              max={100}
              step={0.5}
              onChange={(v) => updateDraft({ yearSizePx: v })}
              bold={draft.yearBold}
              onToggleBold={() => updateDraft({ yearBold: !draft.yearBold })}
            />
          </div>

          <div className="style-card">
            <div className="style-card-title">Name &amp; Grade (Monotype Corsiva)</div>
            <StyleNumberControl
              label="Name & Grade"
              value={draft.studentRowSizePx}
              min={6}
              max={100}
              step={0.5}
              onChange={(v) => updateDraft({ studentRowSizePx: v })}
              bold={draft.studentRowBold}
              onToggleBold={() => updateDraft({ studentRowBold: !draft.studentRowBold })}
            />
          </div>

          <div className="style-card">
            <div className="style-card-title">Report Title &amp; Period</div>
            <StyleNumberControl
              label="Report Card Title"
              value={draft.reportTitleSizePx}
              min={6}
              max={100}
              step={0.5}
              onChange={(v) => updateDraft({ reportTitleSizePx: v })}
              bold={draft.reportTitleBold}
              onToggleBold={() => updateDraft({ reportTitleBold: !draft.reportTitleBold })}
            />
            <StyleNumberControl
              label="SpInS Subtitle (Paper 2)"
              value={draft.spinsSubtitleSizePx}
              min={6}
              max={100}
              step={0.5}
              onChange={(v) => updateDraft({ spinsSubtitleSizePx: v })}
              bold={draft.spinsSubtitleBold}
              onToggleBold={() => updateDraft({ spinsSubtitleBold: !draft.spinsSubtitleBold })}
            />
            <StyleNumberControl
              label="Period ( Month Year )"
              value={draft.periodSizePx}
              min={6}
              max={100}
              step={0.5}
              onChange={(v) => updateDraft({ periodSizePx: v })}
              bold={draft.periodBold}
              onToggleBold={() => updateDraft({ periodBold: !draft.periodBold })}
            />
            <StyleNumberControl
              label="Gap Title ↔ Period"
              value={draft.titleToPeriodGapPx}
              min={0}
              max={60}
              step={0.5}
              onChange={(v) => updateDraft({ titleToPeriodGapPx: v })}
            />
            <StyleNumberControl
              label="Gap Period ↔ Table"
              value={draft.periodToTableGapPx}
              min={0}
              max={60}
              step={0.5}
              onChange={(v) => updateDraft({ periodToTableGapPx: v })}
            />
          </div>

          <div className="style-card">
            <div className="style-card-title">Subjects &amp; Activity Tables</div>
            <StyleNumberControl
              label="Table Font Scale"
              value={draft.tableFontDeltaPx}
              min={-6}
              max={88}
              step={0.5}
              signed
              onChange={(v) => updateDraft({ tableFontDeltaPx: v })}
            />
            <StyleNumberControl
              label="Row Padding (Top/Bottom)"
              value={draft.tablePadYDeltaPx}
              min={-4}
              max={40}
              step={0.5}
              signed
              onChange={(v) => updateDraft({ tablePadYDeltaPx: v })}
            />
            <div className="style-toggle-row">
              <span>Subject / Activity Names</span>
              <button
                type="button"
                className={`bold-pill ${draft.subjectBold ? 'on' : ''}`}
                onClick={() => updateDraft({ subjectBold: !draft.subjectBold })}
              >
                <strong>B</strong> {draft.subjectBold ? 'Bold' : 'Regular'}
              </button>
            </div>
            <div className="style-toggle-row">
              <span>Marks &amp; Letter Grades</span>
              <button
                type="button"
                className={`bold-pill ${draft.marksBold ? 'on' : ''}`}
                onClick={() => updateDraft({ marksBold: !draft.marksBold })}
              >
                <strong>B</strong> {draft.marksBold ? 'Bold' : 'Regular'}
              </button>
            </div>
          </div>

          <div className="style-card">
            <div className="style-card-title">Attendance, Promotion &amp; Attitude</div>
            <StyleNumberControl
              label="Box Text Size"
              value={draft.boxFontSizePx}
              min={6}
              max={100}
              step={0.5}
              onChange={(v) => updateDraft({ boxFontSizePx: v })}
              bold={draft.boxBold}
              onToggleBold={() => updateDraft({ boxBold: !draft.boxBold })}
            />
          </div>

          <div className="style-card">
            <div className="style-card-title">Comments (Paper 3)</div>
            <StyleNumberControl
              label="Comment Font Size"
              value={draft.commentsSizePx}
              min={6}
              max={100}
              step={0.5}
              onChange={(v) => updateDraft({ commentsSizePx: v })}
              bold={draft.commentsBold}
              onToggleBold={() => updateDraft({ commentsBold: !draft.commentsBold })}
            />
            <StyleNumberControl
              label="Line Height"
              value={draft.commentsLineHeight}
              min={1.0}
              max={3.5}
              step={0.05}
              unit="x"
              onChange={(v) => updateDraft({ commentsLineHeight: v })}
            />
          </div>

          <div className="style-card">
            <div className="style-card-title">Signature Block (Principal &amp; Homeroom)</div>
            <StyleNumberControl
              label="Role Label (Principal)"
              value={draft.sigRoleSizePx}
              min={6}
              max={100}
              step={0.5}
              onChange={(v) => updateDraft({ sigRoleSizePx: v })}
              bold={draft.sigRoleBold}
              onToggleBold={() => updateDraft({ sigRoleBold: !draft.sigRoleBold })}
            />
            <StyleNumberControl
              label="Issue Date (Corsiva)"
              value={draft.sigDateSizePx}
              min={6}
              max={100}
              step={0.5}
              onChange={(v) => updateDraft({ sigDateSizePx: v })}
              bold={draft.sigDateBold}
              onToggleBold={() => updateDraft({ sigDateBold: !draft.sigDateBold })}
            />
          </div>
        </div>

        {/* Right Live A5 Preview */}
        <div className="style-preview-pane">
          <div className="style-preview-toolbar">
            <span>
              Live Preview:{' '}
              <strong>
                {currentStudent
                  ? `${currentStudent.name} — Grade ${activeGrade}`
                  : 'Sync a Consolidation folder first'}
              </strong>
            </span>
            <div className="zoom-group">
              {[0.72, 0.82, 0.95, 1].map((z) => (
                <button
                  key={z}
                  type="button"
                  className={`btn sm ${zoom === z ? 'active-tab' : ''}`}
                  onClick={() => setZoom(z)}
                >
                  {Math.round(z * 100)}%
                </button>
              ))}
            </div>
          </div>

          <div className="style-preview-canvas">
            {currentStudent && previewData ? (
              <div
                className="style-zoom-stage"
                style={{
                  transform: `scale(${zoom})`,
                  transformOrigin: 'top center',
                }}
              >
                <div className="a5-doc">
                  <A5StudentPapers
                    student={currentStudent}
                    options={{
                      ...previewData.options,
                      reportTitle: draftReportTitle,
                      spinsSubtitle: draftSpinsSubtitle,
                      reportPeriod: draftReportPeriod,
                    }}
                    logoSealUri={state.assets.logoSealDataUri}
                    styleOverride={draft}
                  />
                </div>
              </div>
            ) : (
              <div className="empty-box" style={{ maxWidth: 460, margin: '48px auto' }}>
                <h2>Belum Ada Data Kelas</h2>
                <p>
                  Tambahkan folder Consolidation terlebih dahulu agar kamu bisa melihat live preview
                  A5 saat mengatur ukuran font &amp; bold.
                </p>
              </div>
            )}
          </div>
        </div>
      </div>
    </>
  );
}
