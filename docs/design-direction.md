# Vantage Client — Visual Overhaul Direction (Gate 1)

> **Status:** Gate 1 Direction & Static Specimens — awaiting approval before Gate 2 (Token Migration) or any React screen edits.

---

## 1. Intent & Chosen Direction ("Cinematic Surface")

Vantage Client shifts from its restrained, sidebar-heavy utility shell ("Obsidian Optics v1") to **Cinematic Surface**—an art-forward, dark, high-contrast desktop launcher shaped around the visual energy of OneLauncher / OneClient while remaining 100% MIT-licensed, zero-telemetry, `'self'`-CSP compliant, and built around Vantage's seven signature features. Navigation moves from a `68px` left icon rail to a frameless `56px` top header with wide-tracked uppercase `VANTAGE` branding on the left, four centered text links (`Home`, `Versions`, `HUD`, `Console`) marked by a `2px` underline, and inline utility chrome (`Settings`, `Accounts`, window controls) on the right—opening the full window width to a scrimmed, full-bleed hero, bold `48px` display typography, flat hairline cards, chunky mono telemetry tiles, and one unmistakable electric indigo accent (`#2E56FF`).

### Why This Direction (and What You Trade Away vs. Second-Best)

- **Chosen — Cinematic Surface (Top-Center Nav + Full-Bleed Hero):** Gives the launcher an unmistakable flagship game-client silhouette, frees `68px–208px` of horizontal room at our `1024×640` minimum width so 3-column version cards and the 16:9 HUD Studio breathe cleanly, and lets visual art + `48px` display type carry hierarchy instead of nested utility chrome.
- **Second-Best — Editorial Split Rail (`208px` Left Sidebar + Hero Canvas):** Closer to Modrinth App / Linear, with grouped sidebar navigation (`Play`, `Library`, `HUD`, `Tools`) always visible alongside the canvas.
  - **What you gain by choosing Top-Center Nav:** True edge-to-edge hero immersion, cleaner visual parity with OneClient, and zero wasted horizontal width at `1024×640`.
  - **What you trade away:** Top-center nav saturates past 5–6 top-level routes (so future tools must live as sub-tabs inside `Versions` or `Console`), and `Settings` still requires its own internal left sidebar (`196px`) for grouped categories.

---

## 2. Proposed Token Schema v2 (`shared/design-tokens/design-tokens.json`)

Every color, surface, scrim, border, typography step, spacing unit, layout dimension, radius, and motion timing is defined below. No old v1 token names carry forward by accident; Gate 2 migrates `xtask/src/tokens.rs` and all CSS/Rust consumers cleanly.

