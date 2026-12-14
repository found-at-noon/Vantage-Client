import type { InstanceMod } from "../../lib/types";
import { Pill } from "../common";

export function ModsPanel({
  mods,
  loading,
}: {
  mods: InstanceMod[];
  loading: boolean;
}) {
  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-center justify-between">
        <span className="eyebrow">Installed Mods</span>
        <Pill mono>{mods.filter((mod) => mod.enabled).length} active</Pill>
      </div>
      {mods.length > 0 ? (
        mods.map((mod) => (
          <div key={`${mod.enabled}-${mod.filename}`} className="module-row">
            <div className="min-w-0">
              <div className="row-title mono">{mod.filename}</div>
              <div className="row-sub">
                {mod.managed ? "Managed by a Vantage preset" : "User-installed"}
              </div>
            </div>
            <div className="chip-row">
              <Pill tone={mod.managed ? "guide" : "neutral"}>
                {mod.managed ? "Managed" : "External"}
              </Pill>
              <Pill tone={mod.enabled ? "ready" : "neutral"} dot>
                {mod.enabled ? "Enabled" : "Disabled"}
              </Pill>
            </div>
          </div>
        ))
      ) : (
        <div className="row-sub">
          {loading ? "Loading mods…" : "No mods in this instance yet."}
        </div>
      )}
      <div className="row-sub">
        Managed presets are tracked by Vantage. Manual per-mod toggles are not implemented yet.
      </div>
    </div>
  );
}
