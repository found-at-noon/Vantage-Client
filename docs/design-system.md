# Vantage Client — Design System ("Obsidian Optics")

## 1. Brand Identity
- **Aesthetic:** Precision optics meets desktop craft (Leica/Braun + Linear/Raycast). Zero gamer RGB tropes.
- **Color Budget:** 90% obsidian/slate neutrals, 8% atmospheric depth & frosted glass, 2% Vantage Cobalt (`#4C8DFF`) + Optic Teal (`#2DD4BF`) for live telemetry/alignment guides.
- **Wordmark:** `Vantage` in Geist SemiBold (`-0.03em` tracking, sentence case) paired with quiet monospace `OSS` / version tags.
- **Aperture V Emblem (24×24 SVG):**
  ```svg
  <svg width="24" height="24" viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg">
    <path d="M3.5 5H7.2L12 16.4L16.8 5H20.5L13.6 20.5H10.4L3.5 5Z" fill="currentColor"/>
    <path d="M12 4.5L14 6.5L12 8.5L10 6.5L12 4.5Z" fill="#4C8DFF"/>
  </svg>
  ```

## 2. Canonical Tokens
All exact hex/RGBA values, spacing, typography, radii, shadows, and motion curves live in `shared/design-tokens/design-tokens.json` and compile via `cargo xtask tokens` to:
- `apps/desktop/src/styles/tokens.generated.css`
- `crates/vantage-hud-core/src/tokens.generated.rs`

### Key Surfaces & Accents
- Canvas `#0A0C10` · Rail `#0D1016` · Surface `#12161F` · Elevated `#171C28` · Hover `#1C2230` · Active `#22293A` · Inset `#080A0E`
- Glass: Launcher `rgba(13,16,22,0.78)` · In-Game Modal `rgba(10,12,17,0.84)` · HUD Widget `rgba(10,12,16,0.56)`
- Hairlines: Subtle `rgba(255,255,255,0.06)` · Default `rgba(255,255,255,0.10)` · Strong `rgba(255,255,255,0.18)` · Focus `rgba(76,141,255,0.65)`
- Accents: Primary `#4C8DFF` (hover `#649EFF`, press `#3B7BE8`) · Secondary `#2DD4BF`
- Semantics: Ready `#4ADE80` · Active `#7FB0FF` · Warn `#FBBF24` · Error `#F87171` · Legacy MC Tag `#C4B5FD`

### Typography (Bundled Offline)
- UI/Display: `Geist` (`cv02`, `cv03`, `cv04`, `cv11`)
- Monospace: `JetBrains Mono` (`tabular-nums` mandatory for all live numbers, FPS, RAM, versions, logs)
- Scale: Hero `28/34`, Title `20/28`, Section `14/20`, Body `13/20`, Control `13/16`, Caption `12/16`, Micro `11/14 (+0.05em)`, Mono `12/18`.

## 3. Application Shell & Layout Dimensions
- **Window:** Default `1200×740px`, minimum `1024×640px`, frameless `44px` drag-region top bar.
- **Navigation:** Fixed `68px` left icon rail (`Home`, `Versions`, `HUD & Mods`, `Console`, spacer, `GitHub`, `Settings`) + `44px` translucent top context bar (breadcrumb, live task pill, account switcher pill, window controls).
- **Home:** `280px` dark-scrimmed hero banner, `44px` split Launch CTA + Preflight Ready pill, conditional Crash Doctor / Performance card (hidden when healthy), recent profiles row, quick-join server strip.
- **Versions & Profiles:** Era filter pills (`All`, `Modern 1.20+`, `Classic 1.13–1.19`, `Legacy PvP 1.7–1.12.2`, `Snapshots`), main version list with Java era & HUD support badges, `360px` right inspector (`Overview`, `Mods`, `History`).
- **HUD Studio & In-Game (`Right Shift`):**
  - Desktop: 16:9 interactive Magnetic HUD Canvas (`8px` snap grid, Optic Teal guides, 9-point anchor matrix, scene switcher) + `340px` right inspector (`Modules`, `Style`, `Auto`).
  - In-Game: Centered `860×560px` frosted-glass modal (`[Mods] [Edit HUD] [Profiles] [Performance]`) collapsing to a compact bottom floating bar during live HUD drag editing.
- **Console Logs:** Virtualized monospace terminal (`--bg-inset`), level filter pills, pinned Crash Doctor card, `[ Copy Redacted Log ]` & `[ Upload mclo.gs ]`.
- **Settings:** `200px` sticky vertical sub-nav + single-column form strictly capped at `max-width: 680px`.

## 4. Non-Negotiable Anti-Ugly Guardrails
1. Max 2 visual elevation layers (`--bg-canvas` → `--bg-surface`, or `--bg-surface` → `--bg-inset`).
2. Strict 90/8/2 color budget—one Cobalt primary CTA per screen, zero glowing cards.
3. Strict 8-step type scale, `tabular-nums` on every counter, max 2 weights per card.
4. Strict `680px` max form width; progressive disclosure for advanced JVM flags.
5. Single `design-tokens.json` driving both desktop CSS and in-game Rust OpenGL/NanoVG UI.
