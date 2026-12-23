import { useEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import type { TauriDesktopBridge } from '../api/tauriBridge';
import type { ConfirmOptions } from '../components/ConfirmModal';
import {
  CodeHtmlIcon,
  EyeIcon,
  FilePdfIcon,
  MoreDotsIcon,
  PrinterIcon,
} from '../components/Icons';
import {
  exportClassPdfFromJsx,
  exportClassZipFromJsx,
  exportTargetPdfFromJsx,
  openStudentHtmlFromJsx,
} from '../reports/jsxReportService';
import { a5SubjectLabel, isNonCoreSubject, resolveSubjectLabel } from '../reports/reportFormatters';
import type { AppStateSnapshot, StudentSummaryDTO } from '../shared/types';

interface ClassViewProps {
  api: TauriDesktopBridge;
  state: AppStateSnapshot;
  selectedGrade: string | null;
  searchQuery: string;
  onStateChange: (next: AppStateSnapshot) => void;
  onToast: (msg: string) => void;
  onConfirm: (opts: ConfirmOptions) => Promise<boolean>;
  onAddFolder: () => Promise<void>;
  onOpenPreview: (students: StudentSummaryDTO[], index: number, gradeCode: string) => void;
}

interface DropdownAnchor {
  student: StudentSummaryDTO;
  top: number;
  left: number;
}

export function ClassView({
  api,
  state,
  selectedGrade,
  searchQuery,
  onStateChange,
  onToast,
  onConfirm,
  onAddFolder,
  onOpenPreview,
}: ClassViewProps) {
  const cls = state.classes.find((c) => c.gradeCode === selectedGrade) ?? state.classes[0];

  // Controlled report metadata (synced from state only when external values change while not typing)
  const [reportTitle, setReportTitle] = useState(state.reportMeta.reportTitle ?? '');
  const [spinsSubtitle, setSpinsSubtitle] = useState(state.reportMeta.spinsSubtitle ?? '');
  const [reportPeriod, setReportPeriod] = useState(state.reportMeta.reportPeriod);
  const [issueDate, setIssueDate] = useState(state.reportMeta.issueDate);
  const [totalSchoolDays, setTotalSchoolDays] = useState(state.reportMeta.totalSchoolDays);
  const [savingMeta, setSavingMeta] = useState(false);
  const metaTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const metaFocusedRef = useRef(false);

  useEffect(() => {
    if (!metaFocusedRef.current) {
      setReportTitle(state.reportMeta.reportTitle ?? '');
      setSpinsSubtitle(state.reportMeta.spinsSubtitle ?? '');
      setReportPeriod(state.reportMeta.reportPeriod);
      setIssueDate(state.reportMeta.issueDate);
      setTotalSchoolDays(state.reportMeta.totalSchoolDays);
    }
  }, [
    state.reportMeta.reportTitle,
    state.reportMeta.spinsSubtitle,
    state.reportMeta.reportPeriod,
    state.reportMeta.issueDate,
    state.reportMeta.totalSchoolDays,
  ]);

  // Controlled per-class promotion text
  const promoEntry = cls ? state.reportMeta.gradePromotions[cls.gradeCode] : undefined;
  const promoOn = Boolean(promoEntry?.enabled);
  const resolvedPromoText = promoEntry?.text || cls?.defaultPromotionText || '';
  const [promoText, setPromoText] = useState(resolvedPromoText);
  const [subjectsExpanded, setSubjectsExpanded] = useState(false);

  const classSubjectModes = cls ? (state.reportMeta.classSubjectModes?.[cls.gradeCode] ?? {}) : {};
  const classSubjectLabels = cls
    ? (state.reportMeta.classSubjectLabels?.[cls.gradeCode] ?? {})
    : {};
  const classSubjects = cls?.subjects ?? [];
  const customLabelCount = Object.keys(classSubjectLabels).length;
  const hasCustomSubjectConfig =
    Object.keys(classSubjectModes).length > 0 || customLabelCount > 0;

  // Local draft inputs for per-class custom subject labels (keyed by lowercase Excel subject name)
  const [subjectLabelDrafts, setSubjectLabelDrafts] = useState<Record<string, string>>({});
  const editingSubjKeyRef = useRef<string | null>(null);

  useEffect(() => {
    const nextDrafts: Record<string, string> = {};
    for (const s of classSubjects) {
      const k = s.trim().toLowerCase();
      nextDrafts[k] = resolveSubjectLabel(s, classSubjectLabels);
    }
    setSubjectLabelDrafts((prev) => {
      const activeKey = editingSubjKeyRef.current;
      if (activeKey && prev[activeKey] !== undefined) {
        nextDrafts[activeKey] = prev[activeKey];
      }
      return nextDrafts;
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [cls?.gradeCode, state.reportMeta.classSubjectLabels]);

  useEffect(() => {
    setPromoText(resolvedPromoText);
  }, [cls?.gradeCode, resolvedPromoText]);

  // Action busy states
  const [printingClass, setPrintingClass] = useState(false);
  const [openingClassPdf, setOpeningClassPdf] = useState(false);
  const [exportingClassPdf, setExportingClassPdf] = useState(false);
  const [printingStuNo, setPrintingStuNo] = useState<number | null>(null);

  // Floating "More" dropdown state (rendered via Portal so it never clips on bottom rows)
  const [dropdown, setDropdown] = useState<DropdownAnchor | null>(null);
  const dropdownRef = useRef<HTMLDivElement | null>(null);
  const scrollRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!dropdown) return;
    const close = () => setDropdown(null);
    const onMouseDown = (e: MouseEvent) => {
      if (dropdownRef.current && !dropdownRef.current.contains(e.target as Node)) {
        close();
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') close();
    };
    const sc = scrollRef.current;
    document.addEventListener('mousedown', onMouseDown);
    document.addEventListener('keydown', onKey);
    sc?.addEventListener('scroll', close, { passive: true });
    return () => {
      document.removeEventListener('mousedown', onMouseDown);
      document.removeEventListener('keydown', onKey);
      sc?.removeEventListener('scroll', close);
    };
  }, [dropdown]);

  if (!cls) {
    return (
      <>
        <div className="main-head">
          <div className="main-head-info">
            <h1>No Classes Synced Yet</h1>
            <div className="sub">
              Output directory: <code>{state.outputDir}</code>
            </div>
          </div>
        </div>
        <div className="content-scroll">
          <div className="empty-box">
            <h2>Add Consolidation Folders to Generate A5 Reports</h2>
            <p>
              Select Primary, Lower, or Higher Consolidation folders (or drag-and-drop them into the
              window). Files are copied into <code>Consolidation/</code> inside your output
              directory and watched automatically.
            </p>
            <button className="btn primary" onClick={() => void onAddFolder()}>
              Add Consolidation Folder
            </button>
          </div>
        </div>
      </>
    );
  }

  const q = searchQuery.trim().toLowerCase();
  const students =
    q && !cls.gradeDisplay.toLowerCase().includes(q)
      ? cls.students.filter((s) => s.name.toLowerCase().includes(q))
      : cls.students;

  const autoDaysPh = state.inferredSchoolDays ? `Auto: ${state.inferredSchoolDays}` : 'e.g. 98';

  const saveMeta = async (
    tVal: string,
    subVal: string,
    pVal: string,
    dVal: string,
    sVal: string,
    silent = false
  ) => {
    if (metaTimerRef.current) {
      clearTimeout(metaTimerRef.current);
      metaTimerRef.current = null;
    }
    if (!silent) setSavingMeta(true);
    try {
      const next = await api.saveReportMeta(
        tVal.trim(),
        pVal.trim(),
        dVal.trim(),
        sVal.trim(),
        subVal.trim()
      );
      onStateChange(next);
      const tTxt = tVal.trim() || 'Auto (Excel)';
      const pTxt = pVal.trim()
        ? `( ${pVal.trim().replace(/^\(|\)$/g, '').trim()} )`
        : 'blank';
      const dTxt = dVal.trim() || 'blank';
      const sdTxt =
        sVal.trim() || (next.inferredSchoolDays ? `auto ${next.inferredSchoolDays}` : 'auto');
      onToast(
        `Updated all classes — Title: ${tTxt} · Period: ${pTxt} · Date: ${dTxt} · School Days: ${sdTxt}`
      );
    } finally {
      if (!silent) setSavingMeta(false);
    }
  };

  const scheduleMetaAutoSave = (
    tVal: string,
    subVal: string,
    pVal: string,
    dVal: string,
    sVal: string
  ) => {
    if (metaTimerRef.current) clearTimeout(metaTimerRef.current);
    metaTimerRef.current = setTimeout(
      () => void saveMeta(tVal, subVal, pVal, dVal, sVal, true),
      600
    );
  };

  const commitSubjectLabel = async (subj: string, rawVal: string) => {
    const key = subj.trim().toLowerCase();
    const defaultLbl = a5SubjectLabel(subj);
    const trimmed = rawVal.trim();
    const effectiveToStore = !trimmed || trimmed === defaultLbl ? '' : trimmed;
    const prevStored = (classSubjectLabels[key] ?? '').trim();

    if (effectiveToStore === prevStored) {
      // Ensure input displays the clean resolved value if user cleared it
      setSubjectLabelDrafts((prev) => ({
        ...prev,
        [key]: effectiveToStore || defaultLbl,
      }));
      return;
    }

    const next = await api.saveClassSubjectLabel(cls.gradeCode, subj, effectiveToStore);
    onStateChange(next);
    setSubjectLabelDrafts((prev) => ({
      ...prev,
      [key]: effectiveToStore || defaultLbl,
    }));
    onToast(
      effectiveToStore
        ? `${cls.gradeDisplay} · "${subj}" renamed to "${effectiveToStore}"`
        : `${cls.gradeDisplay} · "${subj}" restored to default label`
    );
  };

  const savePromo = async (nextEnabled: boolean) => {
    const trimmed = promoText.trim();
    const next = await api.saveGradePromotion(cls.gradeCode, nextEnabled, trimmed);
    onStateChange(next);
    onToast(
      nextEnabled
        ? `Next Class ON for ${cls.gradeDisplay}: ${trimmed || cls.defaultPromotionText}`
        : `Next Class OFF for ${cls.gradeDisplay} (Half Yearly mode)`
    );
  };

  const openMoreDropdown = (e: React.MouseEvent<HTMLButtonElement>, student: StudentSummaryDTO) => {
    e.stopPropagation();
    if (dropdown?.student.no === student.no) {
      setDropdown(null);
      return;
    }
    const rect = e.currentTarget.getBoundingClientRect();
    const menuW = 160;
    const menuH = 82;
    const left = Math.max(8, Math.min(rect.right - menuW, window.innerWidth - menuW - 8));
    const openUpward = rect.bottom + menuH + 8 > window.innerHeight;
    const top = openUpward ? Math.max(8, rect.top - menuH - 4) : rect.bottom + 4;
    setDropdown({ student, top, left });
  };

  return (
    <>
      <div className="main-head">
        <div className="main-head-info">
          <h1>{cls.gradeDisplay}</h1>
          <div className="sub">
            {cls.level} &middot; {cls.students.length} students &middot;{' '}
            <strong>A5 &middot; 3 Papers</strong> &middot; <code>{cls.folderPath}</code>
          </div>
        </div>
        <div className="head-actions">
          <button
            className="btn primary"
            disabled={printingClass}
            title="Generate 1 ordered A5 PDF containing all students in this class (#01..#N) and open ready to print"
            onClick={async () => {
              setPrintingClass(true);
              onToast(
                `Generating fresh A5 3-Paper PDF for ${cls.gradeDisplay} (${cls.students.length * 3} pages)...`
              );
              try {
                const res = await exportTargetPdfFromJsx(api, cls.gradeCode, null, true, state.assets);
                onStateChange(res.state);
                onToast(
                  res.ok && !res.error
                    ? res.usedHtmlFallback
                      ? `Opened ${cls.gradeDisplay} A5 HTML — press Cmd+P / Ctrl+P to print.`
                      : `Opened ${cls.gradeDisplay} A5 PDF (${res.pageCount || cls.students.length * 3} pages) — press Cmd+P / Ctrl+P to print.`
                    : `Print error: ${res.error ?? 'Unknown error'}`
                );
              } catch (err) {
                onToast(`Print failed: ${String(err)}`);
              } finally {
                setPrintingClass(false);
              }
            }}
          >
            {printingClass ? 'Preparing Print...' : 'Print All (Class)'}
          </button>

          <button
            className="btn"
            disabled={exportingClassPdf}
            onClick={async () => {
              setExportingClassPdf(true);
              onToast(
                `Exporting JSX A5 3-Paper PDFs (class bundle + ${cls.students.length} students) for ${cls.gradeDisplay}...`
              );
              try {
                const res = await exportClassPdfFromJsx(api, cls.gradeCode, 'both', false, state.assets);
                onStateChange(res.state);
                onToast(
                  res.ok
                    ? `Exported ${res.pdfCount} A5 PDF files for ${cls.gradeDisplay} into PDF_A5/.`
                    : `PDF export failed: ${res.error}`
                );
              } catch (err) {
                onToast(`PDF export failed: ${String(err)}`);
              } finally {
                setExportingClassPdf(false);
              }
            }}
          >
            {exportingClassPdf ? 'Exporting PDFs...' : 'Export All PDFs'}
          </button>

          <button
            className="btn"
            disabled={openingClassPdf}
            title="Open or generate class A5 PDF bundle"
            onClick={async () => {
              setOpeningClassPdf(true);
              try {
                const res = await exportTargetPdfFromJsx(api, cls.gradeCode, null, true, state.assets);
                onStateChange(res.state);
                onToast(
                  res.ok && !res.error
                    ? `Opened class A5 PDF: ${res.pdfPath}`
                    : `PDF error: ${res.error ?? 'Unknown error'}`
                );
              } catch (err) {
                onToast(`PDF error: ${String(err)}`);
              } finally {
                setOpeningClassPdf(false);
              }
            }}
          >
            {openingClassPdf ? 'Opening PDF...' : cls.bundlePdfExists ? 'Open Class PDF' : 'Class PDF'}
          </button>

          <button
            className="btn"
            onClick={async () => {
              try {
                const res = await exportClassZipFromJsx(
                  api,
                  cls.gradeCode,
                  cls.levelSlug,
                  cls.gradeSlug,
                  state.assets
                );
                if (res.ok && res.zipPath) onToast(`Saved A5 ZIP archive to ${res.zipPath}`);
                else if (res.error) onToast(`ZIP export error: ${res.error}`);
              } catch (err) {
                onToast(`ZIP export error: ${String(err)}`);
              }
            }}
          >
            ZIP
          </button>

          <button
            className="btn"
            title="Open managed Excel file inside Consolidation/ to edit scores"
            onClick={async () => {
              const res = await api.openPath(cls.sourceFilePath);
              if (res.ok) {
                onToast(
                  `Opened ${cls.fileName} from Consolidation/. Save (Cmd+S / Ctrl+S) to auto-update reports.`
                );
              } else {
                onToast(`Could not open Excel: ${res.error}`);
              }
            }}
          >
            Edit Excel
          </button>

          <button
            className="btn"
            onClick={async () => {
              const res = await api.openPath(cls.folderPath);
              if (!res.ok && res.error) onToast(`Could not open folder: ${res.error}`);
            }}
          >
            Folder
          </button>

          <button
            className="btn danger-ghost"
            title="Delete this class's workspace copy and generated reports"
            onClick={async () => {
              const ok = await onConfirm({
                title: `Delete ${cls.gradeDisplay}`,
                message: `Are you sure you want to delete ${cls.gradeDisplay} (${cls.fileName})?`,
                detail:
                  'This removes the managed Excel copy from Consolidation/ and deletes its generated A5 HTML/PDF reports. Your original external backup outside the workspace is untouched.',
                confirmLabel: 'Yes, Delete Class',
                cancelLabel: 'No, Cancel',
                danger: true,
              });
              if (!ok) return;
              const res = await api.deleteClass(cls.gradeCode, true);
              onStateChange(res.state);
              onToast(
                res.ok
                  ? `Deleted ${cls.gradeDisplay} from workspace Consolidation/.`
                  : `Delete failed: ${res.error}`
              );
            }}
          >
            Delete
          </button>
        </div>
      </div>

      <div ref={scrollRef} className="content-scroll">
        {/* All Classes Report Metadata */}
        <div className="sig-bar meta-bar">
          <span className="sig-bar-tag">All Classes</span>
          <div className="sig-field wide">
            <label htmlFor="reportTitleInput">Report Title (Half Yearly / Final)</label>
            <input
              id="reportTitleInput"
              type="text"
              list="reportTitlePresets"
              value={reportTitle}
              placeholder="Auto (Excel): HALF YEARLY REPORT CARD"
              onFocus={() => {
                metaFocusedRef.current = true;
              }}
              onBlur={() => {
                metaFocusedRef.current = false;
              }}
              onChange={(e) => {
                const v = e.target.value;
                setReportTitle(v);
                scheduleMetaAutoSave(v, spinsSubtitle, reportPeriod, issueDate, totalSchoolDays);
              }}
              onKeyDown={(e) => {
                if (e.key === 'Enter')
                  void saveMeta(
                    reportTitle,
                    spinsSubtitle,
                    reportPeriod,
                    issueDate,
                    totalSchoolDays
                  );
              }}
            />
            <datalist id="reportTitlePresets">
              <option value="HALF YEARLY REPORT CARD" />
              <option value="YEARLY REPORT CARD" />
              <option value="FINAL REPORT CARD" />
              <option value="SECOND SEMESTER REPORT CARD" />
              <option value="SECOND SEMESTER EXAMINATION" />
            </datalist>
          </div>
          <div className="sig-field wide">
            <label htmlFor="spinsSubtitleInput">SpInS Subtitle (Paper 2)</label>
            <input
              id="spinsSubtitleInput"
              type="text"
              value={spinsSubtitle}
              placeholder="Default: SpInS Integrated Subject (SpInS)"
              onFocus={() => {
                metaFocusedRef.current = true;
              }}
              onBlur={() => {
                metaFocusedRef.current = false;
              }}
              onChange={(e) => {
                const v = e.target.value;
                setSpinsSubtitle(v);
                scheduleMetaAutoSave(reportTitle, v, reportPeriod, issueDate, totalSchoolDays);
              }}
              onKeyDown={(e) => {
                if (e.key === 'Enter')
                  void saveMeta(
                    reportTitle,
                    spinsSubtitle,
                    reportPeriod,
                    issueDate,
                    totalSchoolDays
                  );
              }}
            />
          </div>
          <div className="sig-field">
            <label htmlFor="reportPeriodInput">Report Period (below Title)</label>
            <input
              id="reportPeriodInput"
              type="text"
              value={reportPeriod}
              placeholder="e.g. December 2026"
              onFocus={() => {
                metaFocusedRef.current = true;
              }}
              onBlur={() => {
                metaFocusedRef.current = false;
              }}
              onChange={(e) => {
                const v = e.target.value;
                setReportPeriod(v);
                scheduleMetaAutoSave(reportTitle, spinsSubtitle, v, issueDate, totalSchoolDays);
              }}
              onKeyDown={(e) => {
                if (e.key === 'Enter')
                  void saveMeta(
                    reportTitle,
                    spinsSubtitle,
                    reportPeriod,
                    issueDate,
                    totalSchoolDays
                  );
              }}
            />
          </div>
          <div className="sig-field">
            <label htmlFor="issueDateInput">Principal Issue Date</label>
            <input
              id="issueDateInput"
              type="text"
              value={issueDate}
              placeholder="e.g. 20 June 2026"
              onFocus={() => {
                metaFocusedRef.current = true;
              }}
              onBlur={() => {
                metaFocusedRef.current = false;
              }}
              onChange={(e) => {
                const v = e.target.value;
                setIssueDate(v);
                scheduleMetaAutoSave(reportTitle, spinsSubtitle, reportPeriod, v, totalSchoolDays);
              }}
              onKeyDown={(e) => {
                if (e.key === 'Enter')
                  void saveMeta(
                    reportTitle,
                    spinsSubtitle,
                    reportPeriod,
                    issueDate,
                    totalSchoolDays
                  );
              }}
            />
          </div>
          <div className="sig-field narrow">
            <label htmlFor="schoolDaysInput">School Days</label>
            <input
              id="schoolDaysInput"
              type="text"
              inputMode="numeric"
              value={totalSchoolDays}
              placeholder={autoDaysPh}
              onFocus={() => {
                metaFocusedRef.current = true;
              }}
              onBlur={() => {
                metaFocusedRef.current = false;
              }}
              onChange={(e) => {
                const v = e.target.value;
                setTotalSchoolDays(v);
                scheduleMetaAutoSave(reportTitle, spinsSubtitle, reportPeriod, issueDate, v);
              }}
              onKeyDown={(e) => {
                if (e.key === 'Enter')
                  void saveMeta(
                    reportTitle,
                    spinsSubtitle,
                    reportPeriod,
                    issueDate,
                    totalSchoolDays
                  );
              }}
            />
          </div>
          <button
            className="btn primary"
            disabled={savingMeta}
            onClick={() =>
              void saveMeta(reportTitle, spinsSubtitle, reportPeriod, issueDate, totalSchoolDays)
            }
          >
            {savingMeta ? 'Saving...' : 'Save'}
          </button>
        </div>

        {/* Per-Class Next Class Promotion */}
        <div className="sig-bar">
          <span className="sig-bar-tag">Next Class</span>
          <button
            className={`btn ${promoOn ? 'promo-on' : ''}`}
            onClick={() => void savePromo(!promoOn)}
          >
            {promoOn ? 'Next Class: ON' : 'Next Class: OFF'}
          </button>
          <div className="sig-field">
            <label htmlFor="promoTextInput">
              Promotion Text ({cls.gradeDisplay} — OFF for Half Yearly)
            </label>
            <input
              id="promoTextInput"
              type="text"
              value={promoText}
              placeholder={cls.defaultPromotionText || 'PROMOTION GRANTED TO GRADE ...'}
              style={promoOn ? undefined : { opacity: 0.55 }}
              onChange={(e) => setPromoText(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === 'Enter') void savePromo(promoOn);
              }}
            />
          </div>
          <button className="btn" onClick={() => void savePromo(promoOn)}>
            Update
          </button>
          <button
            className="btn"
            title="Enable auto Next Class promotion for all classes"
            onClick={async () => {
              onToast('Enabling auto Next Class promotion for all classes...');
              const next = await api.saveAllPromotions(true);
              onStateChange(next);
              onToast('Next Class promotion ON for all classes (auto Grade N -> N+1).');
            }}
          >
            All ON
          </button>
          <button
            className="btn ghost"
            title="Disable promotion for all classes (Half Yearly)"
            onClick={async () => {
              onToast('Disabling Next Class promotion for all classes...');
              const next = await api.saveAllPromotions(false);
              onStateChange(next);
              onToast('Next Class promotion OFF for all classes (Half Yearly mode).');
            }}
          >
            All OFF
          </button>
        </div>

        {/* Per-Class Subject Configuration: Custom Display Names & Core / Non-Core */}
        {classSubjects.length > 0 && (
          <div className="subject-mode-bar">
            <div className="subject-mode-head">
              <div className="subject-mode-title-wrap">
                <span className="sig-bar-tag">{cls.gradeDisplay}</span>
                <span className="subject-mode-title">
                  Class Subjects: <strong>Custom Name</strong> &amp; <strong>Core</strong> (Marks /100) /{' '}
                  <strong>Non-Core</strong> (Grade)
                </span>
                <span className="subject-mode-counts">
                  {classSubjects.filter((s) => !isNonCoreSubject(s, classSubjectModes)).length} Core &middot;{' '}
                  {classSubjects.filter((s) => isNonCoreSubject(s, classSubjectModes)).length} Non-Core
                  {customLabelCount > 0 ? ` · ${customLabelCount} Renamed` : ''}
                </span>
              </div>
              <div className="head-actions">
                {hasCustomSubjectConfig && (
                  <button
                    className="btn ghost sm"
                    title="Reset custom subject names and Core/Non-Core modes for this class back to automatic defaults"
                    onClick={async () => {
                      const next = await api.resetClassSubjectModes(cls.gradeCode);
                      onStateChange(next);
                      onToast(
                        `Reset custom subject names & Core/Non-Core modes for ${cls.gradeDisplay} to default.`
                      );
                    }}
                  >
                    Reset Auto
                  </button>
                )}
                <button
                  className="btn sm"
                  onClick={() => setSubjectsExpanded((v) => !v)}
                >
                  {subjectsExpanded ? 'Hide Subjects' : 'Configure Subjects'}
                </button>
              </div>
            </div>

            {subjectsExpanded && (
              <>
                <div className="subject-edit-hint">
                  Ubah teks nama subject khusus untuk <strong>{cls.gradeDisplay}</strong> (mis. ubah{' '}
                  <code>AI Integrated</code> menjadi teks lain untuk raport kelas ini — tidak memengaruhi kelas lain).
                  Tekan <strong>Enter</strong> atau klik di luar untuk auto-save; kosongkan untuk kembali ke nama Excel.
                </div>
                <div className="subject-edit-grid">
                  {classSubjects.map((subj) => {
                    const key = subj.trim().toLowerCase();
                    const nonCore = isNonCoreSubject(subj, classSubjectModes);
                    const nextMode: 'core' | 'non_core' = nonCore ? 'core' : 'non_core';
                    const defaultLbl = a5SubjectLabel(subj);
                    const customStored = (classSubjectLabels[key] ?? '').trim();
                    const isRenamed = Boolean(customStored && customStored !== defaultLbl);
                    const draftVal = subjectLabelDrafts[key] ?? (customStored || defaultLbl);
                    return (
                      <div
                        key={subj}
                        className={`subj-edit-card ${nonCore ? 'non-core' : 'core'} ${isRenamed ? 'renamed' : ''}`}
                      >
                        <div className="subj-edit-top">
                          <input
                            type="text"
                            className="subj-name-input"
                            value={draftVal}
                            placeholder={defaultLbl}
                            title={`Display name on ${cls.gradeDisplay} report card (Excel column: ${subj})`}
                            onFocus={() => {
                              editingSubjKeyRef.current = key;
                            }}
                            onChange={(e) => {
                              const val = e.target.value;
                              setSubjectLabelDrafts((prev) => ({ ...prev, [key]: val }));
                            }}
                            onBlur={(e) => {
                              editingSubjKeyRef.current = null;
                              void commitSubjectLabel(subj, e.target.value);
                            }}
                            onKeyDown={(e) => {
                              if (e.key === 'Enter') {
                                e.currentTarget.blur();
                              } else if (e.key === 'Escape') {
                                editingSubjKeyRef.current = null;
                                setSubjectLabelDrafts((prev) => ({
                                  ...prev,
                                  [key]: customStored || defaultLbl,
                                }));
                                e.currentTarget.blur();
                              }
                            }}
                          />
                          <button
                            type="button"
                            className={`subj-mode-toggle ${nonCore ? 'non-core' : 'core'}`}
                            title={`Click to switch to ${nonCore ? 'Core (Numeric Marks /100)' : 'Non-Core (Letter Grade only)'}`}
                            onClick={async () => {
                              const next = await api.saveClassSubjectMode(
                                cls.gradeCode,
                                subj,
                                nextMode
                              );
                              onStateChange(next);
                              onToast(
                                `${cls.gradeDisplay} · ${draftVal || defaultLbl} -> ${
                                  nextMode === 'core'
                                    ? 'Core (Marks /100)'
                                    : 'Non-Core (Letter Grade)'
                                }`
                              );
                            }}
                          >
                            {nonCore ? 'Non-Core · A+' : 'Core · 100'}
                          </button>
                        </div>
                        {isRenamed && (
                          <div className="subj-orig-row">
                            <span className="subj-orig-txt" title={`Original Excel header: ${subj}`}>
                              Excel: {subj}
                            </span>
                            <button
                              type="button"
                              className="subj-orig-reset"
                              title="Restore original Excel subject name"
                              onClick={() => void commitSubjectLabel(subj, '')}
                            >
                              Reset
                            </button>
                          </div>
                        )}
                      </div>
                    );
                  })}
                </div>
              </>
            )}
          </div>
        )}

        {/* Student Roster Table */}
        <div className="panel-card">
          <div className="table-wrap">
            <table>
              <thead>
                <tr>
                  <th className="num">#</th>
                  <th>Student</th>
                  <th className="center">Subjects</th>
                  <th className="num">Average</th>
                  <th className="center">Grade</th>
                  <th className="num">Attendance</th>
                  <th className="num">A5 Report</th>
                </tr>
              </thead>
              <tbody>
                {students.map((s, idx) => (
                  <tr key={s.no}>
                    <td className="num muted" style={{ width: 42 }}>
                      {s.no}
                    </td>
                    <td>
                      <strong>{s.name}</strong>
                    </td>
                    <td className="center">
                      <span className={`st-text ${s.assessed === 0 ? 'empty' : ''}`}>
                        {s.assessed === 0 ? 'Empty' : `${s.assessed}/${s.totalSubjects}`}
                      </span>
                    </td>
                    <td className="num">{s.avg}</td>
                    <td className="center">
                      <strong>{s.grade}</strong>
                    </td>
                    <td className="num">{s.attendance}</td>
                    <td className="num" style={{ whiteSpace: 'nowrap' }}>
                      <div className="icon-actions">
                        <button
                          className="icon-btn"
                          title="Preview A5 Report"
                          aria-label="Preview"
                          onClick={() => onOpenPreview(students, idx, cls.gradeCode)}
                        >
                          <EyeIcon />
                        </button>
                        <button
                          className="icon-btn"
                          disabled={printingStuNo === s.no}
                          title="Print A5 Report"
                          aria-label="Print"
                          onClick={async () => {
                            setPrintingStuNo(s.no);
                            onToast(`Preparing A5 3-Paper PDF for ${s.name}...`);
                            try {
                              const res = await exportTargetPdfFromJsx(
                                api,
                                cls.gradeCode,
                                s.no,
                                true,
                                state.assets
                              );
                              onStateChange(res.state);
                              onToast(
                                res.ok && !res.error
                                  ? res.usedHtmlFallback
                                    ? `Opened A5 HTML for ${s.name} — press Cmd+P / Ctrl+P to print.`
                                    : `Opened A5 PDF for ${s.name} — press Cmd+P / Ctrl+P to print.`
                                  : `Print error: ${res.error ?? 'Unknown error'}`
                              );
                            } catch (err) {
                              onToast(`Print failed: ${String(err)}`);
                            } finally {
                              setPrintingStuNo(null);
                            }
                          }}
                        >
                          <PrinterIcon className="" />
                        </button>
                        <button
                          className={`icon-btn ${dropdown?.student.no === s.no ? 'open' : ''}`}
                          title="More (PDF / HTML)"
                          aria-label="More options"
                          onClick={(e) => openMoreDropdown(e, s)}
                        >
                          <MoreDotsIcon />
                        </button>
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      </div>

      {/* Floating More Dropdown (PDF & HTML) */}
      {dropdown &&
        createPortal(
          <div
            ref={dropdownRef}
            className="row-dropdown"
            style={{ top: dropdown.top, left: dropdown.left }}
          >
            <button
              className="row-drop-item"
              onClick={async () => {
                const target = dropdown.student;
                setDropdown(null);
                onToast(`Generating & opening A5 3-Paper PDF for ${target.name}...`);
                try {
                  const res = await exportTargetPdfFromJsx(
                    api,
                    cls.gradeCode,
                    target.no,
                    true,
                    state.assets
                  );
                  onStateChange(res.state);
                  onToast(
                    res.ok && !res.error
                      ? `Saved & opened A5 PDF: ${res.pdfPath}`
                      : `PDF error: ${res.error ?? 'Unknown error'}`
                  );
                } catch (err) {
                  onToast(`PDF failed: ${String(err)}`);
                }
              }}
            >
              <span className="row-drop-left">
                <FilePdfIcon />
                <span>{dropdown.student.pdfExists ? 'Open PDF' : 'Export PDF'}</span>
              </span>
              {dropdown.student.pdfExists && <span className="pdf-dot" title="PDF ready" />}
            </button>
            <button
              className="row-drop-item"
              onClick={async () => {
                const target = dropdown.student;
                setDropdown(null);
                const res = await openStudentHtmlFromJsx(
                  api,
                  cls.gradeCode,
                  target.no,
                  state.assets
                );
                if (!res.ok && res.error) onToast(`Could not open HTML: ${res.error}`);
              }}
            >
              <span className="row-drop-left">
                <CodeHtmlIcon />
                <span>Open HTML</span>
              </span>
            </button>
          </div>,
          document.body
        )}
    </>
  );
}
