import { useState } from 'react';
import type { TauriDesktopBridge } from '../api/tauriBridge';
import type { ConfirmOptions } from '../components/ConfirmModal';
import { CloudIcon, ExternalLinkIcon, FolderIcon, RefreshIcon } from '../components/Icons';
import { syncAllHtmlFiles } from '../reports/jsxReportService';
import type { AppStateSnapshot, SchoolLevel } from '../shared/types';
import { fmtTime } from '../utils/format';

interface DriveSourceViewProps {
  api: TauriDesktopBridge;
  state: AppStateSnapshot;
  onStateChange: (next: AppStateSnapshot) => void;
  onToast: (msg: string) => void;
  onConfirm: (opts: ConfirmOptions) => Promise<boolean>;
}

const LEVEL_OPTIONS: { value: SchoolLevel; label: string }[] = [
  { value: 'Other', label: 'Auto Detect (Primary / Lower / Higher)' },
  { value: 'Primary', label: 'Primary Consolidation' },
  { value: 'Lower', label: 'Lower Consolidation' },
  { value: 'Higher', label: 'Higher Consolidation' },
];

export function DriveSourceView({
  api,
  state,
  onStateChange,
  onToast,
  onConfirm,
}: DriveSourceViewProps) {
  const driveState = state.driveSources ?? {
    sources: [],
    includeDriveOnSync: true,
    lastSyncAt: null,
    lastSyncSummary: '',
  };

  const [urlInput, setUrlInput] = useState('');
  const [labelInput, setLabelInput] = useState('');
  const [levelHint, setLevelHint] = useState<SchoolLevel>('Other');
  const [attaching, setAttaching] = useState(false);
  const [syncingAll, setSyncingAll] = useState(false);
  const [syncingId, setSyncingId] = useState<string | null>(null);
  const [attachingLocal, setAttachingLocal] = useState(false);

  const handleAttachLink = async (syncImmediately: boolean) => {
    const trimmed = urlInput.trim();
    if (!trimmed) {
      onToast('Tempelkan link Google Drive Folder, Google Sheets, atau File Excel terlebih dahulu.');
      return;
    }
    setAttaching(true);
    if (syncImmediately) {
      onToast('Menyimpan link Google Drive & menarik data Consolidation terbaru...');
    }
    try {
      const res = await api.addDriveSource(trimmed, labelInput.trim(), levelHint, syncImmediately);
      onStateChange(res.state);
      if (res.ok) {
        setUrlInput('');
        setLabelInput('');
        setLevelHint('Other');
        if (syncImmediately && res.state.classes.length > 0) {
          void syncAllHtmlFiles(api, res.state.assets).catch(() => {});
        }
        onToast(
          syncImmediately
            ? `Link Google Drive disimpan & berhasil menarik ${res.filesDownloaded} file Excel sebagai sumber utama raport.`
            : 'Link Google Drive disimpan. Klik Sync from Drive kapan saja untuk menarik data terbaru.'
        );
      } else {
        onToast(`Drive error: ${res.error ?? 'Unknown error'}`);
      }
    } catch (err) {
      onToast(`Attach Drive failed: ${String(err)}`);
    } finally {
      setAttaching(false);
    }
  };

  const handleSyncDrive = async (sourceId?: string) => {
    if (sourceId) setSyncingId(sourceId);
    else setSyncingAll(true);
    onToast('Menarik perubahan terbaru dari Google Drive...');
    try {
      const res = await api.syncDriveSources(sourceId ?? null);
      onStateChange(res.state);
      if (res.ok) {
        if (res.state.classes.length > 0) {
          void syncAllHtmlFiles(api, res.state.assets).catch(() => {});
        }
        const warnTxt =
          res.warnings.length > 0 ? ` (${res.warnings.length} catatan: ${res.warnings[0]})` : '';
        onToast(
          `Sync Google Drive selesai: ${res.filesDownloaded} file Excel diperbarui -> siap cetak raport!${warnTxt}`
        );
      } else {
        onToast(`Sync Drive gagal: ${res.error ?? 'Unknown error'}`);
      }
    } catch (err) {
      onToast(`Sync Drive gagal: ${String(err)}`);
    } finally {
      setSyncingAll(false);
      setSyncingId(null);
    }
  };

  const liveLocalFolders = state.sourceFolders.filter((sf) =>
    sf.label.toLowerCase().includes('(drive live)')
  );

  return (
    <>
      <div className="main-head">
        <div className="main-head-info">
          <h1>Google Drive Live Consolidation Source</h1>
          <div className="sub">
            Attach link Google Drive (Folder / Google Sheets / Excel) sebagai{' '}
            <strong>sumber data utama raport</strong>. Setiap perubahan di Drive bisa langsung di-sync
            tanpa upload ulang manual.
          </div>
        </div>
        <div className="head-actions">
          <button
            className="btn primary"
            disabled={syncingAll || driveState.sources.length === 0}
            onClick={() => void handleSyncDrive()}
          >
            <RefreshIcon />
            <span>{syncingAll ? 'Syncing Drive...' : 'Sync All from Drive'}</span>
          </button>
        </div>
      </div>

      <div className="content-scroll">
        {/* Card 1: Attach Google Drive Link */}
        <div className="panel-card">
          <div className="panel-card-head">
            <h2>Attach Link Google Drive (Primary Data Source)</h2>
            <label className="drive-toggle-lbl">
              <input
                type="checkbox"
                checked={driveState.includeDriveOnSync}
                onChange={async (e) => {
                  const next = await api.setIncludeDriveOnSync(e.target.checked);
                  onStateChange(next);
                  onToast(
                    e.target.checked
                      ? 'Tombol Sync di atas otomatis menarik perubahan terbaru dari Google Drive.'
                      : 'Tombol Sync hanya membaca file lokal (Sync Drive dilakukan manual di halaman ini).'
                  );
                }}
              />
              <span>Auto-pull Drive saat klik tombol Sync</span>
            </label>
          </div>
          <div className="panel-card-body">
            <div className="drive-form-grid">
              <div className="sig-field" style={{ flex: 2.2, minWidth: 280 }}>
                <label htmlFor="driveSourceUrl">
                  Google Drive Folder / Google Sheets / Excel File URL
                </label>
                <input
                  id="driveSourceUrl"
                  type="url"
                  value={urlInput}
                  placeholder="https://drive.google.com/drive/folders/... atau docs.google.com/spreadsheets/d/..."
                  onChange={(e) => setUrlInput(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') void handleAttachLink(true);
                  }}
                />
              </div>
              <div className="sig-field" style={{ flex: 1, minWidth: 160 }}>
                <label htmlFor="driveSourceLabel">Label (Opsional)</label>
                <input
                  id="driveSourceLabel"
                  type="text"
                  value={labelInput}
                  placeholder="e.g. Consolidation 2026-2027"
                  onChange={(e) => setLabelInput(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') void handleAttachLink(true);
                  }}
                />
              </div>
              <div className="sig-field" style={{ flex: 1, minWidth: 180 }}>
                <label htmlFor="driveSourceLevel">Jenjang</label>
                <select
                  id="driveSourceLevel"
                  className="drive-select"
                  value={levelHint}
                  onChange={(e) => setLevelHint(e.target.value as SchoolLevel)}
                >
                  {LEVEL_OPTIONS.map((opt) => (
                    <option key={opt.value} value={opt.value}>
                      {opt.label}
                    </option>
                  ))}
                </select>
              </div>
            </div>

            <div className="drive-attach-bar">
              <div className="drive-hint-text">
                Pastikan akses folder/file di Google Drive diset ke{' '}
                <strong>Anyone with the link &rarr; Viewer</strong> (atau Editor untuk guru) agar
                aplikasi bisa langsung menarik perubahan terbaru.
              </div>
              <div className="head-actions">
                <button
                  className="btn"
                  disabled={attaching || !urlInput.trim()}
                  onClick={() => void handleAttachLink(false)}
                >
                  Save Link Only
                </button>
                <button
                  className="btn primary"
                  disabled={attaching || !urlInput.trim()}
                  onClick={() => void handleAttachLink(true)}
                >
                  <CloudIcon />
                  <span>{attaching ? 'Syncing...' : 'Save & Sync from Drive'}</span>
                </button>
              </div>
            </div>

            {driveState.lastSyncSummary && (
              <div className="drive-last-note">
                <strong>Sync Drive terakhir ({fmtTime(driveState.lastSyncAt)}):</strong>{' '}
                {driveState.lastSyncSummary}
              </div>
            )}
          </div>
        </div>

        {/* Card 2: Attached Google Drive Links List */}
        <div className="panel-card">
          <div className="panel-card-head">
            <h2>Attached Google Drive Links ({driveState.sources.length})</h2>
          </div>
          <div className="table-wrap">
            <table>
              <thead>
                <tr>
                  <th>Source Label</th>
                  <th>Type</th>
                  <th>Level</th>
                  <th className="num">Files</th>
                  <th>Status</th>
                  <th className="num">Actions</th>
                </tr>
              </thead>
              <tbody>
                {driveState.sources.length === 0 ? (
                  <tr>
                    <td colSpan={6} className="muted">
                      Belum ada link Google Drive yang ter-attach. Tempelkan link folder atau
                      Google Sheets Consolidation di atas lalu klik{' '}
                      <strong>Save &amp; Sync from Drive</strong>.
                    </td>
                  </tr>
                ) : (
                  driveState.sources.map((src) => {
                    const isErr = src.lastStatus.toLowerCase().startsWith('error:');
                    return (
                      <tr key={src.id}>
                        <td>
                          <div>
                            <strong>{src.label}</strong>
                          </div>
                          <div className="muted" style={{ fontSize: 11, maxWidth: 320, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                            {src.url}
                          </div>
                        </td>
                        <td style={{ textTransform: 'capitalize' }}>{src.kind}</td>
                        <td>{src.levelHint === 'Other' ? 'Auto' : src.levelHint}</td>
                        <td className="num">{src.lastFileCount}</td>
                        <td>
                          <span className={`st-text ${isErr ? 'empty' : ''}`} title={src.lastStatus}>
                            {src.lastStatus}
                          </span>
                          {src.lastSyncedAt && (
                            <div className="muted" style={{ fontSize: 11 }}>
                              {fmtTime(src.lastSyncedAt)}
                            </div>
                          )}
                        </td>
                        <td className="num" style={{ whiteSpace: 'nowrap' }}>
                          <button
                            className="act-link"
                            disabled={syncingId === src.id || syncingAll}
                            onClick={() => void handleSyncDrive(src.id)}
                          >
                            {syncingId === src.id ? 'Syncing...' : 'Sync'}
                          </button>
                          <span className="act-sep">&middot;</span>
                          <button
                            className="act-link"
                            onClick={async () => {
                              const res = await api.openExternalUrl(src.url);
                              if (!res.ok && res.error) onToast(res.error);
                            }}
                          >
                            Open Drive
                          </button>
                          <span className="act-sep">&middot;</span>
                          <button
                            className="act-link danger"
                            onClick={async () => {
                              const ok = await onConfirm({
                                title: `Remove Drive Link "${src.label}"`,
                                message: `Hapus link Google Drive "${src.label}" dari daftar sumber?`,
                                detail:
                                  'File Consolidation yang sudah ditarik di komputer tetap aman, hanya link sinkronisasi Drive-nya yang dilepas.',
                                confirmLabel: 'Yes, Remove Link',
                                cancelLabel: 'No, Cancel',
                                danger: true,
                              });
                              if (!ok) return;
                              const next = await api.removeDriveSource(src.id);
                              onStateChange(next);
                              onToast(`Removed Drive source "${src.label}".`);
                            }}
                          >
                            Remove
                          </button>
                        </td>
                      </tr>
                    );
                  })
                )}
              </tbody>
            </table>
          </div>
        </div>

        {/* Card 3: Alternative for Private/Restricted Google Drive (Google Drive for Desktop) */}
        <div className="panel-card">
          <div className="panel-card-head">
            <h2>Alternatif Private Drive: Google Drive for Desktop (Auto-Watch Live)</h2>
          </div>
          <div className="panel-card-body">
            <div className="drive-option-row">
              <div style={{ flex: 1, minWidth: 260 }}>
                <div className="setting-title">
                  Hubungkan Folder Google Drive Desktop Secara Langsung (Tanpa Share Public Link)
                </div>
                <div className="setting-desc">
                  Jika folder Google Drive sekolah bersifat <strong>Private / Restricted</strong> dan
                  PC sudah terpasang <strong>Google Drive for Desktop</strong> (mis.{' '}
                  <code>G:\My Drive\Consolidation</code> di Windows atau{' '}
                  <code>GoogleDrive</code> di Mac), attach foldernya di sini. Aplikasi akan membaca
                  &amp; <strong>Auto-Watch live</strong> setiap perubahan dari Drive tanpa perlu
                  upload manual!
                </div>
              </div>
              <div className="head-actions">
                <button
                  className="btn"
                  disabled={attachingLocal}
                  onClick={async () => {
                    setAttachingLocal(true);
                    try {
                      const res = await api.attachLiveDriveFolderDialog();
                      onStateChange(res.state);
                      if (res.ok && res.added > 0) {
                        if (res.state.classes.length > 0) {
                          void syncAllHtmlFiles(api, res.state.assets).catch(() => {});
                        }
                        onToast(
                          `Attached ${res.added} live Google Drive Desktop folder(s) & synced reports!`
                        );
                      } else if (res.error) {
                        onToast(`Attach folder failed: ${res.error}`);
                      }
                    } finally {
                      setAttachingLocal(false);
                    }
                  }}
                >
                  <FolderIcon />
                  <span>{attachingLocal ? 'Attaching...' : 'Attach Local Drive Folder'}</span>
                </button>
              </div>
            </div>

            {liveLocalFolders.length > 0 && (
              <div style={{ marginTop: 10, display: 'flex', flexDirection: 'column', gap: 6 }}>
                {liveLocalFolders.map((sf) => (
                  <div key={sf.id} className="drive-last-note" style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 10 }}>
                    <span>
                      <strong>{sf.label}</strong> &middot; <code>{sf.folderPath}</code>
                    </span>
                    <button
                      className="btn sm ghost"
                      onClick={() => void api.openPath(sf.folderPath)}
                    >
                      <ExternalLinkIcon />
                      <span>Open</span>
                    </button>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      </div>
    </>
  );
}
