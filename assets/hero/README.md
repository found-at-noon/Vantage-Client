# Hero art — shot card

Everything here produces the full-bleed background behind Home and the profile
cards. Source captures are raw in-game screenshots; `scripts/hero.ps1` grades
them into three widths under `apps/desktop/public/hero/`.

**Licence:** see `NOTICE.md`. These images are *not* MIT — they are Minecraft
imagery used under the Minecraft Usage Guidelines.

## The rule

Compose for the layout, not for beauty. Three zones must stay quiet:

| Zone | Reserved for | Needs |
| :--- | :--- | :--- |
| Top ~120px | wordmark, nav, window controls | sky or smooth gradient |
| Bottom-left ~30% | version name | dark, low-detail ground |
| Bottom ~200px | profile cards | falls off softly, no detail |

A frame with detail everywhere is worse than a plain one with negative space.

## Capture settings

| Setting | Value |
| :--- | :--- |
| Window | 2560×1440, OS scaling 100% |
| Render distance | 12–16 chunks |
| FOV | 80 |
| GUI scale | 2 |
| Time | `/time set 23000` (sunrise) |
| Weather | `/weather clear` |

## Go backlit

Minecraft yaw is clockwise from south: `0` = south, `90` = west, `180` = north,
`270` = east. The sun rises in the east.

Facing **east at sunrise** (yaw `270`) gives a glowing sky, rim-lit terrain and a
naturally dark foreground — which is exactly where the version title sits.
Front-lit looks flat and fights the scrim.

```mcfunction
/gamemode spectator
/time set 23000
/weather clear
/gamerule doDaylightCycle false
/tp @s <x> <y> <z> 270 -4
```

`/tp` takes yaw and pitch, so every camera angle is reproducible without touching
the mouse. That is the whole trick.

Then: `F1` (hide HUD + hand in spectator), `F2` (screenshot).

## Shot list

Shoot one, grade it, look at it. Only then shoot the rest.

1. `dawn-valley` — river crossing the lower third, village silhouette right third.
2. `rain-spruce` — dusk, `/weather rain`, cool tones, atmospheric.
3. `nether-glow` — nether portal at night, high contrast, reads at card size.
4. `ocean-sun` — wide water, sun behind, maximum negative space.
5. `snow-peaks` — low sun, clean and minimal.
6. `legacy-plains` — 1.8.9, deliberately older-looking, era card.

Record each in `shots.json` so it can be re-shot after a game update moves the
terrain.

## Workflow

1. Capture to `instances/<profile>/screenshots/`, or copy into `assets/hero/raw/`.
2. Grade:

   ```powershell
   pwsh -File scripts\hero.ps1 -Latest   # newest screenshot from instances/
   pwsh -File scripts\hero.ps1 -Input assets\hero\raw\dawn-valley.png -Id dawn-valley
   ```

3. Outputs land in `apps/desktop/public/hero/`, named
   `<id>-2560.webp`, `<id>-1600.webp`, `<id>-800.webp`.

Do not bake the scrim into the image. It lives in CSS as a token so it can tint
toward the active profile's accent.
