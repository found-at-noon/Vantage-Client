export function BundleSharePanel({
  shareCode,
  canExport,
  onExport,
  onCopy,
  onImport,
}: {
  shareCode: string;
  canExport: boolean;
  onExport: () => void;
  onCopy: () => void;
  onImport: () => void;
}) {
  return (
    <div className="flex flex-col gap-3">
      <div className="eyebrow">Vantage Bundle (Zero JARs)</div>
      <p className="row-sub">
        Exports version, loader, mod hashes and HUD layout. Managed and user-installed jars are
        re-downloaded from Modrinth on first launch and SHA-1 verified; never bundles JARs.
      </p>
      <div className="flex items-center justify-between gap-2">
        <span className="row-sub mono">{shareCode || "Export to generate a bundle ID"}</span>
        <button
          type="button"
          className="btn btn--sm"
          disabled={!shareCode}
          onClick={onCopy}
        >
          Copy code
        </button>
      </div>
      <div className="chip-row">
        <button
          type="button"
          className="btn btn--primary btn--sm"
          disabled={!canExport}
          onClick={onExport}
        >
          Export .vantage
        </button>
        <button type="button" className="btn btn--sm" onClick={onImport}>
          Import .vantage
        </button>
      </div>
      <div className="row-sub">
        The code identifies the bundle. Share the `.vantage` file itself — it contains profile
        settings, HUD layout and mod hashes, never JARs. User-installed jars that are not
        published on Modrinth must be copied manually.
      </div>
    </div>
  );
}
