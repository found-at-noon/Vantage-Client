interface BrandMarkProps {
  size?: number;
  withWordmark?: boolean;
  className?: string;
}

/** The "Aperture V" emblem. Geometry is shared with the generated app icon. */
export function BrandMark({ size = 22, withWordmark = false, className }: BrandMarkProps) {
  return (
    <span className={`inline-flex items-center gap-2 ${className ?? ""}`}>
      <svg
        width={size}
        height={size}
        viewBox="0 0 24 24"
        fill="none"
        aria-hidden="true"
        style={{ display: "block" }}
      >
        <path
          d="M3.5 5H7.2L12 16.4L16.8 5H20.5L13.6 20.5H10.4L3.5 5Z"
          fill="currentColor"
        />
        <path d="M12 4.5L14 6.5L12 8.5L10 6.5L12 4.5Z" fill="var(--accent-primary)" />
      </svg>
      {withWordmark ? (
        <span
          style={{
            fontWeight: 600,
            letterSpacing: "-0.03em",
            fontSize: 13,
          }}
        >
          Vantage
        </span>
      ) : null}
    </span>
  );
}