```json
{
  "meta": {
    "name": "Vantage Client — Cinematic Surface",
    "schema": 2,
    "version": "2.0.0"
  },
  "surface": {
    "canvas": "#0B0D10",
    "base": "#101318",
    "card": "#14171D",
    "raised": "#1A1E26",
    "active": "#222732",
    "inset": "#080A0D",
    "overlay": "rgba(11, 13, 16, 0.86)",
    "header": "rgba(11, 13, 16, 0.82)",
    "hud-widget": "rgba(11, 13, 16, 0.62)",
    "backdrop-dim": "rgba(0, 0, 0, 0.45)"
  },
  "text": {
    "primary": "#F4F6FA",
    "secondary": "#A6AEBF",
    "muted": "#80899D",
    "disabled": "#555D70",
    "on-accent": "#FFFFFF"
  },
  "accent": {
    "default": "#2E56FF",
    "hover": "#4166FF",
    "press": "#2347E6",
    "fg": "#7C98FF",
    "soft": "rgba(46, 86, 255, 0.16)",
    "edge": "rgba(46, 86, 255, 0.48)",
    "guide": "#2DD4BF",
    "guide-soft": "rgba(45, 212, 191, 0.14)"
  },
  "border": {
    "hairline": "rgba(255, 255, 255, 0.07)",
    "subtle": "rgba(255, 255, 255, 0.12)",
    "control": "rgba(255, 255, 255, 0.34)",
    "strong": "rgba(255, 255, 255, 0.44)",
    "focus": "#7C98FF"
  },
  "state": {
    "ready-fg": "#34D399",
    "ready-bg": "rgba(52, 211, 153, 0.14)",
    "ready-edge": "rgba(52, 211, 153, 0.36)",
    "warn-fg": "#FBBF24",
    "warn-bg": "rgba(251, 191, 36, 0.14)",
    "warn-edge": "rgba(251, 191, 36, 0.36)",
    "error-fg": "#F87171",
    "error-bg": "rgba(248, 113, 113, 0.14)",
    "error-edge": "rgba(248, 113, 113, 0.38)",
    "legacy-fg": "#A78BFA",
    "legacy-bg": "rgba(167, 139, 250, 0.14)",
    "legacy-edge": "rgba(167, 139, 250, 0.36)"
  },
  "provider": {
    "modrinth": "#00AF5C",
    "modrinth-soft": "rgba(0, 175, 92, 0.14)",
    "curseforge": "#F16436",
    "curseforge-soft": "rgba(241, 100, 54, 0.14)"
  },
  "hero": {
    "scrim-top": "linear-gradient(180deg, rgba(11, 13, 16, 0.88) 0%, rgba(11, 13, 16, 0.24) 42%, rgba(11, 13, 16, 0) 64%)",
    "scrim-bottom": "linear-gradient(0deg, #0B0D10 0%, rgba(11, 13, 16, 0.92) 26%, rgba(11, 13, 16, 0.42) 60%, rgba(11, 13, 16, 0) 100%)",
    "scrim-left": "linear-gradient(90deg, rgba(11, 13, 16, 0.88) 0%, rgba(11, 13, 16, 0.42) 48%, rgba(11, 13, 16, 0) 80%)",
    "card-scrim": "linear-gradient(0deg, rgba(11, 13, 16, 0.94) 0%, rgba(11, 13, 16, 0.45) 55%, rgba(11, 13, 16, 0.18) 100%)",
    "mesh-legacy": "radial-gradient(65% 85% at 78% 24%, rgba(124, 92, 255, 0.34) 0%, rgba(46, 86, 255, 0.22) 40%, rgba(11, 13, 16, 0) 78%)",
    "mesh-modern": "radial-gradient(65% 85% at 76% 24%, rgba(46, 86, 255, 0.38) 0%, rgba(45, 212, 191, 0.16) 44%, rgba(11, 13, 16, 0) 78%)",
    "mesh-classic": "radial-gradient(65% 85% at 76% 24%, rgba(52, 211, 153, 0.28) 0%, rgba(46, 86, 255, 0.20) 44%, rgba(11, 13, 16, 0) 78%)",
    "blur-static-px": 14.0
  },
  "elevation": {
    "none": "none",
    "popover": "0 14px 36px rgba(0, 0, 0, 0.62)",
    "modal": "0 20px 48px rgba(0, 0, 0, 0.72)"
  },
  "typography": {
    "fonts": {
      "sans": "'Geist', 'Inter', system-ui, -apple-system, sans-serif",
      "mono": "'JetBrains Mono', ui-monospace, SFMono-Regular, Menlo, monospace"
    },
    "scale": {
      "display": { "font": "sans", "size_px": 48.0, "line_height_px": 52.0, "weight": 600, "tracking_em": -0.035 },
      "heading": { "font": "sans", "size_px": 28.0, "line_height_px": 34.0, "weight": 600, "tracking_em": -0.025 },
      "stat":    { "font": "mono", "size_px": 28.0, "line_height_px": 32.0, "weight": 500, "tracking_em": -0.02 },
      "title":   { "font": "sans", "size_px": 16.0, "line_height_px": 22.0, "weight": 600, "tracking_em": -0.015 },
      "body":    { "font": "sans", "size_px": 14.0, "line_height_px": 20.0, "weight": 400, "tracking_em": 0.0 },
      "caption": { "font": "sans", "size_px": 12.0, "line_height_px": 16.0, "weight": 500, "tracking_em": 0.01 },
      "mono":    { "font": "mono", "size_px": 12.0, "line_height_px": 18.0, "weight": 400, "tracking_em": 0.0 }
    },
    "wordmark": { "size_px": 20.0, "weight": 700, "tracking_em": 0.18 }
  },
  "spacing_px": {
    "1": 4.0,
    "2": 8.0,
    "3": 12.0,
    "4": 16.0,
    "5": 20.0,
    "6": 24.0,
    "8": 32.0,
    "10": 40.0,
    "12": 48.0
  },
  "layout_px": {
    "window-default-width": 1200.0,
    "window-default-height": 827.0,
    "window-min-width": 1024.0,
    "window-min-height": 640.0,
    "header-height": 56.0,
    "hero-height": 336.0,
    "hero-height-compact": 284.0,
    "content-max-width": 1240.0,
    "settings-nav-width": 208.0,
    "settings-form-max-width": 720.0,
    "inspector-width": 360.0,
    "hud-snap-grid": 8.0,
    "hud-safe-margin": 12.0,
    "ingame-modal-width": 880.0,
    "ingame-modal-height": 560.0
  },
  "radius_px": {
    "window": 12.0,
    "card": 14.0,
    "modal": 16.0,
    "control": 9.0,
    "avatar": 6.0,
    "badge": 6.0,
    "hud-widget": 6.0,
    "pill": 9999.0
  },
  "motion": {
    "easing": "cubic-bezier(0.16, 1, 0.3, 1)",
    "fast-ms": 110,
    "nav-ms": 160,
    "modal-ms": 180
  }
}
```

