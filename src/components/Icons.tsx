/** Reusable crisp SVG icons for SpInS Report Studio UI. */

interface IconProps {
  className?: string;
}

export function PlusIcon({ className = 'ic' }: IconProps) {
  return (
    <svg className={className} viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.6">
      <path d="M8 3.5v9M3.5 8h9" strokeLinecap="round" />
    </svg>
  );
}

export function PrinterIcon({ className = 'ic' }: IconProps) {
  return (
    <svg
      className={className}
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d="M4.2 5.5V2.5h7.6v3M4.2 11.2H2.5V6.6c0-.6.5-1.1 1.1-1.1h8.8c.6 0 1.1.5 1.1 1.1v4.6h-1.7M4.2 9.2h7.6v4.3H4.2V9.2Z" />
    </svg>
  );
}

export function RefreshIcon({ className = 'ic' }: IconProps) {
  return (
    <svg
      className={className}
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d="M13.2 8a5.2 5.2 0 1 1-1.4-3.5M13.2 2.8v2.7h-2.7" />
    </svg>
  );
}

export function FolderIcon({ className = 'ic' }: IconProps) {
  return (
    <svg className={className} viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5">
      <path d="M2.2 4.5A1.3 1.3 0 0 1 3.5 3.2h2.7l1.3 1.5h5A1.3 1.3 0 0 1 13.8 6v5.5a1.3 1.3 0 0 1-1.3 1.3h-9a1.3 1.3 0 0 1-1.3-1.3V4.5Z" />
    </svg>
  );
}

export function ClassesIcon({ className = 'ic' }: IconProps) {
  return (
    <svg className={className} viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5">
      <rect x="2.2" y="2.5" width="11.6" height="11" rx="1.8" />
      <path d="M5.2 6h5.6M5.2 8.8h5.6M5.2 11.4h3.5" strokeLinecap="round" />
    </svg>
  );
}

export function ArchiveIcon({ className = 'ic' }: IconProps) {
  return (
    <svg className={className} viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5">
      <ellipse cx="8" cy="4" rx="5.2" ry="1.8" />
      <path d="M2.8 4v8c0 1 2.3 1.8 5.2 1.8s5.2-.8 5.2-1.8V4M2.8 8c0 1 2.3 1.8 5.2 1.8s5.2-.8 5.2-1.8" />
    </svg>
  );
}

export function AuditIcon({ className = 'ic' }: IconProps) {
  return (
    <svg className={className} viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5">
      <path d="M8 2.2 13.8 12.6a.9.9 0 0 1-.8 1.3H3a.9.9 0 0 1-.8-1.3L8 2.2Z" />
      <path d="M8 6.4v3.1M8 11.4h.01" strokeLinecap="round" />
    </svg>
  );
}

export function SearchIcon({ className = 'search-ic' }: IconProps) {
  return (
    <svg className={className} viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5">
      <circle cx="7.2" cy="7.2" r="4.6" />
      <path d="m10.8 10.8 2.8 2.8" strokeLinecap="round" />
    </svg>
  );
}

export function EyeIcon({ className }: IconProps) {
  return (
    <svg
      className={className}
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d="M1.5 8s2.4-4.2 6.5-4.2S14.5 8 14.5 8s-2.4 4.2-6.5 4.2S1.5 8 1.5 8Z" />
      <circle cx="8" cy="8" r="1.9" />
    </svg>
  );
}

export function MoreDotsIcon({ className }: IconProps) {
  return (
    <svg className={className} viewBox="0 0 16 16" fill="currentColor">
      <circle cx="3.2" cy="8" r="1.25" />
      <circle cx="8" cy="8" r="1.25" />
      <circle cx="12.8" cy="8" r="1.25" />
    </svg>
  );
}

export function FilePdfIcon({ className }: IconProps) {
  return (
    <svg
      className={className}
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d="M9.5 2H4.2A1.2 1.2 0 0 0 3 3.2v9.6A1.2 1.2 0 0 0 4.2 14h7.6a1.2 1.2 0 0 0 1.2-1.2V5.5L9.5 2Z" />
      <path d="M9.5 2v3.5H13M5.5 9.8h5M5.5 12h3.2" />
    </svg>
  );
}

export function CodeHtmlIcon({ className }: IconProps) {
  return (
    <svg
      className={className}
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d="M5.2 4.8 2 8l3.2 3.2M10.8 4.8 14 8l-3.2 3.2M9.2 3.2l-2.4 9.6" />
    </svg>
  );
}

export function SlidersIcon({ className = 'ic' }: IconProps) {
  return (
    <svg
      className={className}
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d="M2.5 4h11M2.5 8h11M2.5 12h11" />
      <circle cx="5.5" cy="4" r="1.4" fill="currentColor" />
      <circle cx="10.5" cy="8" r="1.4" fill="currentColor" />
      <circle cx="6.5" cy="12" r="1.4" fill="currentColor" />
    </svg>
  );
}

export function CloudIcon({ className = 'ic' }: IconProps) {
  return (
    <svg
      className={className}
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d="M4.5 12.5h7.2a2.8 2.8 0 0 0 .4-5.57A4.2 4.2 0 0 0 4 6.2a2.6 2.6 0 0 0 .5 6.3Z" />
      <path d="M8 10.5V7.2m0 0-1.5 1.5M8 7.2l1.5 1.5" />
    </svg>
  );
}

export function ExternalLinkIcon({ className = 'ic' }: IconProps) {
  return (
    <svg
      className={className}
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d="M9.5 2.5h4v4M13.5 2.5 7.5 8.5M6.5 4H3.8A1.3 1.3 0 0 0 2.5 5.3v6.9a1.3 1.3 0 0 0 1.3 1.3h6.9a1.3 1.3 0 0 0 1.3-1.3V9.5" />
    </svg>
  );
}
