# Vantage Client — Systems & Workspace Architecture

## 1. Stack Overview
- **Desktop Launcher (`apps/desktop`):** Tauri v2 + React 19 + TypeScript + Tailwind CSS v4 + Radix UI + Motion (`motion/react`), bridged to Rust via `tauri-specta`.
- **In-Game Client / HUD (`crates/vantage-hud-core`):** Rust `cdylib` + `rlib` loaded into Minecraft via `bridges/mc-jni-shim`, rendering over Minecraft's OpenGL context via `femtovg` / `glow` with OpenGL 2.1 fallback (1.8.9 / 1.12.2) and OpenGL 3.3+ core (1.17+).
- **Zero-Drift Codegen (`xtask`):** Pure-Rust `cargo xtask` compiles `shared/design-tokens/design-tokens.json` → `tokens.generated.css` & `tokens.generated.rs`, exports `tauri-specta` bindings, and validates workspace dependency invariants.

## 2. Acyclic Crate Layering (Enforced by `cargo xtask check-deps`)
- **Layer 0 (Foundation):**
  - `vantage-core` — Domain types (`McEra`, `LoaderKind`, `HudLayout`, `Anchor9`, `UiError`), OS paths, `redact()`. Zero workspace/network/DB deps.
- **Layer 1 (Leaf Primitives — depend ONLY on `vantage-core`):**
  - `vantage-store` — SQLite profiles, accounts and settings (`%APPDATA%\Vantage\vantage.db`).
  - `vantage-auth` — Microsoft OAuth2 device-code, Xbox/XSTS/MC auth, OS keyring storage.
  - `vantage-downloader` — Bounded-concurrency `reqwest` (`rustls-tls`) downloader, SHA1/SHA512 verification, content-addressed cache.
  - `vantage-diagnostics` — Crash Doctor signature matching over JVM logs, exit-code diagnosis and the safe repair kinds (raise heap, disable a mod); guidance-only signatures never expose a fake button.
  - `vantage-snapshots` — Time-Machine SQLite snapshots: profile + HUD JSON, instance config text files and content-addressed SHA-1 mod-JAR blobs with rollback.
  - `vantage-ipc` — Local Unix domain socket / Windows named pipe protocol with per-launch random nonce.
  - `vantage-playtime` — Local playtime aggregation from sampled sessions plus explicit singleplayer world-stat scanning (no network/DB deps).
- **Layer 2 (Domain Engines):**
  - `vantage-versions` (`core`, `downloader`) — Piston Meta v2, era classification, asset index & rules.
  - `vantage-java` (`core`, `downloader`) — Isolated Adoptium Temurin JREs (Java 8/17/21+), system discovery, GC presets.
  - `vantage-loaders` (`core`, `downloader`, `versions`, `java`) - Fabric/Ornithe profile resolution plus official modern Forge/NeoForge installer orchestration.
  - `vantage-mods` (`core`, `downloader`) - Modrinth metadata, verified mod jars, instance `mods` management, `VulkanMod` resolution and named performance presets.
  - `vantage-bundles` (`core`) - `.vantage` JSON schema, validation and content-derived bundle IDs (zero JARs).
- **Layer 3 (Entrypoints):**
  - `vantage-launch` (`core`, `downloader`, `versions`, `java`, `loaders`, `mods`) - Resolves a version, downloads it, extracts natives, provisions Temurin, applies the renderer, builds the JVM argv and prepares a launch.
  - `vantage-hud-core` (`core`, `ipc`) — Lean native HUD renderer (`tokio`/`reqwest`/`rusqlite`/`tauri` strictly banned).
  - `vantage-desktop` (`apps/desktop/src-tauri`) — Thin Tauri host wiring L0–L2 + `ipc`.

