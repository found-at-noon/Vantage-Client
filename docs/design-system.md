# Vantage Client — Design System ("Cinematic Surface", v2)

## 1. Visual Direction
- **Aesthetic:** Art-forward, near-black blue-tinted desktop launcher inspired by the visual gesture of OneLauncher / OneClient, built 100% from scratch under MIT with zero copied code or Mojang assets.
- **Navigation:** Frameless `56px` top header (`data-tauri-drag-region`) with uppercase wide-tracked `VANTAGE` wordmark on the left, 4 centered text links (`Home`, `Versions`, `HUD`, `Console`) marked by a `2px` underline on active, and inline utility chrome (`Bell`, `Settings`, `Account`, `Min/Max/Close`) on the right.
- **Hero Art Pipeline (`'self'` CSP, zero external art):** Procedural era-keyed dark atmospheric meshes (`--hero-mesh-legacy`, `--hero-mesh-modern`, `--hero-mesh-classic`) with inline vector horizon geometry + heavy obsidian scrims (`--hero-scrim-top`, `--hero-scrim-left`, `--hero-scrim-bottom`), ready to layer local user screenshots from `instances/<id>/screenshots/` via Tauri's `asset:` protocol.

## 2. Canonical Tokens (`shared/design-tokens/design-tokens.json`, Schema v2)
Compiled via `cargo xtask tokens` to `apps/desktop/src/styles/tokens.generated.css` and `crates/vantage-hud-core/src/tokens.generated.rs`:
- **Surfaces:** Canvas `#0B0D10` · Base `#101318` · Card `#14171D` · Raised `#1A1E26` · Active `#222732` · Inset `#080A0D` · Overlay `rgba(11,13,16,0.86)` · Header `rgba(11,13,16,0.82)` · HUD Widget `rgba(11,13,16,0.62)`.
- **Accent:** Electric Indigo `#2E56FF` (hover `#4166FF`, press `#2347E6`, text accent `#7C98FF`, guide teal `#2DD4BF`). Calibrated from `#254BFF` so white CTA text clears `5.40:1` (AA) and indigo UI indicators clear `≥ 3.09:1` on every dark surface including `--surface-raised`.
- **Borders:** Hairline `rgba(255,255,255,0.07)` (flat card framing) · Subtle `rgba(255,255,255,0.12)` · Control `rgba(255,255,255,0.34)` (`≥ 3.04:1` WCAG 1.4.11 on all surfaces) · Focus `#7C98FF` (`≥ 6.20:1`).
- **States & Provider Exceptions:** Ready `#34D399` · Warn `#FBBF24` · Error `#F87171` · Legacy `#A78BFA` · Modrinth `#00AF5C` · CurseForge `#F16436`.

## 3. Type Ramp (Local Bundled Fonts: `Geist` + `JetBrains Mono`)
- `display`: `48px / 52px` (`40px / 44px` at `≤1080px`), 600, `-0.035em` — Home full-bleed hero title.
- `heading`: `28px / 34px`, 600, `-0.025em` — Page headers (`Versions`, `HUD Studio`, `Console`, `Settings`).
- `stat`: `28px / 32px` mono (`tabular-nums`), 500, `-0.02em` — 5-up profile stat tile values.
- `title`: `16px / 22px`, 600, `-0.015em` — 16:9 card titles, inspector headers, Crash Doctor headline.
- `body`: `14px / 20px`, 400 (500 controls) — Primary copy, top nav, settings rows.
- `caption`: `12px / 16px`, 500, `+0.01em` — Labels, pills, helper copy.
- `mono`: `12px / 18px` (`tabular-nums`), 400 — Version IDs, share codes (`VNT-84K2`), console logs, HUD coordinates.

## 4. Guardrails & Rationales (Mirrored in `AGENTS.md` §3)
1. **Single Loud Accent + Brand Exception:** `--accent-default` (`#2E56FF`) is the sole saturated accent; only Modrinth/CurseForge provider badges and semantic state pills are exempt. *Rationale: creates immediate focal hierarchy over dark art without neon clutter.*
2. **Flat Hairline Surfaces, Zero Card Drop Shadows:** Cards use `1px` `--border-hairline` with `--elevation-none`; shadows belong only on floating popovers/modals. *Rationale: avoids muddy dark-on-dark blur shadows and keeps WebView2 GPU compositing cheap.*
3. **Scrimmed Art Only (Max 3 Planes on Hero, 2 Elsewhere):** Every art surface layers a dark scrim beneath text; non-hero pages stay strictly `--surface-canvas` → `--surface-card`. *Rationale: hero art needs a scrim, which costs one elevation layer of contrast.*
4. **Zero-Literal Token Discipline:** `grep -rE "#[0-9a-fA-F]{3,8}|rgba?\(" apps/desktop/src --include=*.tsx` must return empty. *Rationale: guarantees launcher and in-game HUD token parity from one SSOT.*
5. **Contrast & Control Legibility Floor:** Body text `≥ 4.5:1`, large text and `--border-control` `≥ 3.0:1`, visible `2px` `--border-focus` ring. *Rationale: prevents inputs and inactive toggles from disappearing on obsidian surfaces.*
6. **Mono Tabular Telemetry:** Every dynamic metric uses `JetBrains Mono` + `tabular-nums`. *Rationale: prevents horizontal digit jitter during live updates.*
7. **WebView2 60fps Motion Budget:** Animate `transform`/`opacity` only, no animated `backdrop-filter`, route transitions `≤ 180ms`, honor `prefers-reduced-motion` and in-app Reduce Animations. *Rationale: prevents integrated-GPU frame drops in Chromium/WebView2.*
8. **Dual-Viewport No-Overflow Guarantee:** Every screen renders at `1200×740` and `1024×640` with zero horizontal scroll and zero clipped primary actions. *Rationale: `1024×640` is the declared Tauri minimum window size.*
