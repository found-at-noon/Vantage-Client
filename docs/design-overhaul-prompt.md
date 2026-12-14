# Vantage Client — Visual Overhaul Brief (agent prompt)

> Paste this into a fresh session at the repo root. It is self-contained.

## 0. One-line mandate

Replace Vantage Client's visual identity wholesale — every screen, the token
schema, the navigation model, the words on the buttons — with a design aimed at
**OneLauncher / OneClient** (Polyfrost), without losing a single signature
feature and without touching the engineering laws that make this repo buildable.

---

## 1. Role and authority

You are the design lead **and** the implementer. You do not hand off specs; you
ship code, then show screenshots of it running.

You have full authority over:

- `shared/design-tokens/design-tokens.json` (schema v2, renames, new categories)
- `docs/design-system.md` — rewrite it to describe what you actually shipped
- `AGENTS.md` §3 ("UI & Visual Guardrails") — **rewrite it**; its current numbers
  (90/8/2 colour budget, max 2 elevation layers, one cobalt CTA per screen,
  680px form cap, 340–360px inspector) are **suspended** for this project.
  Replace them with a new, documented, checkable set of rules.
- `apps/desktop/src/**` — layout, navigation, components, motion
- Window chrome (frameless, drag region, custom controls) — restyle, keep working

You have **no** authority over §2 of this document. If the new direction
conflicts with it, change the design, not the law — and say so in your report.

**Each rewritten rule needs a one-line rationale in `docs/design-system.md`.**
"Because OneClient does it" is not a rationale; "hero art needs a scrim, which
costs one elevation layer of contrast" is.

---

## 2. What is untouchable (engineering, not aesthetics)

1. **Crate DAG** — `cargo xtask check-deps` stays green. No new cross-layer deps.
2. **Typed IPC** — no raw `invoke()`. Any new preference goes through a real
   `#[tauri::command]` → `cargo xtask bindings` → wrapper in `lib/ipc.ts`.
   Adding commands is allowed; renaming or removing existing ones is not.
3. **Token SSOT** — no hex, rgba, px radius, shadow or font-size literals in
   `.tsx`. Ever. Everything resolves through `tokens.generated.css`.
4. **Never hand-edit generated files** — `tokens.generated.css`,
   `tokens.generated.rs`, `bindings.generated.ts`.
5. **Zero telemetry.** No analytics, no remote fonts, no CDN images, no phone-home.
6. **CSP is `default-src 'self'`.** Every image, font and texture ships locally.
   No remote URLs in CSS or JSX.
7. **Credentials** stay in the OS keyring; logs pass through `redact()`.
8. **No `unwrap`/`expect`** in library code; `thiserror` in crates, `anyhow` only
   in `xtask` and host bootstrap.
9. **The launch pipeline keeps working.** Vanilla 1.8.9 must still install and
   launch from the UI when you are done.

---

## 3. The reference: OneLauncher / OneClient

- Site: <https://polyfrost.org/projects/oneclient>
- Repo: <https://github.com/Polyfrost/OneLauncher> — **GPL-3.0**
- Video: `C:\Users\imawa\Downloads\The OneClient Might Actually Be The BEST Client EVER - Trim.mp4`

If you need frames again (no system ffmpeg; one is bundled with Virtual Desktop):

```powershell
$ff = "C:\Program Files\Virtual Desktop Streamer\ffmpeg.exe"
$out = "$env:TEMP\oc\frames"; New-Item -ItemType Directory -Force $out | Out-Null
& $ff -y -i "<video>" -vf "fps=1/3,scale=640:-1" "$out\f%03d.png"
& $ff -y -framerate 1 -i "$out\f%03d.png" -vf "scale=320:-1,tile=8x8" "$env:TEMP\oc\sheet%02d.png"
```

### 3a. Licence wall — read twice

OneLauncher is **GPL-3.0**; Vantage is **MIT**. You may study it. You may **not**
copy source, string tables, QML/JSX, shader code, or any bundled asset from that
repo into this one. Recreate the *language*, never the code. Nothing from
Polyfrost ships in this tree, in git history, or in `dist/`.

Mojang key art is likewise off-limits. OneClient's hero images are Minecraft
promotional renders; we cannot bundle them and the CSP blocks remote loads.

**How you get the "full-bleed hero" without them** — pick one, justify it:
- procedural dark mesh/gradient keyed to the active profile's accent hue,
- a locally rendered noise + vignette texture generated at build time,
- the user's own in-game screenshots from `instances/<id>/screenshots/`,
  blurred and scrimmed, with a neutral fallback when the folder is empty.
