# SpInS Report Studio — Rust + Tauri v2 + Typst Edition

Aplikasi desktop lintas-platform (macOS & Windows) super ringan (~15–25 MB) untuk **SpInS Interactional School** berbasis **Rust + Tauri v2 + Typst** (100% offline, tanpa Chromium/Node runtime).

## Keunggulan Utama vs Versi Electron
- **Fokus 100% A5 3-Paper:** Layout A4 dihapus agar lebih ramping, sync 2x lebih cepat, dan UI bebas tombol duplikat.
- **Ukuran aplikasi jauh lebih kecil:** ~15–25 MB (vs Electron ~85–128 MB) dengan binary native Rust + WebView OS.
- **Native Offline PDF Engine (`typst` + `typst-pdf` + `rayon`):** Generate **A5 3-Paper (`148mm × 210mm`, tepat 3 halaman/siswa)** langsung dari Rust secara paralel tanpa butuh Chrome/Edge — tombol **Print** & **PDF** (per siswa maupun per kelas) otomatis generate PDF A5 terbaru dan membukanya langsung di PDF viewer OS.
- **UI Modern & Responsif:** Navigasi utama (`Classes`, `Folders & Sync`, `Data Audit`, `Reset Data`) dipindah ke sidebar modern sehingga header atas tetap bersih dan tidak berantakan meski jendela desktop dikecilkan hingga `800px`.
- **Asset tertanam di binary (`include_bytes!`):** `MonotypeCorsiva.ttf` & logo SpInS/Cambridge menyatu dalam executable sehingga tidak pernah hilang saat distribusi.
- **Paritas fitur penuh:** Managed `<OutputDir>/Consolidation/`, `notify` Auto-Watch, `calamine` Excel Parser (100% Empty-Data Guard), `rusqlite` SQLite incremental sync, Report Period `(June 2026)`, Issue Date, Total School Days (auto-infer `98`), Auto Next Class Promotion (`PROMOTION GRANTED TO GRADE <N+1>`), Delete Class, Reset Data, dan native `zip` export.

## Struktur Modular
```
rust-migration/
├── index.html
├── package.json
├── vite.config.ts
├── assets/                          # MonotypeCorsiva.ttf & logo SpInS/Cambridge
├── src/                             # Frontend UI modular (React 19 + TypeScript TSX + Vite)
│   ├── main.tsx & App.tsx           # Root React app, state, Tauri event listeners & modals
│   ├── shared/types.ts              # Kontrak DTO & API
│   ├── api/tauriBridge.ts           # Bridge invoke() / listen() / native drag-drop Tauri v2
│   ├── utils/format.ts              # Formatter waktu, ukuran file & auto next academic year
│   ├── components/                  # Icons, SetupScreen, Topbar, Sidebar, ConfirmModal, ResetModal, PreviewModal, ArchiveInspectModal
│   ├── views/                       # ClassView, FoldersView, ArchiveView, AuditView (.tsx)
│   └── styles.css
└── src-tauri/                       # Backend Native Rust (Tauri v2)
    ├── Cargo.toml
    ├── tauri.conf.json
    ├── capabilities/default.json
    ├── src/
    │   ├── main.rs & lib.rs         # Bootstrap Tauri v2 & wiring IPC
    │   ├── models.rs                # Serde DTOs (camelCase JSON)
    │   ├── formatters.rs            # Pure Empty-Data Guard, grade, attendance, promotion
    │   ├── core/
    │   │   ├── database.rs          # rusqlite (bundled SQLite)
    │   │   └── excel_parser.rs      # calamine parser (values + formulas + visible sheets)
    │   ├── renderers/
    │   │   ├── assets.rs            # Embedded TTF & PNG via include_bytes!
    │   │   ├── html_a5.rs           # Official A5 3-Paper HTML + CSS
    │   │   ├── html_a4.rs           # Cambridge A4 1-Page HTML + CSS
    │   │   └── pdf_typst.rs         # Native offline Typst -> PDF engine (A5 & A4)
    │   ├── services/
    │   │   ├── workspace_files.rs   # SHA-256, lock (~$) check, copy Consolidation/, cleanup
    │   │   ├── zip_service.rs       # Native ZIP archive builder
    │   │   └── sync_manager.rs      # Incremental sync, parallel PDFs, notify Auto-Watch
    │   └── commands/                # Tauri IPC handlers (workspace, report_meta, export)
    └── tests/
        └── core_verification.rs     # 12 end-to-end tests + Typst PDF verification
```

## Cara Menjalankan & Test (Sebelum Build Installer)
```bash
cd "/Users/iphint/Downloads/Half Yearly Asessment 2026-2027/rust-migration"
npm start           # Jalankan jendela aplikasi Tauri dev mode (live preview)
npm run test:core   # Jalankan 12 integration test Rust + Typst PDF pada 26 file Excel asli
npm run typecheck   # Cek tipe TypeScript frontend
```

## Cara Build Installer (Saat Siap Distribusi)
```bash
cd "/Users/iphint/Downloads/Half Yearly Asessment 2026-2027/rust-migration"
npm run dist        # Build installer native (.dmg / .app di macOS, .msi / .exe di Windows)
```
Output installer akan tersimpan di `src-tauri/target/release/bundle/`.
