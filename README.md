# Vantage Client

A fast, open-source Minecraft launcher **and** in-game client/HUD for every version from
1.7.10 to current releases. Built in Rust with a Tauri v2 + React desktop launcher and a
native OpenGL HUD renderer that runs inside Minecraft.

[![License: MIT](https://img.shields.io/badge/license-MIT-4C8DFF.svg)](LICENSE)

> **Status:** Milestone 2 — workspace, token pipeline, typed IPC, and the full desktop
> launcher UI (Home, Versions, HUD Studio, Console, Settings, Accounts).

---

## Why it exists

Most launchers stop at "download and launch". Vantage ships the things every client should
have by default:

| Feature | What it does |
| :--- | :--- |
| **Crash Doctor** | Turns JVM stack traces into a plain-English cause plus a one-click fix. |
| **Preflight Guard** | Isolates Temurin 8/17/21 per era and validates loader, mods and JVM flags before launch. |
| **Time-Machine snapshots** | Instant, content-addressed rollback before mod updates, loader changes or HUD edits. |
| **Vantage Bundles** | Share a whole profile as a `VNT-XXXX` code or `.vantage` manifest — manifests only, never JARs. |
| **Magnetic HUD Studio** | 8px snap grid, 9-point responsive anchors, live sync to the in-game `Right Shift` overlay. |
| **Contextual auto-profiles** | HUD presets switch themselves from server address or game version. |
| **Safe log export** | One-click redaction of usernames, home paths and tokens before sharing a log. |

## Non-negotiables

- **Zero telemetry.** No analytics, no crash auto-upload, no background pings.
- **Credentials stay in the OS keyring.** Never plaintext on disk, never in logs.
- **MIT licensed.** Every line is open source and reproducible.

## Quick start

Prerequisites: Rust **1.85+**, Node **20+**, pnpm **10**, and WebView2 (preinstalled on
Windows 11).

```bash
pnpm install
cargo xtask tokens        # generate CSS + Rust tokens from design-tokens.json
pnpm dev                  # Tauri dev window (spawns Vite on 127.0.0.1:1420)
```

Browser preview (no Rust window, fixtures only). It builds `dist` and serves it on
`4173`, so it can run while the Tauri dev server owns Vite:

```bash
pnpm preview:ui
```

## Verification

```bash
cargo xtask verify-codegen        # token freshness + acyclic DAG invariants
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
pnpm --filter @vantage/desktop typecheck
pnpm --filter @vantage/desktop build
```

## Repository map

| Path | Owns |
| :--- | :--- |
| `crates/vantage-core` | Shared domain types, eras, anchors, redaction. |
| `crates/vantage-{auth,downloader,diagnostics,snapshots,ipc}` | Leaf services (L1). |
| `crates/vantage-{versions,java,loaders,bundles}` | Domain engines (L2). |
| `crates/vantage-hud-core` | Native in-game HUD renderer (`cdylib`), OpenGL 2.1 / 3.3+. |
| `apps/desktop/src-tauri` | Thin Tauri v2 host + typed `tauri-specta` commands. |
| `apps/desktop/src` | React 19 UI, Obsidian Optics design system. |
| `shared/design-tokens` | Single source of truth for every visual token. |
| `xtask` | Pure-Rust codegen and invariant checks. |
| `docs` | Design system, architecture, ADRs. |

## Documentation

- [`AGENTS.md`](AGENTS.md) — binding engineering, design and security rules.
- [`docs/design-system.md`](docs/design-system.md) — Obsidian Optics.
- [`docs/architecture.md`](docs/architecture.md) — crate DAG, IPC surface, launch flow.
- [`apps/desktop/README.md`](apps/desktop/README.md) — UI map and codegen workflow.

## Roadmap

- **M1 — Workspace + token pipeline** ✅
- **M2 — Desktop launcher UI + typed IPC** ✅
- **M3 — Real vanilla launch** ✅ *(Piston Meta, SHA-1 downloads, Temurin provisioning, JVM spawn, live logs, Crash Doctor exit diagnosis)*
  - Next: Microsoft device-code auth, mod loaders, Time-Machine snapshots, bundles.
- **M4 — In-game HUD bridge (JNI), live HUD sync, auto-profiles**

## License

MIT — see [LICENSE](LICENSE).
