# Vantage Desktop (Tauri v2 + React 19)

The launcher shell. Everything user-visible lives here; every decision that matters lives in
`crates/*` and `shared/design-tokens/design-tokens.json`.

## Commands

| Command | Purpose |
| :--- | :--- |
| `pnpm dev` (repo root) | Tauri dev window; spawns Vite on `127.0.0.1:1420`. |
| `pnpm preview:ui` (repo root) | Builds `dist` and serves it on `127.0.0.1:4173` — runs alongside `pnpm dev`. |
| `pnpm --filter @vantage/desktop typecheck` | `tsc --noEmit`. |
| `pnpm --filter @vantage/desktop build` | Production bundle in `dist/`. |
| `pnpm --filter @vantage/desktop test` | Vitest fixture/helper and component smoke tests. |
| `pnpm --filter @vantage/desktop visual` | Playwright Chrome visual-regression tests for every screen at `1200×827` and `1024×640` (use `visual:update` after an intentional UI change). |
| `pnpm --filter @vantage/desktop tauri build` | Release Windows build plus NSIS and MSI installers under `target/release/bundle/`. Run `cargo xtask agent`, `hud`, and `config` first so the bundled resources are current. |
| `cargo xtask tokens` | Regenerate `src/styles/tokens.generated.css`. |
| `cargo xtask bindings` | Regenerate `src/lib/bindings.generated.ts`. |
| `pnpm --filter @vantage/desktop icons` | Rebuild the Aperture V PNG/ICO set. |

## Layout

```text
src/
├── App.tsx                    # shell state, launch flow, diagnosis routing, toasts
├── components/
│   ├── TopHeader.tsx          # 56px frameless top-center nav, utility chrome, window controls
│   ├── AccountsMenu.tsx       # Radix popover (offline + keyring-backed MSA slot)
│   ├── HeroBackdrop.tsx       # era-keyed procedural hero backdrop (zero raw colors/assets)
│   ├── HudCanvas.tsx          # 8px magnetic canvas, 9-point anchors, drag + arrow nudge
│   ├── LaunchButton.tsx       # split electric-indigo CTA with in-place progress
│   ├── BrandMark.tsx          # Aperture V emblem + uppercase VANTAGE wordmark
│   └── common.tsx             # Pill, Avatar, Toggle, SliderRow, CheckRow, StatTile
├── screens/                   # Home, Versions, HUD Studio, Console, Settings
├── lib/
│   ├── ipc.ts                 # the only module that touches generated bindings
│   ├── types.ts               # local mirrors of the Rust DTOs
│   ├── fixtures.ts            # browser-preview data (never used in Tauri)
│   ├── labels.ts              # era / loader / HUD labels
│   └── bindings.generated.ts  # generated — never hand-edit
└── styles/app.css             # Cinematic Surface v2 rules built on tokens.generated.css
```

## Rules that keep it looking intentional

1. **Never hardcode a colour, radius or size.** Use `var(--token)`. Edit
   `shared/design-tokens/design-tokens.json` and run `cargo xtask tokens`.
2. **One cobalt CTA per screen.** Everything else is `--bg-surface-hover` + hairline borders.
3. **Max two elevation layers.** No card-in-card-in-card.
4. **Numbers use the mono stack** (`tabular-nums`) — FPS, ping, RAM, versions, share codes.
5. **Raw `invoke` is banned.** Add a command in `src-tauri/src/lib.rs`, run
   `cargo xtask bindings`, and call it from `src/lib/ipc.ts`.

## Browser preview

`lib/ipc.ts` detects `__TAURI_INTERNALS__`. Outside Tauri it serves fixtures that mirror the
Rust seeds exactly, and simulates `launch://progress`, so the UI is fully clickable in a
plain browser. No fixture data is used at runtime in the packaged app.

## Window chrome

The window is frameless (`decorations: false`). Dragging is handled by
`data-tauri-drag-region` on the top bar; minimize/maximize/close call
`@tauri-apps/api/window` and are gated by `src-tauri/capabilities/default.json`.

## CSP

`tauri.conf.json` ships a strict CSP: local assets, inline styles (Tailwind/tokens),
`ipc:` + `http://ipc.localhost` for commands, and the dev websocket only on
`127.0.0.1:1420`. Nothing else is reachable from the webview.
