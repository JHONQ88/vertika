/** Isotipo único de Vértika (landing, login y fallback de carga). */
export function LogoMark({ size = 34 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 32 32" aria-hidden="true" focusable="false">
      <defs>
        <linearGradient id="vertika-logo-g" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0%" stopColor="#12B886" />
          <stop offset="100%" stopColor="#0B7285" />
        </linearGradient>
      </defs>
      <rect width="32" height="32" rx="9" fill="url(#vertika-logo-g)" />
      <path d="M9 23.5 16 8.5l7 15" fill="none" stroke="#fff" strokeWidth="3" strokeLinecap="round" strokeLinejoin="round" />
      <circle cx="16" cy="23.5" r="1.7" fill="#fff" />
    </svg>
  );
}