---

## 3. Replacement UI Guardrails (Proposed `AGENTS.md` §3)

Each rule is concrete, mechanically checkable, and backed by an engineering or usability rationale:

1. **Single Loud Accent + Brand Exception:** `--accent-default` (`#2E56FF`) is the sole saturated UI accent for primary CTAs, active nav/tab underlines, active toggles, and chart bars. The only permitted non-accent brand colors are Modrinth (`--provider-modrinth`) and CurseForge (`--provider-curseforge`) inside provider selectors, plus semantic state pills (`ready`, `warn`, `error`, `legacy`).
   - *Rationale:* One loud indigo accent creates immediate focal hierarchy over dark key art without turning the launcher into neon soup.
2. **Flat Hairline Surfaces, Zero Card Drop Shadows:** Cards (`--surface-card`), stat tiles, and catalogue items use `1px` `--border-hairline` borders with `--elevation-none`. Shadows (`--elevation-popover`, `--elevation-modal`) are permitted exclusively on floating overlays (`Popover`, `Dialog`, in-game `Right Shift` modal).
   - *Rationale:* Flat surfaces keep GPU compositing cheap in WebView2 and let typography and hero imagery carry depth instead of muddy dark-on-dark blur shadows.
3. **Scrimmed Art Only (Max 3 Visual Planes):** Full-bleed heroes and 16:9 art cards must always layer a dark scrim (`--hero-scrim-bottom` / `--hero-card-scrim`) beneath foreground text. Non-hero pages remain strictly 2 planes (`--surface-canvas` → `--surface-card`).
   - *Rationale:* Hero art needs a scrim, which costs one elevation layer of contrast; limiting non-hero pages to two planes prevents nested "box-inside-box" clutter.
4. **Strict Zero-Literal Token Discipline:** `grep -rE "#[0-9a-fA-F]{3,8}|rgba?\(" apps/desktop/src --include=*.tsx` must return zero matches. Every color, radius, font size, spacing, and shadow resolves through `tokens.generated.css`.
   - *Rationale:* Guarantees launcher and in-game HUD parity from one SSOT and eliminates silent visual drift across screens.
5. **Contrast & Control Legibility Floor:** Body text must achieve `≥ 4.5:1`, large text (`≥ 24px` or `19px` bold) and interactive control borders (`--border-control`) must achieve `≥ 3.0:1`, and every focusable element must display a visible `2px` `--border-focus` ring.
   - *Rationale:* High-contrast dark UIs fail fastest when inputs and inactive toggles vanish into near-black cards.
6. **Mono Tabular Telemetry:** Every dynamic metric (FPS, 1% lows, ping, MB/s, percentages, RAM, Minecraft version IDs, share codes, timestamps) uses `--font-mono` with `font-variant-numeric: tabular-nums`.
   - *Rationale:* Prevents horizontal digit jitter during live downloads and gameplay profiling.
7. **WebView2 60fps Motion Budget:** Animate `transform` and `opacity` only; zero animated `backdrop-filter`; static blur is restricted to small-radius overlays (`≤ 14px`) and the frameless header; route transitions `≤ 180ms`; honor `prefers-reduced-motion` and the in-app Reduce Animations toggle.
   - *Rationale:* Effects that are free in native Skia (OneLauncher) stall integrated GPUs when animated in Chromium/WebView2.
8. **Dual-Viewport No-Overflow Guarantee:** Every screen must render at both `1200×827` and `1024×640` with zero horizontal scroll (`scrollWidth <= clientWidth`) and zero clipped primary actions.
   - *Rationale:* `1024×640` is the declared Tauri `minWidth × minHeight`; layouts that only work at `1440px` break on laptops.

---

## 4. Type Ramp (7 Steps)

Fonts are bundled locally (`@fontsource/geist` + `@fontsource/jetbrains-mono`), zero remote requests.