Never a hard-coded bitmap of someone else's game.

### 3b. Fidelity caveat

OneLauncher is a **native Skia app** (Rust/Freya). Vantage is WebView2/Chromium.
Effects that are free in Skia are not free here. Budget explicitly:

- no animated `backdrop-filter` over large areas (static, small-radius blur only)
- no per-frame CSS filters on the hero; animate `transform`/`opacity` only
- target 60fps at 1200×827 on integrated graphics; if a card hover costs >4ms,
  simplify it
- respect `prefers-reduced-motion` and a "reduce animations" setting

### 3c. Observed language (verified from the site images and extracted frames)

| Axis | OneClient | Notes |
| :--- | :--- | :--- |
| Canvas | Near-black, blue-tinted (`#0B0D10`–`#0E1014`) | surfaces `#14171C`, `#171A20` |
| Hero | Full-bleed key art, heavy top + bottom scrim | content floats over art |
| Accent | Single electric indigo, `#254BFF` (their shipped accent value) | used for primary CTA, active nav, toggles, chart bars, focus |
| Secondary CTA | Dark `#1A1C22` + 1px hairline, white text | sits beside primary, same height |
| Borders | `rgba(255,255,255,.06–.10)` hairlines | no drop shadows on cards |
| Radii | cards 12–16px, buttons 8–10px, toggles full pill, avatars 6px | consistent, not uniform |
| Display type | 44–56px semibold, tight tracking | page titles + card titles |
| Wordmark | uppercase, ~26px, wide tracking, top-left | ours: `VANTAGE` |
| Nav | **top-center** text links, 2px underline on active | 4–5 items, no sidebar |
| Chrome | frameless; bell, gear, avatar, then min/max/close at right | all inline in the header |
| Tabs | horizontal bar with underline indicator | Overview / Logs / Mods / Settings |
| Cards | 16:9 art, badge pill top-left, title overlay bottom-left | art carries the card |
| Stats | 5-up row of bordered tiles, label 13px, value 28–32px | numbers are the hero |
| Charts | flat accent bars, hairline gridlines, muted axis | no gradients, no glow |
| Settings | left sidebar w/ grouped small-caps headers, right rows: label + 44px description + right-aligned control | primary "Save" right-aligned |
| Providers | segmented control with brand logos (Modrinth green `#00AF5C`, CurseForge orange `#F16436`) | brand colour is the only exception to the accent rule |
| Catalogue | 3-col grid, blurred dominant-colour art wash, pagination chips w/ accent outline | |
| In-game HUD panel | 360px right-side inspector, sectioned (Position / Scale / Background / Appearance / Visibility), pill toggles, blue "Reset" | mirrors our HUD Studio |
| Extras | theme presets (dark/light × glass/vanilla) + arbitrary accent colour | optional, see §5 |

The overall gesture: **art-forward, dark, high-contrast type, one loud colour,
generous spacing, controls flat and quiet.** That is the opposite of Vantage's
current uniform obsidian-with-hairlines restraint — that is the point.

---

## 4. What must survive — the reason anyone installs this

Give every one of these a first-class home in the new IA. If a feature has no
place on screen, the redesign has failed, even if it looks perfect.

| Feature | Where it must be visible |
| :--- | :--- |
| **Crash Doctor** | a real surface, not a toast: diagnosis + one-click fix on Console and after a failed launch |
| **Preflight Guard** | status strip on Home before Launch (JRE, RAM, loader, mod conflicts) |
| **Time-Machine** | timeline/rollback entry point (Settings → Advanced, or profile detail) |
| **Vantage Bundles** | share/import affordance with `VNT-XXXX` codes |
| **HUD Studio** | desktop editor + explicit parity with the in-game `Right Shift` overlay |
| **Auto-profiles** | rule chips on the profile (server address / version → preset) |
| **Safe log export** | redaction is the default path, not an option buried in a menu |

Preserve existing behaviour: preview mode (`lib/ipc.ts` fixtures) must still
render every screen in a plain browser, and every command/event in
`docs/architecture.md` must still be reachable from the UI.

---

## 5. What you may change

- Token schema entirely — new names, new categories (e.g. `accent`, `surface`,
  `hero`, `motion`, `elevation`, `state`), new type ramp. Old token names may die.
- Navigation model: the 68px icon rail may become a top nav, sidebar, palette, or
  hybrid. Keep `data-tauri-drag-region` working and the window controls reachable.
