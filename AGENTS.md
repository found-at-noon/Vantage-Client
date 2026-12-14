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

## 3. UI & Visual Guardrails ("Obsidian Optics")
- **90 / 8 / 2 Color Budget:** 90% obsidian/slate neutrals (`--bg-canvas` through `--bg-surface-active`), 8% subtle depth/glass, 2% Vantage Cobalt (`--accent-primary: #4C8DFF`). Reserve Cobalt strictly for one primary CTA per screen, active nav indicator, active toggle tracks, and focus rings. Zero gamer neon, rainbow sliders, or glowing card borders.
- **Max 2 Elevation Layers:** Never nest bordered cards inside bordered panels inside bordered tabs. Use `1px` `--border-subtle` hairlines and `16px–20px` internal card padding.
- **Typography & Tabular Numerals:** Use only the 8 defined `--type-*` scale tokens (`Geist` for UI, `JetBrains Mono` for versions/logs/metrics). Every dynamic number (FPS, ping, MB/s, %, RAM, timestamps) MUST use `JetBrains Mono` + `tabular-nums`. Max 2 font weights per card.
- **Form Discipline:** Cap Settings forms at `max-width: 680px` and side inspectors at `340px–360px`. Tuck power-user controls (raw JVM flags, custom endpoints) inside collapsed accordions.
- **Desktop ↔ In-Game Parity:** Desktop HUD Studio and the in-game `Right Shift` overlay share `design-tokens.json`, `8px` snap grid, 9-point responsive anchor coordinates, and live sync over `vantage-ipc`.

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