| Step | Font | Size / Line-Height | Weight | Tracking | Where Used |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `display` | Geist | `48px / 52px` (`40px / 44px` at `≤1080px`) | `600` | `-0.035em` | Home full-bleed hero active profile title |
| `heading` | Geist | `28px / 34px` | `600` | `-0.025em` | Page headers (`Versions`, `HUD Studio`, `Console`, `Settings`) |
| `stat` | JetBrains Mono | `28px / 32px` (`tabular-nums`) | `500` | `-0.02em` | 5-up telemetry tile values (`486`, `214`, `100%`, `2.0 GB`) |
| `title` | Geist | `16px / 22px` | `600` | `-0.015em` | 16:9 card overlay titles, inspector headers, Crash Doctor headline |
| `body` | Geist | `14px / 20px` | `400` (`500` controls) | `0em` | Standard copy, buttons, top nav links, settings rows |
| `caption` | Geist | `12px / 16px` | `500` | `+0.01em` | Stat labels, badge pills, helper descriptions, small-caps eyebrows |
| `mono` | JetBrains Mono | `12px / 18px` (`tabular-nums`) | `400` | `0em` | Version IDs (`1.8.9`), share codes (`VNT-84K2`), console logs, coordinates |

Wordmark exception: `VANTAGE` in top-left header uses Geist `20px`, weight `700`, tracking `+0.18em`, uppercase.

---

## 5. Palette Proof (Verified WCAG 2.1 Contrast Ratios)

All values below were computed directly from sRGB relative luminance (`#RRGGBB`, alpha composited onto target surface where translucent):

### Text on Surfaces

| Surface | Hex | `text.primary` (`#F4F6FA`) | `text.secondary` (`#A6AEBF`) | `text.muted` (`#80899D`) | `text.disabled` (`#555D70`) |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `surface.canvas` | `#0B0D10` | **17.98:1** (AAA) | **8.74:1** (AAA) | **5.54:1** (AA) | 2.95:1 (inactive) |
| `surface.base` | `#101318` | **17.20:1** (AAA) | **8.36:1** (AAA) | **5.30:1** (AA) | 2.82:1 (inactive) |
| `surface.card` | `#14171D` | **16.59:1** (AAA) | **8.06:1** (AAA) | **5.11:1** (AA) | 2.72:1 (inactive) |
| `surface.raised` | `#1A1E26` | **15.43:1** (AAA) | **7.50:1** (AAA) | **4.76:1** (AA) | 2.53:1 (inactive) |
| `surface.inset` | `#080A0D` | **18.32:1** (AAA) | **8.90:1** (AAA) | **5.65:1** (AA) | 3.01:1 (inactive) |

### Accent, Control Borders, Status & Providers

| Foreground / UI Element | Value | On `canvas` (`#0B0D10`) | On `card` (`#14171D`) | On `raised` (`#1A1E26`) | Verdict |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `text.on-accent` on `accent.default` | `#FFFFFF` on `#2E56FF` | — | **5.40:1** | — | PASS (AA normal text) |
| `accent.default` (underlines, bars, active pills) | `#2E56FF` | **3.61:1** | **3.33:1** | **3.09:1** | PASS (≥ 3:1 everywhere) |
| `accent.fg` (small indigo links/labels) | `#7C98FF` | **7.22:1** | **6.66:1** | **6.20:1** | PASS (AA normal text) |
| `border.control` (inputs, toggles, checkboxes) | `rgba(255,255,255,0.34)` | **3.04:1** | **3.12:1** | **3.12:1** | PASS (WCAG 1.4.11 ≥ 3:1) |
| `state.ready-fg` | `#34D399` | **10.12:1** | **9.34:1** | **8.69:1** | PASS (AAA) |
| `state.warn-fg` | `#FBBF24` | **11.66:1** | **10.75:1** | **10.01:1** | PASS (AAA) |
| `state.error-fg` | `#F87171` | **7.03:1** | **6.49:1** | **6.04:1** | PASS (AA+) |
| `state.legacy-fg` | `#A78BFA` | **7.15:1** | **6.60:1** | **6.14:1** | PASS (AA+) |
| `provider.modrinth` | `#00AF5C` | **6.75:1** | **6.23:1** | **5.80:1** | PASS (AA) |
| `provider.curseforge` | `#F16436` | **6.13:1** | **5.65:1** | **5.26:1** | PASS (AA) |

> **Why `#2E56FF` instead of raw `#254BFF`?** Raw `#254BFF` falls to `2.81:1` on `--surface-raised` (`#1A1E26`), failing WCAG 1.4.11 (`≥ 3:1`) for non-text UI indicators. Raising luminance slightly to `#2E56FF` keeps the identical electric indigo hue while passing `≥ 3.09:1` on every surface AND keeping `#FFFFFF` CTA text at `5.40:1`.

---

## 6. Borrowed / Rejected Table (OneLauncher / OneClient Reference)

