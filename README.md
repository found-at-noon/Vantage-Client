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
- **Zero tracking** — no analytics, no background pings, no account data leaving your PC; network access happens only on explicit actions (install, launch, catalogue refresh, sign-in, opening a Microsoft account skin, or applying a skin/cape change)

Built with a Rust core and a Tauri v2 + React desktop UI ("Cinematic Surface").
**Alpha:** vanilla **1.8.9** and Fabric **1.21.4** install and launch
end to end today, and supported Fabric versions get **Vulkan via VulkanMod** by default.
Mods can be enabled/disabled individually from the Versions Mods tab (managed preset jars
follow their preset), and bundles include hashes for user-installed jars so another PC can
re-download and SHA-1 verify them from Modrinth.
Fabric profiles can also switch to a one-click **Sodium performance preset**, and
1.8.9 has a separate **Ornithe + Argentum** FPS profile. Modern **Forge and NeoForge**
install through their official installers; legacy Forge is enabled on era-matched Java and
live-verified on 1.12.2. Home reports the last session's measured FPS, 1% low,
peak and sampled time from a local agent, and Stats tracks lifetime playtime, per-profile
history and multiplayer server time plus a Performance Lab for labeled benchmark trials with
noise-aware setup comparisons, pre-run rollback snapshots and four naturally generated benchmark
scenes for 1.20.4, 1.21.4 and 1.21.11 that open directly in spectator mode with frozen ticks, a smooth cinematic camera orbit,
an in-game countdown + rolling FPS graph, and a fixed 10-second warm-up + 90-second timed window
with clean automatic exit (VSync, framerate cap, AFK limiting, focus pause and narrator
onboarding are disabled for trials). The Versions catalogue is offline-first (cached Piston
Meta manifest or bundled popular versions) and refreshes only when you press **Refresh catalogue**.
Microsoft device-code sign-in is live-verified. The in-game HUD supports FPS, keystrokes, CPS
and live coordinates/armor/reach on Fabric, Forge, NeoForge and Ornithe 1.8.9 across OpenGL
and Vulkan renderers (the Ornithe adapter live-bound in the real 1.8.9 client and is covered by
a JVM reflection self-test). Preflight reports missing and version-incompatible mod dependencies
and can resolve them from Modrinth after a rollback snapshot; Crash Doctor can raise RAM,
disable a conflicting mod, resolve missing mods or switch an OpenGL failure to Vulkan.
Time-Machine snapshots cover profile, HUD, instance configs and mods, but not singleplayer
worlds. Bundles are file-based: the `VNT-XXXX` code identifies a `.vantage` manifest shared as
a file, carrying managed mod coordinates plus SHA-1 hashes for user-installed jars.

Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.

---

## What actually works today

