# Vantage Client

![CI](https://github.com/found-at-noon/vantage-client/actions/workflows/ci.yml/badge.svg)
![License: MIT](https://img.shields.io/badge/license-MIT-2E56FF?style=flat-square)
![Stage: Alpha](https://img.shields.io/badge/stage-alpha-FBBF24?style=flat-square)
![Version](https://img.shields.io/badge/version-0.1.0-2E56FF?style=flat-square)

**A free, open-source Minecraft launcher that launches any version, sets up Java and Fabric
for you, and tells you in plain English why your game crashed — without tracking anything.**

- **Any version** — 1.7.10 to current releases, with the right Java runtime downloaded and managed for you
- **Fabric in a click** — installs Fabric and a tested set of performance mods for you
- **Crash Doctor** — reads the error log and explains what went wrong, instead of "game crashed"
- **No account needed to start** — offline accounts work today; Microsoft device-code sign-in also works and is live-verified
- **Zero tracking** — no analytics, no pings, no account data leaving your PC

Built with a Rust core and a Tauri v2 + React desktop UI ("Cinematic Surface").
**Alpha:** vanilla **1.8.9** and Fabric **1.21.4** install and launch
end to end today, and supported Fabric versions get **Vulkan via VulkanMod** by default.
Fabric profiles can also switch to a one-click **Sodium performance preset**, and
1.8.9 has a separate **Ornithe + Argentum** FPS profile. Modern **Forge and NeoForge**
install through their official installers. Home reports the last session's measured FPS,
1% low and peak from a local agent. The Versions catalogue comes from Mojang's
Piston Meta manifest. Microsoft device-code sign-in is live-verified; the in-game HUD is partial
(FPS widget via OpenGL + Right Shift on OpenGL launches; VulkanMod pending).
Time-Machine snapshots cover profile, HUD, instance configs and mods. Bundles are file-based:
the `VNT-XXXX` code identifies a `.vantage` manifest, which you share as a file.

Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.

---

## What actually works today

<!-- FEATURE_STATUS:START -->
| Status | Feature | What actually works today |
| :--- | :--- | :--- |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Cinematic Surface UI** | Frameless top-center navigation, era-keyed hero backdrop, token schema v2, 1200x827 and 1024x640 layouts. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Contextual auto-profiles** | HUD Studio Auto-Profiles tab persists ordered rules in SQLite and validates them locally. Triggers: server host glob, Minecraft version max, loader, or default fallback. Actions apply built-in HUD preset layouts (Minimal PvP, Survival Focus, Tech Grid, Clean). Version/loader/default rules run before launch; server rules watch Vantage's game log stream for Connecting to <host> and apply matching presets live over the authenticated HUD pipe (or file fallback), updating the editor and emitting a local notification when the layout changes. First matching rule wins; rules can be added, reordered, toggled and removed. Active-profile switching is not included. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Fabric loader installs** | Fabric Meta resolution, version-JSON merge and Maven libraries with sidecar checksums. 1.21.4 verified. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Last-session performance stats** | A local Java agent instruments LWJGL 2/3 buffer swaps and Vulkan present hooks, writing average FPS, 1% low, peak FPS, frames and sampled time next to the instance. The launcher stores every summary in SQLite with full history (no 20-row prune) and shows the latest values on Home; nothing leaves the machine. Sessions with no rendered frames record nothing, and force-killed sessions keep the last 5-second checkpoint. Verified on 1.8.9 and 1.21.4. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Live console and safe log export** | Streams stdout/stderr, replays the current session, redacts paths, usernames and tokens by default. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Local profiles and accounts** | SQLite profiles and offline accounts in %APPDATA%\Vantage. No account required to launch. Versions & Profiles lists profiles in separate Vantage profiles and My profiles tabs with active selection and per-version profile chips. The ready-made Performance 1.21.11 Fabric profile automatically installs the Sodium + Polydium Vulkan stack on launch; older 1.21.4 SMP rows upgrade and rename in place. Ready-made Vantage profiles cannot be deleted; Uninstall removes their instance files and snapshots while keeping the profile and its tracked playtime so it can be launched and reinstalled later. Custom profiles use confirmed deletion. Both actions are blocked while a session runs. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Microsoft sign-in** | Device-code OAuth with the approved public client ID, Xbox Live/XSTS/Minecraft authentication chain, entitlement/profile lookup and keyring-only refresh-token storage are implemented and live-verified. AccountsMenu surfaces the code and polls until approval; online launches use the refreshed Minecraft access token as an msa account while offline accounts keep working. Signed-in Microsoft accounts show their Minecraft skin face (fetched from Mojang's session server and cached locally) beside the account name. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Multiplayer server playtime** | The frame agent follows the instance logs/latest.log for connection lines like Connecting to <host>, <port> and world-stop lines, accumulating active frame-sampled seconds per server in session.json. Chat lines are ignored, old log bytes are skipped at startup, and the active interval is included in the 5-second checkpoints and shutdown report. The launcher validates and lowercases host names, stores server_playtime rows in SQLite, and Stats shows total tracked multiplayer playtime, the 3 most recently played servers first, and an accessible animated See more control below for older servers with per-server session counts, last-played dates and playtime bars. Online time starts at connection and stops when the world stops or the game exits; in-game menus count while frames render and stalls over 1 second are excluded. Only Vantage launches are included; no historical or server-side multiplayer stats are fetched. Uninstall keeps tracked playtime; deleting a custom profile removes it. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Ornithe + Argentum (1.8.9)** | Separate Ornithe Gen 2 1.8.9 profile with OSL, Argentum and Pylon (LWJGL 3), running on Temurin 25. Jars are SHA-1 verified; Argentum is All Rights Reserved and downloaded on demand. Verified on 1.8.9. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Per-profile memory allocation** | RAM is persisted in SQLite and applied to the JVM -Xmx flag on launch. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Performance presets (Sodium and Polydium Vulkan)** | Fabric 1.16.5+ Sodium preset (Sodium, Lithium, FerriteCore, Krypton, Fabric API) and 1.21.11+ Sodium + Polydium Vulkan preset (Sodium, Lithium, FerriteCore, Polydium, C2ME, ModernFix, Fabric Language Kotlin, tuned Polydium/Sodium configs, performance-friendly options.txt defaults, Vantage Config instead of OneConfig/PolyCompose) on Temurin 25 with G1 tuning, AlwaysPreTouch, string deduplication and a 512 MB code cache. Standard 1.8.9 runs on Temurin 8 with matching G1 tuning, and 1.8.9 profiles can reapply a Max FPS options.txt preset (render distance 8, VBOs, fast graphics, no clouds or entity shadows) plus tuned Argentum biome blending while preserving keybinds and custom keys. Modern options defaults use simulation distance 8, fast clouds, 0.75 entity distance, 260 FPS cap and VSync off; Polydium's NVIDIA buffer storage enables automatically on NVIDIA systems. Jars are SHA-1 verified and tracked in mods/.vantage-preset.json; VulkanMod and the managed presets disable each other. Verified on 1.21.4 and 1.21.11. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Piston Meta version catalogue** | Release and snapshot list from Mojang's manifest with installed detection, pin state and an offline fallback. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Playtime statistics** | A Stats screen aggregates the full local session history into lifetime frame-sampled active playtime, session count, average and longest session, tracked-since date, most-played profile, per-profile playtime with share meters (top 3 first with an inline fading See more control), a 30-day activity chart and recent sessions (3 latest first with an inline See more control that fades older sessions into view). The metric is explicitly labeled active frame-sampled time: menus and AFK count while frames render, stalls over 1 second are excluded, and only Vantage launches are included. Uninstall keeps tracked playtime. An explicit manual Scan local worlds button reads local singleplayer saves/*/stats/*.json from Vantage instances and .minecraft for saved account UUIDs, labeled as a separate local-world estimate that can include other launchers but excludes multiplayer. Zero telemetry. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Time-Machine snapshots** | SQLite snapshots of profile settings, HUD layout, instance config/options text files (512 KiB per file, 4 MiB total; binary files skipped) and mod jars in a content-addressed SHA-1 blob table, with rollback and 20-snapshot retention. Restore rewrites configs, restores or re-enables snapshot jars, and moves newer jars to mods-disabled. Restore round-trip is covered by tests. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Vanilla launch pipeline** | Piston Meta, SHA-1 assets, Temurin 8, JVM spawn and live logs. Verified on 1.8.9. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Vulkan renderer (VulkanMod)** | Auto installs and SHA-1 verifies VulkanMod for Fabric/Quilt 1.18.2+ when a Vulkan loader exists; 1.8.9 and 1.12.2 stay OpenGL. Verified on 1.21.4. |
| ![partial](https://img.shields.io/badge/partial-FBBF24?style=flat-square) | **Crash Doctor** | Signatures and exit-code diagnosis are real. Repairs run on the crashed profile and snapshot first: heap OOM raises allocated RAM, mixin conflicts move a chosen mod to mods-disabled. Missing-dependency, Java and driver signatures stay guidance-only; missing-dependency guidance now points to Preflight's mod metadata scan and covers Fabric/Forge/NeoForge resolution errors. |
| ![partial](https://img.shields.io/badge/partial-FBBF24?style=flat-square) | **Forge and NeoForge installs** | Official installer pipeline: SHA-1 verified installer, local version merge and launch. Verified on 1.21.4 with NeoForge 21.4.161 and Forge 54.1.22. NeoForge starts at 1.20.2; Forge is now enabled for legacy versions too and runs its installer on the era-matched Java runtime (Temurin 8 for 1.7-1.12 legacy), while Preflight allows legacy Forge profiles. Legacy Forge install/launch awaits live verification. |
| ![partial](https://img.shields.io/badge/partial-FBBF24?style=flat-square) | **HUD Studio (desktop)** | 8px snap grid, 9-point anchors, local layout persistence, live authenticated named-pipe IPC sync to a running game (with hud-layout.json fallback), manual HUD preset chips and FPS/keystrokes/CPS live widgets are wired. The Auto-Profiles tab edits persisted ordered rules and applies the same presets. Fabric profiles read live coordinates, armor points/durability and entity reach through a reflection adapter over Fabric intermediary classes; Forge and NeoForge profiles read the same fields via Mojang official runtime names. Those three widgets are labeled Fabric/Forge live and stay hidden/preview-only on loaders without an adapter (Ornithe's hashed Calamus names remain pending). |
| ![partial](https://img.shields.io/badge/partial-FBBF24?style=flat-square) | **In-game HUD (Right Shift)** | vantage-hud-core draws enabled FPS, keystrokes, CPS, coordinates, armor and reach widgets from the saved layout via an OpenGL 2.1 legacy path, an OpenGL 3.2+ core shader/VAO path with full GL state restore, and a click-through Win32 layered-window overlay for Vulkan renderers, using token colors, rounded hairline cards and a 5x7 bitmap font. The frame agent injects into LWJGL 2 Display.update, LWJGL 3 GLFW.glfwSwapBuffers, VulkanMod Renderer.endFrame and Polydium FramePath.frameSubmitted; Right Shift toggles visibility. Keystrokes and CPS use real inputs captured from LWJGL input calls on OpenGL paths and Win32 polling on Vulkan paths. A reflection adapter feeds live coordinates, armor points/durability and entity reach on Fabric (intermediary names) plus Forge/NeoForge (Mojang official names); other loaders keep those hidden/preview-only until adapters exist. Live layout sync uses a per-launch random-nonce authenticated named pipe with HUD Studio, falling back to hud-layout.json when offline. Verified on vanilla 1.8.9 and 1.21.4, Fabric 1.21.4 OpenGL, NeoForge 21.4.161, and live HUD rendering on Polydium 1.4.44 (1.21.11) plus the VulkanMod overlay path. |
| ![partial](https://img.shields.io/badge/partial-FBBF24?style=flat-square) | **Preflight Guard** | Era-aware Java mapping, runtime/heap checks and instance mod conflict validation are real: duplicate mod families, OptiFine + Sodium/Embeddium/Rubidium, VulkanMod + Polydium, mods on vanilla profiles, unsupported loaders and NeoForge version gates block launch. Mod JAR metadata is scanned for Fabric/Quilt JSON, Forge/NeoForge TOML and legacy mcmod.info: nested Fabric API modules are recognized as providers, missing required dependencies and duplicate mod IDs are reported, and declared breaks are checked with version constraints. Required dependency version-range incompatibility is not yet solved automatically, and no dependency jars are downloaded automatically. |
| ![partial](https://img.shields.io/badge/partial-FBBF24?style=flat-square) | **Vantage Bundles (VNT-XXXX)** | Exports and imports .vantage JSON with profile, HUD layout and mod hashes, never JARs. The VNT-XXXX code identifies the file; there is no server-side code lookup. Imported mods re-download on first launch. |
<!-- FEATURE_STATUS:END -->

> The table above is generated from [`docs/feature-status.json`](docs/feature-status.json)
> and verified against the code by `pnpm readme:check` in CI. It cannot claim a shipped
> feature whose files or typed IPC bindings are missing.

## Why Vantage

The design goals are deliberately narrow:

- **Open by default.** MIT licensed, no telemetry, no analytics, no background pings.
- **Local first.** Profiles, accounts and settings live in SQLite under `%APPDATA%\\Vantage`.
  No account is required to launch.
- **Failures are explainable.** Crash Doctor turns JVM output into a plain-English cause.
  (Detection and the heap/mod repairs are real; other signatures are guidance-only.)
- **One visual system.** The launcher and the future in-game overlay share
  [`shared/design-tokens/design-tokens.json`](shared/design-tokens/design-tokens.json).

## Quick start

Prerequisites: Rust **1.85+**, Node **20+**, pnpm **10**, a JDK **17+** (builds the local FPS
agent), WebView2 (preinstalled on Windows 11). Verified on Windows; Linux and macOS are untested.

```bash
pnpm install
cargo xtask tokens        # generate CSS + Rust tokens from design-tokens.json
pnpm dev                  # Tauri window (Vite on 127.0.0.1:1420)
```

Browser-only preview (fixtures, no Rust window), served from `dist` on port `4173`:

```bash
pnpm preview:ui
```

## Verified end to end

The launch path was exercised against real Mojang metadata and assets:

- `1.8.9` install: 766 files, 767 asset objects, every artifact SHA-1 verified.
- `1.21.4 + Fabric` install: 4,127 assets, Temurin 21, Fabric loader 0.20.1.
- Launch from the desktop UI: Temurin 8 spawned, `Minecraft 1.8.9` reached the title screen,
  and live logs streamed into Console.
- Fabric launch: `net.fabricmc.loader.impl.launch.knot.KnotClient` started, Mixin and LWJGL
  3.3.3 initialized, and the 1.21.4 client reached its resource/sound startup.
- Forge `54.1.22` and NeoForge `21.4.161` on 1.21.4: official installers produced runnable
  profiles and both clients reached `Setting user` / `Sound engine started`.
- Session stats: the local agent recorded and Home displayed a 1.8.9 session (LWJGL 2
  `Display.update`) and a 1.21.4 session (LWJGL 3 `GLFW.glfwSwapBuffers`) with average,
  1% low, peak and frame count.

## Verification

```bash
cargo xtask verify-codegen        # token freshness + acyclic crate DAG
cargo xtask check-deps
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
pnpm --filter @vantage/desktop typecheck
pnpm --filter @vantage/desktop build
pnpm readme:check                 # feature table matches the code
```

## Troubleshooting

### Black window when RTSS is running

Some RivaTuner Statistics Server (RTSS) versions inject `RTSSHooks64.dll` into
Microsoft Edge WebView2 (`msedgewebview2.exe`) and crash it on startup, leaving Vantage's
window black. Vantage detects this before creating the window and offers to add the
WebView2 exclusion to RTSS (Windows asks for administrator permission, and your in-game
FPS overlay keeps working). To do it manually, exit RTSS and create
`Profiles\msedgewebview2.exe.cfg` and `ProfileTemplates\msedgewebview2.exe.cfg` in the
RTSS folder with:

```ini
[Hooking]
EnableHooking = 0
```

## Project layout

| Path | Owns |
| :--- | :--- |
| `crates/vantage-core` | Domain types, eras, anchors, redaction. |
| `crates/vantage-store` | SQLite profiles, accounts and settings. |
| `crates/vantage-playtime` | Playtime aggregation and explicit local-world stat scan. |
| `crates/vantage-downloader` | HTTP, SHA-1/SHA-256 verification, retries. |
| `crates/vantage-versions` | Piston Meta, rules, classpath and argv. |
| `crates/vantage-java` | Isolated Adoptium Temurin runtimes. |
| `crates/vantage-loaders` | Fabric/Ornithe profiles and official Forge/NeoForge installers. |
| `crates/vantage-mods` | Verified jars, VulkanMod, Sodium and Argentum presets. |
| `crates/vantage-launch` | Install, native extraction, launch plans, session stats wiring. |
| `crates/vantage-diagnostics` | Crash Doctor signatures, repair kinds and exit diagnosis. |
| `crates/vantage-snapshots` / `vantage-bundles` | Time-Machine snapshots and `.vantage` exchange. |
| `crates/vantage-auth` / `vantage-ipc` | OAuth/keyring contracts; HUD bridge contract. |
| `crates/vantage-hud-core` | JNI/OpenGL + Vulkan-overlay in-game HUD renderer and generated tokens. |
| `apps/desktop/src-tauri` | Thin Tauri v2 host and typed `tauri-specta` commands. |
| `apps/desktop/src` | React 19 UI, Cinematic Surface design system. |
| `tools/vantage-agent` | Local LWJGL frame sampler (built by `cargo xtask agent`). |
| `tools/vantage-config` | Vantage Config Fabric compatibility mod for Polydium (built by `cargo xtask config`). |
| `shared/design-tokens` | Single source of truth for every visual token. |
| `xtask` | Pure-Rust codegen, invariant checks and the agent/config builds. |
| `docs` | Design system, architecture, direction and feature status. |

## Documentation

- [`AGENTS.md`](AGENTS.md) — engineering, design and security rules.
- [`docs/design-system.md`](docs/design-system.md) — Cinematic Surface tokens and guardrails.
- [`docs/architecture.md`](docs/architecture.md) — crate DAG, IPC surface, launch flow.
- [`docs/design-direction.md`](docs/design-direction.md) — Gate 1 direction and trade-offs.
- [`apps/desktop/README.md`](apps/desktop/README.md) — UI map and codegen workflow.

## Roadmap

- **M1 — Workspace + token pipeline** ✅
- **M2 — Desktop UI + typed IPC** ✅
- **M3 — Real vanilla launch (1.8.9)** ✅
- **M4 — Fabric loader support + Vulkan renderer** ✅ *(VulkanMod auto-selected on supported Fabric versions)*
- **M5 — Sodium performance preset** ✅ *(Fabric 1.16.5+; OpenGL only)*
- **M6 — Ornithe + Argentum profile (1.8.9)** ✅ *(Temurin 25, Pylon + OSL + Argentum)*
- **M7 — Forge/NeoForge installs** ✅ *(modern versions through official installers; 1.21.4 verified)*
- **M8 — Microsoft auth** ✅ *(device-code flow, Xbox/XSTS/Minecraft chain, keyring storage and live sign-in verified)*
- **M9 — Time-Machine snapshots** ✅ *(profile, HUD, instance configs and mods with blob restore)*
- **M10 — Vantage Bundles** ✅ *(partial: `.vantage` file sharing; code is a content ID, not a server lookup)*
- **M11 — In-game HUD (JNI) + Right Shift overlay + auto-profiles** 🟡 *(FPS widget + Right Shift on OpenGL launches across loaders; VulkanMod, other widgets and auto-profiles pending)*

**Alpha → Beta** requires: cross-machine bundle sharing, the remaining Crash Doctor repairs,
and an in-game HUD that matches HUD Studio (beyond the current FPS widget). Until then:
alpha.

## License

MIT — see [`LICENSE`](LICENSE).

Minecraft imagery, if added later, is **not** MIT licensed and must ship with its own notice and
the Minecraft Usage Guidelines disclaimer. No Mojang assets are included in this repository.