| Element | Decision | Rationale |
| :--- | :--- | :--- |
| Near-black blue-tinted canvas (`#0B0D10`) + flat hairline cards (`#14171D`) | **Borrowed** | Clean editorial contrast without murky box-shadows; zero licence overlap. |
| Top-center text nav (`2px` active underline) + uppercase wordmark + inline right chrome | **Borrowed** | Unlocks full-bleed hero width and gives `1024×640` extra horizontal breathing room. |
| Single loud electric indigo accent + dark hairline secondary CTA beside it | **Borrowed (calibrated to `#2E56FF`)** | Adjusted +9 luminance steps so interactive underlines/bars clear 3:1 on raised surfaces while preserving the exact electric-indigo character. |
| `48px` semibold hero display type + 5-up stat tile strip + horizontal underline detail tabs | **Borrowed** | Makes active profile identity and live performance telemetry scannable in <1 second. |
| 16:9 catalogue cards with top-left badge pill, bottom-left title overlay, blurred dominant-colour wash | **Borrowed** | Art-forward browsing that makes Versions/Profiles feel like a modern game library instead of a spreadsheet. |
| Provider brand colors (Modrinth `#00AF5C`, CurseForge `#F16436`) in segmented selector | **Borrowed** | Instant ecosystem recognition; explicitly scoped as the sole accent exception. |
| `360px` right-side sectioned HUD inspector (Position / Scale / Background / Appearance / Visibility) | **Borrowed** | Maps 1:1 onto our HUD Studio and future in-game `Right Shift` panel. |
| OneLauncher source code, QML/Freya components, bundled icons, shaders, or copy | **Rejected** | **Licence wall:** OneLauncher is GPL-3.0; Vantage is MIT. Zero code or assets copied. |
| Mojang promotional key art / remote CDN hero banners | **Rejected** | **Licence + CSP:** Mojang renders cannot be redistributed; `default-src 'self'` blocks remote images. |
| Animated full-window glass blur / continuous Skia backdrop shaders | **Rejected** | **Performance:** Free in native Skia, expensive in WebView2 on integrated GPUs. Static small-radius blur only. |
| Light / Glass theme switcher + arbitrary hex color picker in Gate 1–3 | **Deferred (Optional)** | Adds a 4× contrast QA matrix before core screens settle. If added later, persists via `vantage-store` `settings` table + typed command (never `localStorage`). |
| Cosmetics / news / social feed chrome | **Rejected** | **Taste + Zero Telemetry:** Conflicts with zero-telemetry guarantee and buries Preflight, Crash Doctor, and Time-Machine. |

---

## 7. Hero-Art Strategy (§3a — Zero Licence, `'self'` CSP)

Vantage achieves a genuine full-bleed hero without Mojang renders or remote URLs using a **two-tier local pipeline**:

1. **Primary Layer — Player's Own Latest Screenshot:** When `instances/<profile_id>/screenshots/` contains PNGs, the Rust host (`vantage-desktop`) resolves the newest capture via Tauri's local `asset:` protocol (`img-src 'self' asset: http://asset.localhost data:`), rendered behind a static CSS `filter: blur(2px) scale(1.04)` (non-animated, zero per-frame cost) and masked by `--hero-scrim-top` + `--hero-scrim-bottom` + `--hero-scrim-left`. Your own builds and worlds automatically become your launcher's hero art.
2. **Fallback Layer (Empty Folder / First Run / Browser Preview):** A deterministic **procedural dark atmospheric mesh** (`--hero-mesh-legacy` / `--hero-mesh-modern` / `--hero-mesh-classic`) layered over an inline vector horizon silhouette and a tiny (`< 4 KB`) build-time static film-grain SVG noise pattern. Total image payload in `dist/` stays **< 40 KB** (well under the `1.5 MB` cap), loads in `< 1ms`, and requires zero network requests.

---

## 8. Static HTML Specimens (Gate 1 Artifacts)

Built using **only** generated v2 CSS custom properties (`docs/specimens/tokens-v2.generated.css`) and local `@fontsource/geist` + `@fontsource/jetbrains-mono` fonts (zero CDN, zero hardcoded hex/rgba/px in layout CSS):

- `docs/specimens/home.html` — Full-bleed hero, Preflight strip, 5-up telemetry tiles, 3-up 16:9 profile cards, quick-join servers, and non-intrusive Crash Doctor hook.
- `docs/specimens/versions.html` — Provider segmented control (Vantage / Modrinth / CurseForge), era chips, 3-column 16:9 release cards with blurred dominant-hue wash, and sticky `360px` detail panel (`Overview`, `Mods`, `Snapshots`, `Share VNT-84K2`, Auto-Profile chips).
