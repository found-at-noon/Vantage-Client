import * as Tabs from "@radix-ui/react-tabs";
import { Check, Download, History, RotateCcw, Search, Share2, Star } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { api } from "../lib/ipc";
import { eraLabels, eraTone, hudLabels } from "../lib/labels";
import type { LoaderKind, McEra, PreflightReport, ProfileSummary, ShareCodeResult, VersionRow } from "../lib/types";
import { CheckRow, Pill, Toggle } from "../components/common";

interface Props {
  versions: VersionRow[];
  profiles: ProfileSummary[];
  onLaunch: (mcVersion: string) => void;
  onInstall: (version: string) => void;
  onNotify: (message: string) => void;
}

type EraFilter = "all" | McEra;

const eras: Array<{ value: EraFilter; label: string }> = [
  { value: "all", label: "All" },
  { value: "modern", label: "Modern 1.20+" },
  { value: "classic", label: "Classic 1.13–1.19" },
  { value: "legacy_pvp", label: "Legacy PvP 1.7–1.12" },
  { value: "snapshot", label: "Snapshots" },
];

const loaderChoices: Array<{ value: LoaderKind; label: string }> = [
  { value: "vantage_core", label: "Vantage Core" },
  { value: "fabric", label: "Fabric" },
  { value: "forge", label: "Forge" },
  { value: "neo_forge", label: "NeoForge" },
  { value: "quilt", label: "Quilt" },
];

const sampleMods = [
  { name: "Sodium", version: "0.6.13", enabled: true, category: "Performance" },
  { name: "Iris Shaders", version: "1.9.2", enabled: true, category: "Visuals" },
  { name: "Mod Menu", version: "11.0.3", enabled: true, category: "Utility" },
  { name: "Lithium", version: "0.14.1", enabled: true, category: "Performance" },
  { name: "Zoomify", version: "2.14.0", enabled: false, category: "Utility" },
];

const timeline = [
  { label: "Mod update · Sodium 0.6.9 → 0.6.13", when: "2 hours ago", reason: "Before mod update" },
  { label: "HUD preset switched · Minimal PvP", when: "Yesterday", reason: "Before HUD edit" },
  { label: "Loader upgraded · Fabric 0.16.9", when: "4 days ago", reason: "Before loader change" },
];

