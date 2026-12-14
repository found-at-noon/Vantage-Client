/**
 * Deterministic, abstract "ridge" scene used behind the Home hero.
 * Pure geometry — no external art, no copyrighted Minecraft assets.
 */
export function HeroScene() {
  return (
    <svg
      className="hero-art"
      viewBox="0 0 1440 560"
      preserveAspectRatio="xMidYMax slice"
      aria-hidden="true"
    >
      <defs>
        <linearGradient id="vantage-sky" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor="#1E2A44" />
          <stop offset="52%" stopColor="#0E1420" />
          <stop offset="100%" stopColor="#090C12" />
        </linearGradient>
        <radialGradient id="vantage-glow" cx="74%" cy="16%" r="58%">
          <stop offset="0%" stopColor="#4C8DFF" stopOpacity="0.5" />
          <stop offset="55%" stopColor="#4C8DFF" stopOpacity="0.07" />
          <stop offset="100%" stopColor="#4C8DFF" stopOpacity="0" />
        </radialGradient>
        <linearGradient id="vantage-ridge-a" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor="#212D44" />
          <stop offset="100%" stopColor="#161E2E" />
        </linearGradient>
        <linearGradient id="vantage-ridge-b" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor="#182131" />
          <stop offset="100%" stopColor="#0F1621" />
        </linearGradient>
        <linearGradient id="vantage-ridge-c" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor="#111823" />
          <stop offset="100%" stopColor="#090D14" />
        </linearGradient>
      </defs>

      <rect width="1440" height="560" fill="url(#vantage-sky)" />
      <rect width="1440" height="560" fill="url(#vantage-glow)" />
      <circle cx="1064" cy="112" r="46" fill="#C9DCFF" opacity="0.14" />
      <circle cx="1064" cy="112" r="22" fill="#E6EFFF" opacity="0.26" />

      <path
        d="M0 338 L96 306 L168 322 L246 276 L332 306 L418 250 L512 296 L606 262 L704 304 L806 244 L892 286 L988 254 L1084 300 L1180 264 L1276 302 L1372 272 L1440 292 L1440 560 L0 560 Z"
        fill="url(#vantage-ridge-a)"
      />
      <path
        d="M0 402 L110 372 L196 392 L300 350 L404 386 L512 336 L620 378 L724 344 L828 384 L940 340 L1048 380 L1156 348 L1264 386 L1372 352 L1440 372 L1440 560 L0 560 Z"
        fill="url(#vantage-ridge-b)"
      />
      <path
        d="M0 470 L132 442 L248 466 L372 430 L500 462 L628 428 L756 460 L884 432 L1012 464 L1140 436 L1268 466 L1392 440 L1440 452 L1440 560 L0 560 Z"
        fill="url(#vantage-ridge-c)"
      />

      <path
        d="M0 338 L96 306 L168 322 L246 276 L332 306 L418 250 L512 296 L606 262 L704 304 L806 244 L892 286 L988 254 L1084 300 L1180 264 L1276 302 L1372 272 L1440 292"
        stroke="#4C8DFF"
        strokeOpacity="0.34"
        strokeWidth="1.5"
        fill="none"
      />
      <path
        d="M0 402 L110 372 L196 392 L300 350 L404 386 L512 336 L620 378 L724 344 L828 384 L940 340 L1048 380 L1156 348 L1264 386 L1372 352 L1440 372"
        stroke="#2DD4BF"
        strokeOpacity="0.18"
        strokeWidth="1.25"
        fill="none"
      />

      <g fill="#9AA4B8" opacity="0.35">
        <rect x="322" y="218" width="2" height="2" />
        <rect x="612" y="176" width="2" height="2" />
        <rect x="884" y="150" width="2" height="2" />
        <rect x="1210" y="196" width="2" height="2" />
        <rect x="1338" y="132" width="2" height="2" />
      </g>
    </svg>
  );
}
