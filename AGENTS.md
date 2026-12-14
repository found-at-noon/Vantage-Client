# AGENTS.md — Vantage Client Engineering & Design Rules

Read `docs/design-system.md` and `docs/architecture.md` before making structural or UI changes.

## 1. Crate Boundaries & Rust Hygiene
- **Strict Acyclic DAG:** Dependencies flow strictly downward:
  - **L0:** `vantage-core` (zero workspace deps, zero network/DB deps)
  - **L1:** `vantage-store`, `vantage-auth`, `vantage-downloader`, `vantage-diagnostics`, `vantage-snapshots`, `vantage-ipc` (depend only on `vantage-core`)
  - **L2:** `vantage-versions` (`core`, `downloader`), `vantage-java` (`core`, `downloader`), `vantage-loaders` (`core`, `downloader`, `versions`, `java`), `vantage-bundles` (`core`, `downloader`, `loaders`, `snapshots`)
  - **L3:** `vantage-hud-core` (`core`, `ipc`), `vantage-launch` (`core`, `downloader`, `versions`, `java`), `vantage-desktop` (orchestrates L0–L2 + `ipc`)
- **Keep `vantage-desktop` thin:** `apps/desktop/src-tauri` is strictly a Tauri v2 host, `tauri-specta` command router, and JVM process orchestrator. All reusable domain logic belongs in `crates/*`.
- **Keep `vantage-hud-core` lean:** NEVER add `tokio`, `reqwest`, `rusqlite`, `tauri`, or `tauri-specta` to `vantage-hud-core` (directly or transitively). It is loaded into Minecraft's JVM process via JNI and must support OpenGL 2.1 fallback (1.8.9 / 1.12.2) and OpenGL 3.3+ core (1.17+).
- **Error boundaries (`thiserror` vs `anyhow`):**
  - Workspace lints deny `unwrap_used` and `expect_used`.
  - Every `crates/*` library returns typed `#[derive(thiserror::Error)]` errors (never `anyhow::Error` in public APIs).
  - `anyhow::Result` is permitted only in `xtask` and `vantage-desktop` top-level bootstrap.
  - Every `#[tauri::command]` converts domain errors into `vantage_core::UiError` with redacted messages.
- **`unsafe` policy:** Denied workspace-wide. The only two permitted exceptions:
  - Macro-generated Tauri FFI glue in `apps/desktop/src-tauri/src/lib.rs` (crate-level `#![allow(unsafe_code)]` with a comment).
  - Hand-written JNI/OpenGL FFI inside `crates/vantage-hud-core`, with a mandatory `// SAFETY:` comment on every `unsafe` block.

## 2. Token & Type-Sync Invariants
- **Single Source of Truth:** Never hardcode hex colors, RGBA floats, radii, shadows, or font sizes in React components or Rust HUD draw calls. Edit `shared/design-tokens/design-tokens.json` and run `cargo xtask tokens`.
- **Never hand-edit generated files:**
  - `apps/desktop/src/styles/tokens.generated.css`
  - `crates/vantage-hud-core/src/tokens.generated.rs`
  - `apps/desktop/src/lib/bindings.generated.ts`
- **Typed IPC only:** Never call raw Tauri `invoke("...")` from React. Register every command and event through `tauri-specta`, regenerate via `cargo xtask bindings`, and import from `src/lib/bindings.generated.ts`.

## 3. UI & Visual Guardrails ("Cinematic Surface", v2)
- **Single Loud Accent + Brand Exception:** `--accent-default` (`#2E56FF`) is the sole saturated accent for primary CTAs, active nav/tab underlines, active toggles, and meters. Only Modrinth (`--provider-modrinth`), CurseForge (`--provider-curseforge`), and semantic state pills (`ready`/`warn`/`error`/`legacy`) are exempt.
- **Flat Hairline Surfaces:** Cards and stat tiles use `1px` `--border-hairline` with `--elevation-none`. Shadows (`--elevation-popover`, `--elevation-modal`) are allowed only on floating overlays.
- **Scrimmed Art Only:** Hero art and 16:9 catalogue cards must layer dark scrim tokens (`--hero-scrim-*` / `--hero-card-scrim`) beneath foreground text. Non-hero pages stay strictly 2 planes (`--surface-canvas` → `--surface-card`).
- **Zero-Literal Token Discipline:** No `#hex` or `rgba(` literals in `apps/desktop/src/**/*.tsx` (`grep -rE "#[0-9a-fA-F]{3,8}|rgba?\(" apps/desktop/src --include=*.tsx` must be empty). Every visual property resolves through `tokens.generated.css`.
- **Contrast & Focus Floor:** Body text `≥ 4.5:1`, large text and interactive control borders (`--border-control`) `≥ 3.0:1`, visible `2px` `--border-focus` keyboard ring on every focusable control.
- **Mono Tabular Telemetry:** All dynamic numbers (FPS, 1% lows, ping, MB/s, %, RAM, versions, share codes, timestamps) use `--font-family-mono` + `tabular-nums`.
- **WebView2 60fps Motion Budget:** Animate `transform`/`opacity` only; zero animated `backdrop-filter`; nav transitions `≤ 180ms`; honor `prefers-reduced-motion` and the in-app Reduce Animations toggle.
- **Dual-Viewport No-Overflow:** Every screen must render cleanly at `1200×827` and `1024×640` with zero horizontal scroll and zero clipped primary CTAs.
- **Desktop ↔ In-Game Parity:** Desktop HUD Studio and the in-game `Right Shift` overlay share `design-tokens.json`, `8px` snap grid, 9-point anchors, and live sync over `vantage-ipc`.

## 4. Security, Privacy & Open-Source Invariants
- **Zero Telemetry:** Never add analytics, background crash auto-upload, tracking IDs, or silent phone-home requests. Network traffic occurs solely on explicit user actions (OAuth, Mojang/Adoptium/Modrinth fetches, manual `mclo.gs` upload, manual update checks).
- **Credential Safety:** Store Microsoft/Xbox/Minecraft OAuth tokens strictly in the OS keyring via `vantage-auth`. Never write plaintext credentials to disk or log streams.
- **Mandatory Redaction:** Pass exported logs, Crash Doctor reports, and `UiError` messages through `vantage_core::redact()` to scrub tokens, usernames/home paths, and local IPs.
- **Copyright Compliance:** Never commit Mojang binaries, JREs, or mod JARs to git, and never bundle JARs inside `.vantage` manifests (store Modrinth/CurseForge IDs + hashes only).
- **IPC Authentication:** Local HUD Unix sockets / Windows named pipes in `vantage-ipc` must validate the per-launch random nonce before accepting commands.

## 5. Pre-PR Verification Checklist
1. `cargo xtask verify-codegen`
2. `cargo xtask check-deps`
3. `cargo clippy --workspace --all-targets -- -D warnings`
4. `cargo test --workspace`
5. `pnpm typecheck` (once `apps/desktop` frontend is initialized)
