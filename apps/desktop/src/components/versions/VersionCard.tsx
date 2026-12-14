import { Pill } from "../common";
import { eraLabels, eraTone, hudLabels } from "../../lib/labels";
import type { VersionRow } from "../../lib/types";

export function VersionCard({
  version,
  selected,
  onSelect,
}: {
  version: VersionRow;
  selected: boolean;
  onSelect: () => void;
}) {
  return (
    <button
      type="button"
      className="art-card"
      data-selected={selected}
      onClick={onSelect}
    >
      <div className={`art-card-wash art-card-wash--${version.era}`} />
      <div className="art-card-scrim" />
      <div className="art-card-top">
        <Pill tone={eraTone(version.era)}>{eraLabels[version.era]}</Pill>
        {version.installed ? (
          <Pill tone="ready" dot>
            Installed
          </Pill>
        ) : (
          <Pill>Available</Pill>
        )}
      </div>
      <div className="art-card-bottom">
        <h3 className="art-card-title mono">{version.id}</h3>
        <div className="art-card-sub mono">
          {version.runtime} · {hudLabels[version.hud]}
        </div>
      </div>
    </button>
  );
}