<!-- FEATURE_STATUS:START -->
| Status | Feature | What actually works today |
| :--- | :--- | :--- |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Cinematic Surface UI** | Frameless top-center navigation, era-keyed hero backdrop, token schema v2, 1200x827 and 1024x640 layouts. Playwright visual-regression snapshots cover all six screens at both required viewports with horizontal-overflow and clipped-primary-CTA assertions; Vitest covers fixture rules and component smoke rendering. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Contextual auto-profiles** | HUD Studio Auto-Profiles tab persists ordered rules in SQLite and validates them locally. Triggers: server host glob, Minecraft version max, loader, or default fallback. Actions apply built-in HUD preset layouts (Minimal PvP, Survival Focus, Tech Grid, Clean). Version/loader/default rules run before launch; server rules watch Vantage's game log stream for Connecting to <host> and apply matching presets live over the authenticated HUD pipe (or file fallback), updating the editor and emitting a local notification when the layout changes. First matching rule wins; rules can be added, reordered, toggled and removed. Active-profile switching is not included. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Crash Doctor** | Signatures and exit-code diagnosis are real. Repairs run on the crashed profile and snapshot first: heap OOM raises allocated RAM (6 GB, then +2 GB up to 16 GB), mixin conflicts move a chosen mod to mods-disabled, missing dependencies are resolved from Modrinth with SHA-1 verification, and an OpenGL context failure can switch a supported Fabric/Quilt profile to Vulkan. Wrong Java version and loader mismatch signatures remain guidance-only and never expose a fake button. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Fabric loader installs** | Fabric Meta resolution, version-JSON merge and Maven libraries with sidecar checksums. 1.21.4 verified. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Forge and NeoForge installs** | Official installer pipeline: SHA-1 verified installer, local version merge and launch. Verified on 1.21.4 with NeoForge 21.4.161 and Forge 54.1.22. NeoForge starts at 1.20.2; Forge is enabled for legacy versions too and runs its installer on the era-matched Java runtime (Temurin 8 for 1.7-1.12 legacy). Legacy Forge 1.12.2 (Forge 14.23.5.2864) was live-verified through the main menu: merge now preserves the loader's minecraftArguments tweaker override, and legacy LaunchWrapper profiles include the vanilla client jar on the classpath while modern Forge keeps its patched client jar. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **HUD Studio (desktop)** | 8px snap grid, 9-point anchors, local layout persistence, live authenticated named-pipe IPC sync to a running game (with hud-layout.json fallback), manual HUD preset chips and FPS/keystrokes/CPS live widgets are wired. The Auto-Profiles tab edits persisted ordered rules and applies the same presets. Fabric profiles read live coordinates, armor points/durability and entity reach through a reflection adapter over Fabric intermediary classes; Forge and NeoForge profiles read the same fields via Mojang official runtime names. Ornithe 1.8.9 profiles read the same fields through fixed Calamus/intermediary runtime names, verified against the extracted client classes/mappings, live-bound in the real 1.8.9 client, and covered by a JVM reflection self-test for coordinates, armor durability and reach. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **In-game HUD (Right Shift)** | vantage-hud-core draws enabled FPS, keystrokes, CPS, coordinates, armor and reach widgets from the saved layout via an OpenGL 2.1 legacy path, an OpenGL 3.2+ core shader/VAO path with full GL state restore, and a click-through Win32 layered-window overlay for Vulkan renderers, using token colors, rounded hairline cards and a 5x7 bitmap font. Compatibility contexts without an explicit core-profile bit (including LWJGL 2 / vanilla 1.8.9) use the legacy path; explicit core contexts use the shader path. The frame agent injects into LWJGL 2 Display.update, LWJGL 3 GLFW.glfwSwapBuffers, VulkanMod Renderer.endFrame and Polydium FramePath.frameSubmitted; Right Shift toggles visibility. Keystrokes and CPS use real inputs captured from LWJGL input calls on OpenGL paths and Win32 polling on Vulkan paths. A reflection adapter feeds live coordinates, armor points/durability and entity reach on Fabric (intermediary names), Forge/NeoForge (Mojang official names) and Ornithe 1.8.9 (fixed Calamus/intermediary names, live-bound in the real 1.8.9 client and covered by a JVM reflection self-test). Live layout sync uses a per-launch random-nonce authenticated named pipe with HUD Studio, falling back to hud-layout.json when offline. Verified on vanilla 1.8.9 (legacy path), Ornithe + Argentum/Pylon (core path), vanilla 1.20.4/1.21.4/1.21.11, Fabric 1.21.4 OpenGL, NeoForge 21.4.161, and live HUD rendering on Polydium 1.4.44 (1.21.11) plus the VulkanMod overlay path. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Last-session performance stats** | A local Java agent instruments LWJGL 2/3 buffer swaps and Vulkan present hooks, writing average FPS, 1% low, peak FPS, frames and sampled time next to the instance. The launcher stores every summary in SQLite with full history (no 20-row prune) and shows the latest values on Home; nothing leaves the machine. Sessions with no rendered frames record nothing, and force-killed sessions keep the last 5-second checkpoint. Verified on 1.8.9 and 1.21.4. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Live console and safe log export** | Streams stdout/stderr and replays the current session with credentials, usernames and home paths redacted before lines enter the in-memory log, Crash Doctor input or UI stream. The scrubber covers session token IDs, bearer/authorization headers, access/refresh token fields, passwords and JWTs, and Copy Redacted scrubs again before export. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Local profiles and accounts** | SQLite profiles and offline accounts in %APPDATA%\Vantage. No account required to launch. Versions & Profiles lists profiles in separate Vantage profiles and My profiles tabs with active selection and per-version profile chips. The ready-made Performance 1.21.11 Fabric profile automatically installs the Sodium + Polydium Vulkan stack on launch; older 1.21.4 SMP rows upgrade and rename in place. User-installed mods can be enabled or disabled from the Mods tab by moving jars between mods/ and mods-disabled/; managed preset jars follow their preset. Ready-made Vantage profiles cannot be deleted; Uninstall removes their instance files and snapshots while keeping the profile and its tracked playtime so it can be launched and reinstalled later. Custom profiles use confirmed deletion. Both actions are blocked while a session runs, and confirmations warn that instance files include singleplayer saves/worlds. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Microsoft sign-in** | Device-code OAuth with the approved public client ID, Xbox Live/XSTS/Minecraft authentication chain, entitlement/profile lookup and keyring-only refresh-token storage are implemented and live-verified. AccountsMenu surfaces the code and polls until approval; online launches use the refreshed Minecraft access token as an msa account while offline accounts keep working. Signed-in Microsoft accounts show their Minecraft skin face beside the account name; the face is fetched from Mojang's session server only when the account menu is opened and is cached locally afterward. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Multiplayer server playtime** | The frame agent follows the instance logs/latest.log for connection lines like Connecting to <host>, <port> and world-stop lines, accumulating active frame-sampled seconds per server in session.json. Chat lines are ignored, old log bytes are skipped at startup, and the active interval is included in the 5-second checkpoints and shutdown report. The launcher validates and lowercases host names, stores server_playtime rows in SQLite, and Stats shows total tracked multiplayer playtime, the 3 most recently played servers first, and an accessible animated See more control below for older servers with per-server session counts, last-played dates and playtime bars. Online time starts at connection and stops when the world stops or the game exits; in-game menus count while frames render and stalls over 1 second are excluded. Only Vantage launches are included; no historical or server-side multiplayer stats are fetched. Uninstall keeps tracked playtime; deleting a custom profile removes it. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Ornithe + Argentum (1.8.9)** | Separate Ornithe Gen 2 1.8.9 profile with OSL, Argentum and Pylon (LWJGL 3), running on Temurin 25. Jars are SHA-1 verified; Argentum is All Rights Reserved and downloaded on demand. Verified on 1.8.9. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Per-profile memory allocation** | RAM is persisted in SQLite and applied to the JVM -Xmx flag on launch. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Performance Lab** | Stats ? Performance Lab records the next launch as a labeled local benchmark trial through the existing frame agent and launch pipeline. Each run captures a Time-Machine rollback snapshot first, stores trial metrics in SQLite (average FPS, 1% low, peak, p95/p99 frame time, slow-frame share, scene and Java/renderer/loader/mod context), and compares two run labels with median values and run-range noise checks instead of a single FPS claim. For 1.20.4, 1.21.4 and 1.21.11 profiles, four official naturally generated local scenes (Plains Village, Coral Reef, Cherry Grove, Flower Meadow) are fixed-seed vanilla terrain sliced into version-specific compact templates, installed fresh each launch, opened directly with quick-play, and frozen with gamerules plus natural entities frozen with NoAI/NoGravity; other versions including 1.8.9 keep manual scene mode (load your world or join a server; readiness falls back to local log lines such as logged in with entity id, and the camera stays user-controlled). Benchmark launches force VSync off, Minecraft's unlimited 260 framerate setting, minimized-only FPS limiting, focus-pause off and narrator onboarding off so trials are not capped or blocked by first-run screens; the fixed window skips a 10-second warm-up, records 90 seconds, hides the HUD and closes the game window normally so the run exits with code 0. Official scenes launch the player in spectator mode and drive a smooth agent-side cinematic camera orbit around the scene during warm-up and recording (starting from the saved spawn point, moving every frame with synced interpolation fields, and holding the look-at target steady); the camera binds through Fabric intermediary names, Forge/NeoForge Mojang names, or version-pinned vanilla obfuscated names for 1.20.4, 1.21.4 and 1.21.11. An in-game benchmark overlay shows a WARMUP/REC mm:ss countdown, live FPS, a rolling 90-second FPS bar graph with session average and 1% low reference lines, and a live stats grid (average FPS, 1% low, peak, p95/p99 frame time, and slow-frame share below 30 FPS) during recording; warm-up shows placeholders until real recording data exists. Live metrics are computed from the existing millisecond histogram at most twice per second, the timer is quantized to whole seconds, and Vulkan overlay redraws stay tied to visible changes. History keeps runs on this PC, rollback restores the pre-run snapshot, and nothing is uploaded. Live-verified on 1.21.11 with a full 90-second run (p95/p99/slow-frame metrics and benchmarkComplete=true) and quick-play/clean auto-exit across the 1.20.4, 1.21.4 and 1.21.11 official scenes; manual timed trials were live-verified on 1.8.9 too (local world opened, legacy HUD overlay drawn, timed window recorded and clean auto-exit with code 0). |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Performance presets (Sodium and Polydium Vulkan)** | Fabric 1.16.5+ Sodium preset (Sodium, Lithium, FerriteCore, Krypton, Fabric API) and 1.21.11+ Sodium + Polydium Vulkan preset (Sodium, Lithium, FerriteCore, Polydium, C2ME, ModernFix, Fabric Language Kotlin, tuned Polydium/Sodium configs, performance-friendly options.txt defaults, Vantage Config instead of OneConfig/PolyCompose) on Temurin 25 with G1 tuning, AlwaysPreTouch, string deduplication and a 512 MB code cache. Standard 1.8.9 runs on Temurin 8 with matching G1 tuning, and 1.8.9 profiles can reapply a Max FPS options.txt preset (render distance 8, VBOs, fast graphics, no clouds or entity shadows) plus tuned Argentum biome blending while preserving keybinds and custom keys. Modern options defaults use simulation distance 8, fast clouds, 0.75 entity distance, Minecraft's unlimited 260 framerate setting and VSync off; Polydium's NVIDIA buffer storage enables automatically on NVIDIA systems. Jars are SHA-1 verified and tracked in mods/.vantage-preset.json; VulkanMod and the managed presets disable each other. Verified on 1.21.4 and 1.21.11. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Piston Meta version catalogue** | Release and snapshot list from Mojang's Piston Meta manifest, cached locally and refreshed only when the user presses Refresh catalogue. Startup is offline-first: it reads the cache or a bundled popular-version list, with installed detection and pin state. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Playtime statistics** | A Stats screen aggregates the full local session history into lifetime frame-sampled active playtime, session count, average and longest session, tracked-since date, most-played profile, per-profile playtime with share meters (top 3 first with an inline fading See more control), a 30-day activity chart and recent sessions (3 latest first with an inline See more control that fades older sessions into view). The metric is explicitly labeled active frame-sampled time: menus and AFK count while frames render, stalls over 1 second are excluded, and only Vantage launches are included. Uninstall keeps tracked playtime. An explicit manual Scan local worlds button reads local singleplayer saves/*/stats/*.json from Vantage instances and .minecraft for saved account UUIDs, labeled as a separate local-world estimate that can include other launchers but excludes multiplayer. Zero telemetry. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Preflight Guard** | Era-aware Java mapping, runtime/heap checks and instance mod conflict validation are real: duplicate mod families, OptiFine + Sodium/Embeddium/Rubidium, VulkanMod + Polydium, mods on vanilla profiles, unsupported loaders and NeoForge version gates block launch. Mod JAR metadata is scanned for Fabric/Quilt JSON, Forge/NeoForge TOML and legacy mcmod.info: nested Fabric API modules are recognized as providers, missing required dependencies, installed dependency version-range mismatches, duplicate mod IDs and declared breaks are reported. An explicit Resolve mod dependencies action snapshots the profile, resolves missing required dependencies from Modrinth for the exact Minecraft version and loader (respecting declared version ranges), verifies SHA-1 hashes, and replaces incompatible user-installed dependency jars by moving the old jar to mods-disabled; managed preset jars are never replaced. Non-Modrinth missing mods and conflict/duplicate issues still require user action. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Skin and cape changer** | AccountsMenu opens a Skin & capes dialog for Microsoft accounts: upload a 64x64 or 64x32 PNG skin (64 KB max) as Classic or Slim, reset the active skin, and equip or unequip owned capes from the account's Mojang profile. Textures and capes load only when the dialog opens; skin tiles show the front of the model, cape tiles show only the front cape face, and clicking either preview opens a draggable 3D viewer with keyboard rotation and reset. PNG dimensions are validated before upload, and each change goes to Mojang only when applied using the keyring-backed Microsoft session. Automated tests cover PNG validation, multipart payloads, and the 3D viewer; live skin/cape changes require a signed-in Microsoft account. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Time-Machine snapshots** | SQLite snapshots of profile settings, HUD layout, instance config/options text files (512 KiB per file, 4 MiB total; binary files skipped) and mod jars in a content-addressed SHA-1 blob table, with rollback and 20-snapshot retention. Restore rewrites configs, restores or re-enables snapshot jars, and moves newer jars to mods-disabled. Restore round-trip is covered by tests. Singleplayer worlds/saves are not captured. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Vanilla launch pipeline** | Piston Meta, SHA-1 assets, Temurin 8, JVM spawn and live logs. Verified on 1.8.9. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Vantage Bundles (VNT-XXXX)** | Exports and imports .vantage JSON with profile, HUD layout and mod hashes, never JARs. Managed preset mods carry Modrinth slug/version coordinates; enabled user-installed jars carry SHA-1 hashes and are re-resolved through Modrinth's version_file API on first launch and verified against the recorded SHA-1 (jars not published on Modrinth must be copied manually). HUD entries are schema-validated (unique IDs, anchors, finite numeric ranges) before import, and malformed layouts are rejected. The VNT-XXXX code identifies the file; sharing is file-based across machines with no server-side code lookup. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Vulkan renderer (VulkanMod)** | Auto installs and SHA-1 verifies VulkanMod for Fabric/Quilt 1.18.2+ when a Vulkan loader exists; 1.8.9 and 1.12.2 stay OpenGL. Verified on 1.21.4. |
| ![shipped](https://img.shields.io/badge/shipped-2E56FF?style=flat-square) | **Windows installers (NSIS + MSI)** | Tauri bundles a Windows x64 NSIS setup executable and MSI installer containing the app plus the local agent JARs, HUD DLL, Vantage Config mod, preset configs and benchmark worlds. Verified on a local Windows/NVIDIA machine by building both installers, silently installing/extracting them to check payload layout and uninstall cleanup, and passing scripts/smoke-installed.ps1. Clean-VM and AMD/Intel GPU validation are out of scope for this alpha. Release workflow builds both artifacts on manual dispatch or v* tags and supports optional Authenticode signing through the WINDOWS_CERTIFICATE (base64 PFX) and WINDOWS_CERTIFICATE_PASSWORD repository secrets, verifying signatures on the app executable, HUD DLL and both installers; the signing path was exercised locally with a temporary self-signed certificate (thumbprint and timestamp verified, certificate removed). No trusted publisher certificate is configured yet, so default installers are unsigned and Windows SmartScreen may warn until those secrets are added. |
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
  (The heap, mod, dependency and Vulkan repairs are real; wrong-Java and loader-mismatch
  signatures are guidance-only.)
- **One visual system.** The launcher and the future in-game overlay share
  [`shared/design-tokens/design-tokens.json`](shared/design-tokens/design-tokens.json).

## Quick start

**Platform support (Beta target): Windows 10/11 only.** The Windows launcher and installers are
tested on a local Windows/NVIDIA machine; clean-VM validation and AMD/Intel GPU validation are
out of scope for this alpha. Linux and macOS are not supported or tested yet, and the native
in-game HUD overlay is Windows-only.

Prerequisites: Rust **1.85+**, Node **20+**, pnpm **10**, a JDK **17+** (builds the local FPS
agent), WebView2 (preinstalled on Windows 11).

```bash
pnpm install
cargo xtask tokens        # generate CSS + Rust tokens from design-tokens.json
pnpm dev                  # Tauri window (Vite on 127.0.0.1:1420)
```

Browser-only preview (fixtures, no Rust window), served from `dist` on port `4173`:

```bash
pnpm preview:ui
```

### Build the Windows installer

```bash
cargo xtask agent
cargo xtask hud
cargo xtask config
pnpm --filter @vantage/desktop tauri build
```

This produces a Windows x64 NSIS setup executable and MSI at
`target/release/bundle/nsis/Vantage Client_0.1.0_x64-setup.exe` and
`target/release/bundle/msi/Vantage Client_0.1.0_x64_en-US.msi`. Both bundle the local
agent/HUD/config resources, benchmark worlds and preset configs. No trusted code-signing
certificate is configured yet, so the default installers are unsigned and Windows SmartScreen
may warn.
The release workflow (`.github/workflows/release.yml`) supports optional Authenticode signing:
set repository secrets `WINDOWS_CERTIFICATE` (base64-encoded PFX) and
`WINDOWS_CERTIFICATE_PASSWORD`; when present, it imports the certificate, signs the app
executable and both installers through Tauri with a DigiCert timestamp, and verifies the
resulting signatures (including the installed/extracted app executable and HUD DLL). Without
those secrets, it still builds the unsigned alpha installers. The signing path was exercised
locally with a temporary self-signed certificate (thumbprint and timestamp verified, then the
temporary certificate and signed test artifacts were removed); real publisher signing still
requires supplying the trusted certificate through those secrets.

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
- Forge quick-play `1.21.4`: the agent starts Forge's event bus right after Forge
  initialization, preventing the quick-play integrated-server load crash; a trial exited `0`
  with `benchmarkComplete: true`.
- Legacy Forge `14.23.5.2864` on 1.12.2: installed with Temurin 8, launched through
  LaunchWrapper, and reached the main menu with Forge Mod Loader loaded and sound started.
- Ornithe + Argentum/Pylon on 1.8.9: reached the menu with the HUD core backend drawing and
  the Calamus game-state adapter live-bound; the same adapter is covered by a JVM reflection
  self-test.
- Performance Lab: full 90-second 1.21.11 trial recorded p95/p99/slow-frame metrics and closed
  with exit code `0`; official scenes opened, recorded and auto-exited on 1.20.4 and 1.21.4 too.
- Performance Lab manual timed trial on vanilla `1.8.9`: opened a local world from the title
  screen, drew the legacy OpenGL 2.1 overlay, recorded the timed window and auto-exited with
  exit code `0` (`benchmarkComplete: true`).
- Session stats: the local agent recorded and Home displayed a 1.8.9 session (LWJGL 2
  `Display.update`) and a 1.21.4 session (LWJGL 3 `GLFW.glfwSwapBuffers`) with average,
  1% low, peak and frame count.
- Windows installers: NSIS and MSI built and payload-verified on a local Windows/NVIDIA machine
  via silent install and administrative extraction. With no Vantage instance running,
  `scripts/smoke-installed.ps1` performs a full installed launch/close/uninstall smoke test.
  The release workflow's Authenticode signing path was also exercised locally with a temporary
  self-signed certificate; no trusted publisher certificate or repository signing secrets are
  configured yet, so generated installers remain unsigned.
- Validation scope: testing was performed on a local Windows/NVIDIA machine only. Clean-VM
  validation and AMD/Intel GPU validation are out of scope for this alpha.

## Verification

```bash
cargo xtask verify-codegen        # token freshness + acyclic crate DAG
cargo xtask check-deps
cargo xtask agent                 # builds agent JAR + runs Ornithe reflection self-test
cargo xtask hud
cargo xtask config
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
pnpm --filter @vantage/desktop typecheck
pnpm --filter @vantage/desktop test      # Vitest fixture/component tests
pnpm --filter @vantage/desktop visual    # Playwright visual regression at both viewports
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
- **M7 — Forge/NeoForge installs** ✅ *(modern versions through official installers; 1.21.4 verified; legacy Forge 1.12.2 live-verified)*
- **M8 — Microsoft auth** ✅ *(device-code flow, Xbox/XSTS/Minecraft chain, keyring storage and live sign-in verified)*
- **M9 — Time-Machine snapshots** ✅ *(profile, HUD, instance configs and mods with blob restore)*
- **M10 — Vantage Bundles** ✅ *(`.vantage` file sharing with managed mod coordinates and SHA-1 re-resolution for user-installed jars; code is a content ID, not a server lookup)*
- **M11 — In-game HUD (JNI) + Right Shift overlay + auto-profiles** ✅ *(FPS, keystrokes, CPS and Fabric/Forge/NeoForge/Ornithe game-state widgets on OpenGL + Vulkan, live IPC layout sync and persisted auto-profiles; legacy LWJGL 2 contexts use the OpenGL 2.1 backend)*
- **Performance Lab** ✅ *(labeled benchmark runs with snapshot rollback, median/noise-aware comparisons, p95/p99 frame metrics and official versioned natural scenes for 1.20.4, 1.21.4 and 1.21.11 — Plains Village, Coral Reef, Cherry Grove, Flower Meadow — live-verified with clean auto-exit)*

**Alpha → Beta** requires a trusted Authenticode code-signing certificate configured in the
release workflow secrets. Clean-VM validation and AMD/Intel GPU validation are out of scope
for this alpha. Linux and macOS remain out of scope for the Windows-first Beta. Until then:
alpha.

## License

MIT — see [`LICENSE`](LICENSE).

Minecraft imagery, if added later, is **not** MIT licensed and must ship with its own notice and
the Minecraft Usage Guidelines disclaimer. No Mojang assets are included in this repository.