export function VersionsScreen({ versions, profiles, onLaunch, onInstall, onNotify }: Props) {
  const [query, setQuery] = useState("");
  const [era, setEra] = useState<EraFilter>("all");
  const [selectedId, setSelectedId] = useState<string>(versions[0]?.id ?? "1.21.4");
  const [loader, setLoader] = useState<LoaderKind>("vantage_core");
  const [report, setReport] = useState<PreflightReport | null>(null);
  const [shareCode, setShareCode] = useState("VNT-84K2");
  const [shareResult, setShareResult] = useState<ShareCodeResult | null>(null);
  const [mods, setMods] = useState(sampleMods);

  const filtered = useMemo(() => {
    const needle = query.trim().toLowerCase();
    return versions.filter((version) => {
      const matchesEra = era === "all" || version.era === era;
      const matchesQuery =
        needle.length === 0 ||
        version.id.toLowerCase().includes(needle) ||
        version.runtime.toLowerCase().includes(needle);
      return matchesEra && matchesQuery;
    });
  }, [versions, query, era]);

  const selected = versions.find((version) => version.id === selectedId) ?? versions[0];
  const modCount = profiles.find((profile) => profile.mcVersion === selected?.id)?.modCount ?? 0;

  useEffect(() => {
    if (!selected) return;
    let alive = true;
    setReport(null);
    void api.preflight(selected.id, 6, modCount).then((next) => {
      if (alive) setReport(next);
    });
    return () => {
      alive = false;
    };
  }, [selected, modCount]);

  useEffect(() => {
    let alive = true;
    void api.validateShareCode(shareCode).then((next) => {
      if (alive) setShareResult(next);
    });
    return () => {
      alive = false;
    };
  }, [shareCode]);

  const installed = filtered.filter((version) => version.installed);
  const all = filtered.filter((version) => !version.installed);

  return (
    <div className="screen-inner">
      <div className="screen-head">
        <div>
          <h1 className="screen-title">Versions &amp; profiles</h1>
          <p className="screen-sub">
            Every Minecraft release from 1.7.10 to 1.21.4 · isolated JREs · {versions.length} versions indexed
          </p>
        </div>
        <div className="screen-head-actions">
          <button
            type="button"
            className="btn"
            onClick={() => onNotify("Bundle import expects a .vantage file or a VNT-XXXX code")}
          >
            <Share2 size={14} /> Import bundle
          </button>
          <button
            type="button"
            className="btn btn-primary"
            onClick={() => onNotify(`New profile on ${selected?.id ?? "1.21.4"} created (snapshot #43)`) }
          >
            New profile
          </button>
        </div>
      </div>

      <div className="split">
        <section className="card list-panel" aria-label="Minecraft versions">
          <div className="p-3 flex flex-col gap-3 border-b border-[var(--border-subtle)]">
            <label className="search">
              <Search size={14} />
              <input
                value={query}
                onChange={(event) => setQuery(event.target.value)}
                placeholder="Search versions, runtimes, loaders…"
                aria-label="Search versions"
              />
              <span className="kbd">/</span>
            </label>
            <div className="chip-row">
              {eras.map((option) => (
                <button
                  key={option.value}
                  type="button"
                  className="chip"
                  aria-pressed={era === option.value}
                  onClick={() => setEra(option.value)}
                >
                  {option.label}
                </button>
              ))}
            </div>
          </div>

          <div className="list-scroll">
            {installed.length > 0 ? (
              <>
                <div className="group-head">
                  <span className="eyebrow">Installed</span>
                  <span className="num text-[11px] text-[var(--text-tertiary)]">{installed.length}</span>
                </div>
                {installed.map((version) => (
                  <VersionRowItem
                    key={version.id}
                    version={version}
                    selected={version.id === selected?.id}
                    onSelect={() => setSelectedId(version.id)}
                  />
                ))}
              </>
            ) : null}

            <div className="group-head">
              <span className="eyebrow">All releases</span>
              <span className="num text-[11px] text-[var(--text-tertiary)]">{all.length}</span>
            </div>
            {all.map((version) => (
              <VersionRowItem
                key={version.id}
                version={version}
                selected={version.id === selected?.id}
                onSelect={() => setSelectedId(version.id)}
              />
            ))}

            {filtered.length === 0 ? (
              <div className="p-6 text-center row-sub">No versions match “{query}”.</div>
            ) : null}
          </div>
        </section>

        {selected ? (
          <aside className="card inspector" aria-label="Version inspector">
            <div className="p-4 border-b border-[var(--border-subtle)]">
              <div className="flex items-center gap-2">
                <span className="mono text-[16px] font-semibold">{selected.id}</span>
                <Pill tone={eraTone(selected.era)}>{eraLabels[selected.era]}</Pill>
                {selected.installed ? (
                  <Pill tone="ready" dot>
                    Installed
                  </Pill>
                ) : (
                  <Pill>Not installed</Pill>
                )}
              </div>
              <div className="row-sub mt-1">
                Released {selected.released} · {hudLabels[selected.hud]}
              </div>
            </div>

            <Tabs.Root defaultValue="overview" className="flex flex-col min-h-0 flex-1">
              <div className="px-4 pt-3">
                <Tabs.List className="tabs">
                  <Tabs.Trigger value="overview" className="tab">
                    Overview
                  </Tabs.Trigger>
                  <Tabs.Trigger value="mods" className="tab">
                    Mods
                  </Tabs.Trigger>
                  <Tabs.Trigger value="history" className="tab">
                    History
                  </Tabs.Trigger>
                </Tabs.List>
              </div>

              <div className="inspector-scroll">
                <Tabs.Content value="overview">
                  <div className="section-label">
                    <span className="eyebrow">Runtime</span>
                  </div>
                  <div className="kv">
                    <span className="k">Java</span>
                    <span className="v">{selected.runtime}</span>
                  </div>
                  <div className="kv">
                    <span className="k">Isolation</span>
                    <span className="v">Temurin {selected.javaMajor} · verified</span>
                  </div>
                  <div className="kv">
                    <span className="k">HUD support</span>
                    <span className="v">{hudLabels[selected.hud]}</span>
                  </div>
                  <div className="kv">
                    <span className="k">OpenGL path</span>
                    <span className="v">
                      {selected.era === "legacy_pvp" ? "2.1 fallback" : "3.3+ core"}
                    </span>
                  </div>

                  <div className="section-label">
                    <span className="eyebrow">Mod loader</span>
                  </div>
                  <div className="chip-row">
                    {loaderChoices.map((choice) => (
                      <button
                        key={choice.value}
                        type="button"
                        className="chip"
                        aria-pressed={loader === choice.value}
                        disabled={!selected.loaders.includes(choice.value)}
                        onClick={() => {
                          setLoader(choice.value);
                          onNotify(`${choice.label} selected for ${selected.id} (snapshot #44)`);
                        }}
                        style={
                          selected.loaders.includes(choice.value)
                            ? undefined
                            : { opacity: 0.35, pointerEvents: "none" }
                        }
                      >
                        {choice.label}
                      </button>
                    ))}
                  </div>

                  <div className="section-label">
                    <span className="eyebrow">Preflight</span>
                    <span className="ml-auto">
                      {report ? (
                        <Pill tone={report.canLaunch ? "ready" : "error"} dot>
                          {report.score}%
                        </Pill>
                      ) : (
                        <Pill>…</Pill>
                      )}
                    </span>
                  </div>
                  {report ? (
                    report.checks.map((check) => (
                      <CheckRow key={check.id} state={check.state} label={check.label} detail={check.detail} />
                    ))
                  ) : (
                    <div className="row-sub py-3">Validating…</div>
                  )}

                  <div className="mt-4 flex flex-col gap-2">
                    <button
                      type="button"
                      className="btn w-full"
                      onClick={() => onInstall(selected.id)}
                    >
                      <Download size={14} /> {selected.installed ? "Re-verify assets" : "Install version"}
                    </button>
                  </div>
                </Tabs.Content>

                <Tabs.Content value="mods">
                  <div className="flex items-center gap-2 mb-2">
                    <span className="eyebrow">Mods</span>
                    <Pill>{mods.filter((mod) => mod.enabled).length} enabled</Pill>
                    <span className="ml-auto row-sub">2 updates available</span>
                  </div>
                  {mods.map((mod) => (
                    <div key={mod.name} className="row">
                      <div className="flex-1 min-w-0">
                        <div className="row-title">{mod.name}</div>
                        <div className="row-sub num">
                          {mod.version} · {mod.category}
                        </div>
                      </div>
                      <Toggle
                        label={`Toggle ${mod.name}`}
                        checked={mod.enabled}
                        onCheckedChange={(next) =>
                          setMods((current) =>
                            current.map((item) =>
                              item.name === mod.name ? { ...item, enabled: next } : item,
                            ),
                          )
                        }
                      />
                    </div>
                  ))}
                  <div className="row-sub mt-3">
                    Every toggle creates a Time-Machine snapshot first.
                  </div>
                </Tabs.Content>

                <Tabs.Content value="history">
                  <div className="flex items-center gap-2 mb-2">
                    <History size={13} className="text-[var(--text-tertiary)]" />
                    <span className="eyebrow">Time machine</span>
                    <Pill tone="teal">20 retained</Pill>
                  </div>
                  <div className="timeline">
                    {timeline.map((item, index) => (
                      <div key={item.label} className="timeline-item" data-latest={index === 0}>
                        <div className="row-title">{item.label}</div>
                        <div className="row-sub">
                          {item.reason} · {item.when}
                        </div>
                        <button
                          type="button"
                          className="btn btn-sm mt-2"
                          onClick={() => onNotify(`Restored snapshot: ${item.label}`)}
                        >
                          <RotateCcw size={12} /> Restore
                        </button>
                      </div>
                    ))}
                  </div>
                </Tabs.Content>
              </div>
            </Tabs.Root>

            <div className="p-4 border-t border-[var(--border-subtle)]">
              <button
                type="button"
                className="btn btn-primary w-full h-9 mb-3"
                onClick={() => onLaunch(selected.id)}
              >
                Launch {selected.id} · {selected.runtime}
              </button>
              <label className="eyebrow block mb-2">Share bundle</label>
              <div className="flex items-center gap-2">
                <input
                  className="input flex-1 mono uppercase"
                  value={shareCode}
                  onChange={(event) => setShareCode(event.target.value)}
                  aria-label="Vantage share code"
                  spellCheck={false}
                />
                <Pill tone={shareResult?.valid ? "ready" : "warn"} dot>
                  {shareResult?.valid ? "Valid" : "Check"}
                </Pill>
              </div>
              <div className="row-sub mt-2 mono">
                {shareResult?.normalized ?? "VNT-—"} · manifests only, never JARs
              </div>
            </div>
          </aside>
        ) : null}
      </div>
    </div>
  );
}

function VersionRowItem({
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
      className="version-row"
      data-selected={selected}
      aria-selected={selected}
      onClick={onSelect}
    >
      <span className="v-id">{version.id}</span>
      <Pill tone={eraTone(version.era)}>{eraLabels[version.era]}</Pill>
      <span className="v-sub">{version.runtime}</span>
      <span className="ml-auto flex items-center gap-2">
        <span className="v-sub mono">{version.released}</span>
        {version.installed ? <Check size={13} className="text-[var(--status-ready-fg)]" /> : null}
        {version.pinned ? <Star size={12} className="text-[var(--text-tertiary)]" /> : null}
      </span>
    </button>
  );
}
