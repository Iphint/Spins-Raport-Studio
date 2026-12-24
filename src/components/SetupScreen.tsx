interface SetupScreenProps {
  logoUri: string;
  itStaffLogoUri?: string;
  onPickOutputDir: () => void;
}

export function SetupScreen({ logoUri, itStaffLogoUri, onPickOutputDir }: SetupScreenProps) {
  return (
    <div className="setup-screen">
      <div className="setup-card">
        <div className="setup-logos">
          {logoUri && <img src={logoUri} className="setup-logo" alt="SpInS Interactional School" />}
          {itStaffLogoUri && (
            <img
              src={itStaffLogoUri}
              className="setup-it-logo"
              alt="SpInS School IT Staff 2026"
            />
          )}
        </div>
        <div className="setup-badge">Official A5 &middot; 3-Paper Edition</div>
        <h1>Welcome to SpInS Report Studio</h1>
        <p>
          Choose a workspace directory where Consolidation Excel copies and generated A5 3-Paper
          reports &amp; PDFs will be saved on your computer.
        </p>
        <div className="setup-steps">
          <div className="s-step">
            <span>1</span> Pick a workspace directory for Consolidation &amp; A5 reports
          </div>
          <div className="s-step">
            <span>2</span> Add Primary, Lower, or Higher Consolidation folders (copied into{' '}
            <code>Consolidation/</code>)
          </div>
          <div className="s-step">
            <span>3</span> Edit Excel inside <code>Consolidation/</code> &rarr; Auto-Watch updates
            reports &amp; PDFs
          </div>
        </div>
        <button className="btn primary lg" onClick={onPickOutputDir}>
          Choose Output Directory
        </button>
      </div>
    </div>
  );
}
