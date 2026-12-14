import type { McEra } from "../lib/types";

interface Props {
  era: McEra;
}

/**
 * Procedural atmospheric backdrop keyed to the active profile's Minecraft era.
 * Zero external art, zero Mojang assets, zero hardcoded colors — every fill and
 * stroke resolves through tokens.generated.css.
 */
export function HeroBackdrop({ era }: Props) {
  return (
    <>
      <div className={`hero-mesh hero-mesh--${era}`} aria-hidden="true" />
      <svg
        className="hero-art-svg"
        viewBox="0 0 1200 360"
        preserveAspectRatio="xMidYMax slice"
        aria-hidden="true"
      >
        <circle cx="940" cy="92" r="144" fill="var(--accent-default)" opacity="0.16" />
        <circle cx="940" cy="92" r="64" fill="var(--accent-fg)" opacity="0.12" />
        <path
          d="M0 248 L120 206 L250 232 L390 166 L540 214 L710 142 L860 198 L1020 148 L1200 186 L1200 360 L0 360 Z"
          fill="var(--surface-raised)"
          opacity="0.54"
        />
        <path
          d="M0 286 L170 252 L320 276 L490 218 L660 264 L840 214 L1030 256 L1200 228 L1200 360 L0 360 Z"
          fill="var(--surface-card)"
          opacity="0.74"
        />
        <path
          d="M0 248 L120 206 L250 232 L390 166 L540 214 L710 142 L860 198 L1020 148 L1200 186"
          stroke="var(--accent-fg)"
          strokeOpacity="0.28"
          strokeWidth="1.25"
          fill="none"
        />
      </svg>
      <div className="hero-scrim-top" aria-hidden="true" />
      <div className="hero-scrim-left" aria-hidden="true" />
      <div className="hero-scrim-bottom" aria-hidden="true" />
    </>
  );
}
