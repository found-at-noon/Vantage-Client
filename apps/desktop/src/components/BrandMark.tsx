interface BrandMarkProps {
  size?: number;
  withWordmark?: boolean;
}

/** The "Aperture V" emblem paired with the uppercase VANTAGE wordmark. */
export function BrandMark({ size = 22, withWordmark = false }: BrandMarkProps) {
  return (
    <span className="inline-flex items-center gap-3">
      <svg
        width={size}
        height={size}
        viewBox="0 0 24 24"
        fill="none"
        aria-hidden="true"
      >
        <path
          d="M3.5 5H7.2L12 16.4L16.8 5H20.5L13.6 20.5H10.4L3.5 5Z"
          fill="currentColor"
        />
        <path d="M12 4.5L14 6.5L12 8.5L10 6.5L12 4.5Z" fill="var(--accent-default)" />
      </svg>
      {withWordmark ? <span className="brand-wordmark">VANTAGE</span> : null}
    </span>
  );
}