- Information architecture, screen count, density, radii, shadows, motion.
- Optional (say if you skip): theme presets + custom accent. If you add them,
  persist via the `settings` table and a new typed command — not `localStorage`.

If you want something the backend does not expose, **add the command** and
regenerate bindings. Do not fake data in the UI while claiming it works.

---

## 6. Gates — stop at each one

**Gate 1 — Direction (no screen code).**
Write `docs/design-direction.md` containing:
1. One paragraph of intent.
2. The proposed token schema v2, with a value for every token.
3. The new guardrail rules replacing AGENTS §3 (each checkable).
4. Type ramp (5–7 steps, with the pairings actually used).
5. Palette proof: contrast ratios for body/label/disabled text on each surface.
6. **Two** specimen screens at 1200×827 and 1024×640 — Home and Versions —
   rendered as static HTML using the *real* generated tokens, screenshotted.
7. An explicit "borrowed / rejected" table: what you took from OneClient, what
   you refused and why (licence, CSP, performance, taste).
8. The hero-art strategy from §3a.

Then **stop and ask for approval.** Do not proceed on silence.

**Gate 2 — Token migration.** Land `design-tokens.json` v2, run
`cargo xtask tokens`, `grep -r "var(--" apps/desktop/src` and fix every dead
reference, `cargo xtask verify-codegen`.

**Gate 3 — Screens, one per commit**, in this order: Home → Versions → HUD
Studio → Console → Settings. Each commit: code + deleted dead components +
screenshot of the running app + notes on what the old screen did that this one
must not lose.

**Gate 4 — Docs.** Rewrite `docs/design-system.md` and AGENTS §3 to match what
shipped. Update `docs/architecture.md` §4 (screens/IPC table) and the README
feature table if wording changed. Run the full §7 checklist.

---

## 7. Verification (every gate)

```powershell
cargo xtask verify-codegen
cargo xtask check-deps
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
pnpm --filter @vantage/desktop typecheck
pnpm --filter @vantage/desktop vite:build
```

Plus, for every screen you touch:

- [ ] renders in preview mode (`pnpm preview:ui`) with fixtures, no Tauri
- [ ] no raw `#hex` / `rgba(` / `px` radius / `px` font-size in `.tsx`
      (`grep -rE "#[0-9a-fA-F]{3,8}|rgba?\(" apps/desktop/src --include=*.tsx` → empty)
- [ ] at 1200×827 **and** 1024×640: nothing clipped, no horizontal scroll
- [ ] every dynamic number uses mono + `tabular-nums`
- [ ] visible keyboard focus on every interactive element
- [ ] contrast ≥ 4.5:1 for body text, ≥ 3:1 for large text and control borders
- [ ] reduced-motion honoured; no animation > 200ms on a nav change
- [ ] `dist/` total image weight < 1.5 MB
- [ ] `launch_profile` still launches vanilla 1.8.9 from the new UI

---

## 8. Traps that already burned this repo

1. **Vite 8's lock is project-wide.** One dev server at a time. If `pnpm dev`
   fails with a lock error, something still owns port 1420 — kill it, don't
   start a second one. `pnpm preview:ui` (port 4173, static) is safe alongside.
2. **Never bulk-edit with PowerShell text replacement.** It has corrupted UTF-8
   twice here (`—`, `·`). Use editor tools; verify non-ASCII survives.
3. **specta rc.29** has no `#[specta::specta]`; it rejects `usize` in exported
   DTOs. Use `u32`/`u64` and `specta::Type`.
4. **Tailwind 4 + tokens**: only the generated CSS vars exist; a typo'd
   `var(--foo)` fails silently as transparent. Grep after every rename.
5. **Native classifier jars** — if launch breaks after your change, check the
   launch path first, not the CSS.
6. **Deleting a command's UI** does not delete the command. Keep the IPC surface
   intact even if a screen no longer calls it.

---

## 9. Reporting

Per gate, report in this shape:

```
GATE n — <name>
Changed:   files / tokens / commands
Deleted:   components and tokens removed (and what replaced them)
Evidence:  screenshots at 1200×827 and 1024×640
Checks:    the §7 commands, with pass/fail
Risks:     what might look wrong on a 1080p laptop or a 4K display
Ask:       the one decision you want a human to make
```

Do not report a screen as done without a screenshot of it rendering real data.
If you cannot make something work, say so plainly and leave the old behaviour in
place — a working ugly screen beats a broken beautiful one.
