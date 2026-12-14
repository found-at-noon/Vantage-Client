import type { HudSupport, LoaderKind, McEra } from "./types";

export const eraLabels: Record<McEra, string> = {
  legacy_pvp: "Legacy PvP",
  classic: "Classic",
  modern: "Modern",
  snapshot: "Snapshot",
};

export const loaderLabels: Record<LoaderKind, string> = {
  vantage_core: "Vantage Core",
  fabric: "Fabric",
  neo_forge: "NeoForge",
  forge: "Forge",
  quilt: "Quilt",
  vanilla: "Vanilla",
};

export const hudLabels: Record<HudSupport, string> = {
  full: "Full HUD",
  core: "Core HUD",
  none: "No HUD",
};

/** Era is a design decision, not a colour: legacy gets the violet tag only. */
export function eraTone(era: McEra): "legacy" | "neutral" {
  return era === "legacy_pvp" ? "legacy" : "neutral";
}