## 3. Signature Feature Data Flows
1. **Preflight Guard:** `preflight(profile_id)` checks era → required JRE (`vantage-java`), memory, runtime and the actual enabled jars in `mods/`: duplicate mod families, OptiFine alongside Sodium/Embeddium/Rubidium, VulkanMod alongside Polydium, mods on vanilla profiles, and unsupported loaders (Quilt, legacy Forge/NeoForge, NeoForge below 1.20.2). `vantage-mods::scan_mods` reads Fabric/Quilt JSON, Forge/NeoForge TOML and legacy `mcmod.info` metadata, recognizes Fabric API modules bundled in `META-INF/jars`, flags missing required dependencies and duplicate mod IDs, and evaluates versioned Fabric `breaks` ranges. Errors block launch; dependency version resolution and automatic dependency downloads are not implemented yet.
2. **Crash Doctor:** `vantage-desktop` pipes JVM stdout/stderr + exit code into `vantage-diagnostics` in real time and emits a structured root cause. `apply_crash_fix` repairs the profile that crashed after capturing a Time-Machine snapshot: heap OOM raises RAM (6 GB, then +2 GB up to 16 GB), mixin conflicts move a user-chosen mod to `mods-disabled`. Signatures without a safe mutation are guidance-only.
3. **Time-Machine Snapshots:** `vantage-snapshots` captures profile + HUD state, instance config text files (`options.txt`, `optionsof.txt`, `config/**`, legacy config folders, `mods/.vantage-preset.json`) and the enabled/disabled mod inventory with JAR blobs before presets, Crash Doctor repairs, bundle imports and manual captures.
4. **Vantage Bundles:** `vantage-bundles` exports/imports profile settings, HUD layout and managed mod coordinates + SHA-1 hashes as `.vantage` JSON, without copyrighted JARs.
5. **Live HUD Sync & Auto-Profiles:** Desktop HUD Studio persists layouts in SQLite, writes `%APPDATA%\Vantage\hud-layout.json` as a fallback, and sends layouts over a per-launch authenticated named pipe (`vantage-ipc`, random nonce verified by `Hello`) when the game is running. FPS, keystrokes and CPS render in-game with real inputs. Fabric profiles get live coordinates, armor points/durability and entity reach via a cached reflection adapter over Fabric intermediary classes; Forge/NeoForge use the same probe against Mojang official runtime names. Other loaders (Ornithe's hashed Calamus names) keep those widgets hidden/preview-only. Manual preset chips apply the built-in presets immediately. Auto-Profile rules are stored in SQLite settings and evaluated in order (first match wins): version/loader/default rules apply a HUD preset before launch, while server host glob rules watch the game stdout log for `Connecting to <host>, <port>` and apply the matching HUD preset live through the pipe, emitting a local notification and refreshing HUD Studio. Active-profile switching is not part of the rule action yet.

### In-game HUD renderer

- `vantage-hud-core` builds a JNI `cdylib` (`cargo xtask hud` copies it to `src-tauri/resources/vantage-hud-core.dll`, git-ignored). It exports `nativeConfigure(byte[] layout)`, `nativeStartIpc(String nonce)`, `nativeInput(int key, boolean pressed)`, `nativeFrame(float fps, boolean visible)`, `nativeFrameOverlay(float fps, boolean visible)` and `nativeRightShiftDown()` for `dev.vantage.agent.HudBridge`.
- The frame agent injects calls into `Display.update()` (LWJGL 2), `GLFW.glfwSwapBuffers(long)` (LWJGL 3), VulkanMod `Renderer.endFrame()` and Polydium `FramePath.frameSubmitted()`: it polls Right Shift (`Keyboard.isKeyDown(42)` / `GLFW.glfwGetKey(window, 344)` / native `GetAsyncKeyState` for Vulkan), forwards WASD/Space/Shift/LMB/RMB state (LWJGL 2/3 calls on OpenGL paths, Win32 polling on Vulkan), and calls `HudBridge.frame()` or `HudBridge.frameVulkan()`. `HudBridge` loads the native library from `-Dvantage.hud.lib`, reloads the layout when `-Dvantage.hud.layout` changes, starts the authenticated IPC listener when `-Dvantage.hud.nonce` is present, and passes the live 1-second FPS window from `FrameCounters`.
- Native rendering uses design-token colors and a built-in 5x7 bitmap font to build rounded hairline cards for FPS, CPS, coordinates, armor and reach plus rounded keystroke keycaps with pressed-state highlights. OpenGL 2.1+ compatibility contexts use immediate mode with `glPushAttrib`/`glPopAttrib`; OpenGL 3.2+ core contexts use a GLSL 150 shader with a VAO/VBO and restore program/VAO/buffer/blend/depth/cull/scissor state after drawing. VulkanMod/Polydium draw through a click-through topmost Win32 layered window positioned over the game client area with a premultiplied-alpha DIB and `UpdateLayeredWindow`, throttled to FPS/CPS/input/game-state/layout/geometry changes. Widget positions follow anchor, offset, scale and opacity. On Fabric the agent polls `net.minecraft.class_310`/`class_746` via cached reflection (position, crosshair entity hit, armor slots/durability); Forge/NeoForge poll the equivalent `net.minecraft.client.Minecraft`/`LocalPlayer` official names. State is pushed through `nativeGameState`; unsupported loaders keep those widgets hidden rather than showing fabricated values.
- `HUD Studio` sync writes the layout JSON file and, while a game is running, sends `Hello { nonce, protocol }` plus `SetLayout { layout_json }` over the per-launch named pipe (Unix socket on Unix); the server rejects mismatched nonces and acknowledges accepted widget counts. `hud-layout.json` polling remains the offline fallback. The frame agent relocates ASM into `dev.vantage.agent.asm` and keeps only `FrameCounters`/`HudBridge` in the boot-classpath JAR, so it loads on vanilla, Fabric, Forge, NeoForge and Ornithe without ASM conflicts. Stats attach to all launches, including VulkanMod and Polydium, and the HUD overlay renders on OpenGL and Vulkan renderers. Coordinates, armor durability and reach remain preview-only pending game-state adapters.

## 4. Desktop Frontend (Cinematic Surface v2)

- **Shell:** frameless `1200×827` window (min `1024×640`), `56px` top-center navigation header (`VANTAGE` uppercase left, `Home`/`Versions`/`HUD`/`Console` centered with `2px` electric indigo underline, inline `Bell`/`Settings`/`Account`/window controls right). Dragging uses `data-tauri-drag-region="deep"` on the header, so empty space drags the window while buttons keep their clicks.
- **Screens:**
  - `Home`: full-bleed era-keyed hero backdrop, `48px` display title, Preflight Guard strip, split Launch CTA, conditional Crash Doctor banner, 5-up last-session tiles (average FPS, 1% low, peak FPS, frames, sampled time from the local agent), 3-up 16:9 profile cards, server-address copy strip.
  - `Versions`: era filter chips, 3-column (2-column compact) 16:9 release catalogue + pagination, sticky `360px` detail inspector (`Overview` / `Mods` / `Snapshots` / `Share`).
  - `Stats`: lifetime frame-sampled active playtime, session totals, tracked-since date, 30-day activity chart, multiplayer server playtime totals and per-server breakdown, per-profile playtime meters, recent sessions and an explicit manual local-world singleplayer estimate. Uninstall preserves tracked playtime; custom profile deletion removes it.
  - `HUD Studio`: 16:9 magnetic snap canvas (`8px` grid, 9-point anchors) + `360px` sectioned inspector (`Modules` / `Style` / `Auto-Profiles`). Saving persists the layout and live-syncs FPS, keystrokes and CPS to a running game over the authenticated named pipe, with file fallback; coordinates, armor durability and reach are clearly labeled preview-only. Auto-Profiles edits ordered server/version/loader/default rules with HUD preset actions, saves them locally and refreshes when a rule fires.
  - `Console`: live JVM stdout/stderr replay (`recent_logs` + `game://log`), pinned Crash Doctor surface with the real RAM repair or a mod picker, default redacted log copy.
  - `Settings`: grouped `208px` left sidebar + `720px` single-column form (Memory persisted via `set_profile_ram`, Temurin runtimes, Reduce Animations, Time-Machine, Privacy, About).
- **Preview mode:** `lib/ipc.ts` detects `__TAURI_INTERNALS__` and falls back to Rust-shaped fixtures, so every screen is reviewable in a plain browser without the Tauri host.
- **CSP:** `default-src 'self'` plus `ipc:` / `http://ipc.localhost` for commands and `ws://127.0.0.1:1420` for the dev server only. No remote origins are reachable.

### IPC surface (generated by `tauri-specta`)

| Command | Purpose |
| :--- | :--- |
| `app_info` | Build, platform, keyring service, data dir (redacted), IPC protocol. |
| `list_accounts` | Saved Microsoft accounts (tokens remain in the keyring). |
| `list_profiles` / `list_versions` | SQLite profiles and the Piston Meta release/snapshot catalogue. |
| `create_profile` / `list_mods` | Create a launchable profile and inspect its active/disabled mod jars. |
| `set_profile_renderer` / `renderer_status` | Persist and inspect Auto/Vulkan/OpenGL selection. |
| `install_performance_preset` / `install_argentum_preset` / `remove_performance_preset` | Managed Sodium or Argentum mod sets. |
| `performance_preset_status` | Current managed preset and exact mod versions. |
| `export_bundle` / `import_bundle` | `.vantage` profile/HUD/mod metadata exchange (zero JARs). |
| `open_snapshots_folder` / `verify_java` | Real filesystem and runtime checks used by Settings. |
| `preflight` | Runtime, memory, mod and loader checks with a `canLaunch` verdict. |
| `install_version` | Downloads a version, libraries, native classifiers and every asset object (SHA-1 verified). |
| `set_profile_ram` | Persists the memory allocation for a profile. |
| `crash_signatures` / `analyze_log` | Crash Doctor ruleset, repair kind and signature matching. |
| `apply_crash_fix` | Snapshots the crashed profile, then raises RAM or disables a chosen mod. |
| `last_session_stats` | Last measured FPS summary for a profile (local agent only). |
| `playtime_stats` | Lifetime frame-sampled playtime totals, per-profile breakdown, 30-day activity and recent sessions. |
| `scan_local_worlds` | Explicit manual scan of local singleplayer world stats into a separate estimate. |
| `redact_log` | One-click scrubbing before a log leaves the host. |
| `hud_layout` / `sync_hud_layout` / `hud_sync_status` | HUD Studio layout persistence, authenticated live named-pipe sync and status. |
| `auto_profiles` / `save_auto_profiles` | Persisted contextual HUD rule list and validation. |
| `apply_hud_preset` | Applies a built-in HUD preset layout and syncs it live when possible. |
| `create_snapshot` / `list_snapshots` / `restore_snapshot` | Time-Machine capture and rollback (profile, HUD, instance configs and mods). |
| `launch_profile` | Installs if needed, provisions Java, spawns the JVM and streams logs. |

Events: `download://progress`, `game://log`, `game://state`, `game://diagnosis` (the diagnosis carries the crashed `profile_id`), `hud://auto-profile` (local notification when an auto-profile changes the HUD layout).

## 5. Real Launch Pipeline (Milestone 3)

1. **Catalogue:** `list_versions` fetches `version_manifest_v2.json`, maps releases and snapshots to rows, marks installed version jars, and falls back to the local seed list if the manifest is slow or offline.
2. **Profiles** come from SQLite (`vantage-store`); the UI no longer uses seeded profile objects.
3. **Resolve** `version_manifest_v2.json` → version JSON (Piston Meta).
4. **Download** client jar, library artifacts, native classifiers and the asset index, verifying SHA-1 and reusing verified files.
5. **Loader merge (Fabric/Ornithe/Forge/NeoForge):** fetch the loader profile (Fabric Meta, Ornithe Meta v3, or run the official Forge/NeoForge installer), flatten it onto the vanilla parent (child `mainClass` wins, arguments append, libraries dedupe by `group:artifact`, including classifier variants), and resolve Maven libraries with `.sha1` sidecars when the profile omits a hash. Ornithe Gen 2 additionally appends the `/v3/versions/gen2/libraries/<mc>` logging/Math upgrades and uses Fabric Loader with Calamus mappings. Forge/NeoForge installer profiles are read back from `versions/<id>/<id>.json` and launched without the vanilla jar on the classpath. Forge covers legacy versions using the era-matched installer Java (Temurin 8 for legacy PvP eras), while NeoForge remains 1.20.2+.
6. **Provision** Temurin per era via Adoptium (SHA-256 verified zip, extracted under `java/temurin-<major>`). Ornithe profiles use Temurin 25 so Argentum's `JAVA_25` Mixin config can load. Modern Fabric/Quilt profiles on 1.21.11+ also use Temurin 25 and get an initial heap scaled to the profile (up to 2 GB), G1GC tuning, compact object headers and the incubator vector module; other Java versions keep their era/profile flags.
7. **Apply the renderer** (see section 6), then prepare the instance dir, extract natives and build argv (legacy `minecraftArguments` or modern `arguments`). JVM profiles that supply only partial `arguments.jvm` still get `-cp` and `-Djava.library.path` injected. When the local stats agent is present, `-javaagent:<jar>` and `-Dvantage.stats.file=<instance>/.vantage/session.json` are added first.
8. **Spawn** with `CREATE_NO_WINDOW` after registering the managed Java executable for the Windows high-performance GPU (`HKCU\Software\Microsoft\DirectX\UserGpuPreferences`), pipe stdout/stderr into `game://log`, then emit `game://state` and `game://diagnosis` (Crash Doctor signature on non-zero exit). After the JVM exits, the launcher reads the agent's session summary into SQLite.
9. **Contributor smoke tool:** `cargo run -p vantage-launch --bin vantage-install -- 1.8.9 --run` installs and launches vanilla 1.8.9 headlessly. Add `--fabric`, `--vulkan` or `--opengl` for the modern path, and `--stats-agent <jar>` to exercise FPS recording.

### Local session statistics (`vantage-agent`)

- `tools/vantage-agent` is a small Java agent built by `cargo xtask agent` (needs a JDK 17+ and downloads Apache ASM with a SHA-1 check). The built JAR lands in `apps/desktop/src-tauri/resources/` and is bundled as a Tauri resource; `*.jar` is git-ignored, so it is never committed.
- The agent instruments two stable library calls instead of Minecraft classes, so it needs no per-version mappings: LWJGL 2 `org.lwjgl.opengl.Display.update()` and LWJGL 3 `org.lwjgl.glfw.GLFW.glfwSwapBuffers(long)`. Both run once per presented frame on the render thread.
- It keeps a millisecond histogram, ignores gaps longer than 1 s (loading, alt-tab), and writes average FPS, 1% low (mean of the slowest 1% of sampled frame times), peak FPS (best 1-second window), frames and sampled seconds. The flusher checkpoints every 5 s; the shutdown hook writes the final summary, so a force-killed session keeps its last checkpoint. Fewer than 120 sampled frames or under 2 s records nothing.
- The agent also tails the instance's `logs/latest.log` for multiplayer connection lines (`Connecting to <host>, <port>`) and world-stop lines (`Stopping!`), ignoring chat and skipping old log bytes at startup. It accumulates frame-sampled active time per server host between connection and stop (or shutdown), writing a `servers` array in `session.json` alongside each 5-second checkpoint and final report. Hosts are lowercased and validated before storage so the launcher never pastes arbitrary log text into SQLite.
- `vantage-desktop` validates the JSON and inserts it into the `session_stats` table with full history retained (no row pruning), plus per-host rows in `server_playtime`. It exposes `last_session_stats` for Home and `playtime_stats` for the Stats screen, which aggregates the complete history into lifetime frame-sampled active playtime, per-profile totals, a 30-day activity chart, recent sessions and the multiplayer server breakdown (total time, session count and last played per host). The metric is labeled as frame-sampled active time: menus and AFK count while frames still render, gaps over 1 second are excluded, and only Vantage launches are included. Uninstalling a profile keeps its tracked playtime; deleting a custom profile removes it. `scan_local_worlds` performs an explicit, local-only scan of `saves/*/stats/*.json` in Vantage instances and the official `.minecraft` folder, matching saved account UUIDs (with a longest-player fallback), and reports a separate "Local world estimate" that can include old singleplayer sessions from other launchers but excludes multiplayer. Nothing is uploaded.

## 6. Renderer Selection (OpenGL / Vulkan)

- Every profile stores `renderer = auto | vulkan | opengl` in SQLite (`auto` is the default and the migration value for existing profiles).
- `vantage-mods` ships the support matrix: `VulkanMod` only applies to Fabric/Quilt on Minecraft **1.18.2+**. Legacy OpenGL titles (1.8.9, 1.12.2) are always OpenGL.
- `Auto` resolves to Vulkan only when both the version/loader matrix matches **and** the OS exposes a Vulkan loader (`vulkan-1.dll` on Windows, `libvulkan.so.1` on Linux).
- On a Vulkan launch, Vantage queries Modrinth for the newest `VulkanMod` build for that exact game version and loader, downloads the jar into `instances/<id>/mods`, and SHA-1 verifies it. Old VulkanMod jars are removed after a successful update.
- Switching to OpenGL moves Vantage-managed `VulkanMod*.jar` files into `instances/<id>/mods-disabled` instead of deleting them.
- An explicit Vulkan choice on an unsupported version or machine fails with a clear error; an `Auto` fallback logs the reason and continues on OpenGL.
- VulkanMod 0.5.x overflows LWJGL's 64 KiB scratch stack on newer drivers, so Vulkan launches add `-Dorg.lwjgl.system.stackSize=256`.
- Nothing is bundled: jars are fetched only on an explicit launch, and the UI states the third-party nature of VulkanMod.

### Performance presets

- The Fabric **Sodium** preset installs Fabric API, Sodium, Lithium, FerriteCore and Krypton from Modrinth for the exact game version, SHA-1 verified, plus optional extras that publish a matching build.
- The **Sodium + Vulkan** preset (Fabric 1.21.11+) installs Fabric API, Sodium, Polydium, Fabric Language Kotlin, C2ME, ModernFix and verified optional extras, then copies Vantage's local `vantage-config.jar` (`oneconfigv1`). It replaces OneConfig and PolyCompose with that small compatibility layer, which reads/writes `config/polydium.json`, and seeds tuned Polydium/Sodium configs plus performance-friendly `options.txt` defaults only when those files do not exist yet. On Windows it also installs Windows Priority Boost when available.
- `cargo xtask config` builds `tools/vantage-config` into `apps/desktop/src-tauri/resources/vantage-config.jar`; like the FPS agent, the JAR is a build artifact and is git-ignored. Migrating an older Vulkan preset removes leftover `.oneconfig/`, `oneconfig/` and `config/oneconfig.json` files while preserving Polydium's cache and user configs.
- The 1.8.9 preset creates a separate Ornithe Gen 2 profile and installs Ornithe Standard Libraries, **Argentum** and **Pylon** (LWJGL 3), SHA-1 verified.
- Ownership is recorded in `mods/.vantage-preset.json`; Vantage only removes jars it owns.
- Installing the Fabric preset forces OpenGL and moves `VulkanMod` out of `mods`; selecting Vulkan moves the managed preset jars to `mods-disabled`. The two renderers never run together.
- Removing a preset deletes its jars and returns the profile to `Auto`; Ornithe profiles resolve back to OpenGL.
- A Time-Machine snapshot is captured before installing or removing a preset.
- Argentum is **All Rights Reserved**: it is downloaded on demand from Modrinth, never bundled or copied into Vantage manifests.

## 7. Time-Machine Snapshots

- `vantage-snapshots` keeps a SQLite store at `%APPDATA%\Vantage\snapshots.db` with a `snapshots` table and a content-addressed `snapshot_blobs(sha1, bytes)` table.
- A snapshot stores the profile summary, persisted HUD layout and an `instance` payload:
  - text config files (`options.txt`, `optionsof.txt`, recursive `config/`, legacy `.oneconfig/` + `oneconfig/`, `mods/.vantage-preset.json`), capped at 512 KiB per file and 4 MiB total; binary/oversized files are counted in `skippedFiles`;
  - every `.jar` in `mods/` and `mods-disabled/` with filename, enabled flag, size and SHA-1. JAR bytes are deduplicated by SHA-1 in `snapshot_blobs`.
- `install_version`, preset install/removal, Crash Doctor repairs, bundle imports and manual captures go through `capture_profile_snapshot`.
- Restore rewrites the profile row and HUD layout, restores captured config files, writes or re-enables every snapshot mod from the blob store (falling back to moving an existing file), and moves newer enabled jars into `mods-disabled` instead of deleting them. A `SnapshotRestoreResult` reports files written, mods restored and any missing jars.
- Retention is 20 snapshots per profile; prune runs after each capture and unreferenced blobs are garbage-collected.
- Worlds/saves and binary config files are not captured; restoring leaves config files created after the snapshot in place (non-destructive).

## 8. Vantage Bundles

- `vantage-bundles` defines the versioned `.vantage` JSON schema and validates every imported field.
- A bundle contains the profile name, Minecraft version, loader, renderer, RAM, HUD preset/layout, and managed mod slugs/versions/filenames/SHA-1s. It never contains JAR bytes.
- `VNT-XXXX` is a stable code derived from the manifest content, not a server-side lookup key. Share the `.vantage` file itself.
- Import snapshots every existing profile first, creates a new pinned profile, applies the HUD layout, and writes `mods/.vantage-preset.json` so the mod set is owned by Vantage.
- On first launch, `vantage-mods::ensure_owned` re-resolves each exact version from Modrinth, downloads it, and verifies the bundle's recorded SHA-1.
- Imports are bounded to 512 KiB and reject unsafe filenames, duplicate files, bad hashes and unsupported schemas.
