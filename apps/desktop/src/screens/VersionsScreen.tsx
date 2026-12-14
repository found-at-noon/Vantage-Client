import * as Tabs from "@radix-ui/react-tabs";
import { Download, History, Play, RotateCcw, Search, Share2 } from "lucide-react";
import { useEffect, useMemo, useRef, useState, type ChangeEvent } from "react";
import { CheckRow, Pill, Segmented, Toggle } from "../components/common";
import { api } from "../lib/ipc";
import { eraLabels, eraTone, hudLabels } from "../lib/labels";
import type {
  LoaderKind,
  McEra,
  PerformancePresetStatus,
  PreflightReport,
  ProfileSummary,
  RendererPreference,
  RendererStatus,
  ShareCodeResult,
  SnapshotSummary,
  VersionRow,
} from "../lib/types";

interface Props {
  versions: VersionRow[];
  profiles: ProfileSummary[];
  onLaunch: (mcVersion: string) => void;
  onInstall: (version: string) => void;
  onProfileRestored: () => void;
  onProfileImported: (profile: ProfileSummary) => void;
  onNotify: (message: string) => void;
}

type Provider = "vantage" | "modrinth" | "curseforge";
type EraFilter = "all" | McEra;

const eras: Array<{ value: EraFilter; label: string }> = [
  { value: "all", label: "All" },
  { value: "modern", label: "Modern 1.20+" },
  { value: "classic", label: "Classic" },
  { value: "legacy_pvp", label: "Legacy PvP" },
  { value: "snapshot", label: "Snapshots" },
];

const loaderChoices: Array<{ value: LoaderKind; label: string }> = [
  { value: "vantage_core", label: "Vantage Core" },
  { value: "fabric", label: "Fabric" },
  { value: "ornithe", label: "Ornithe" },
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

const PAGE_SIZE = 6;

export function VersionsScreen({
  versions,
  profiles,
  onLaunch,
  onInstall,
  onProfileRestored,
  onProfileImported,
  onNotify,
}: Props) {
  const importInput = useRef<HTMLInputElement>(null);
  const [provider, setProvider] = useState<Provider>("vantage");
  const [query, setQuery] = useState("");
  const [era, setEra] = useState<EraFilter>("all");
  const [page, setPage] = useState(1);
  const [selectedId, setSelectedId] = useState<string>(
    versions.find((item) => item.id === "1.8.9")?.id ?? versions[0]?.id ?? "1.8.9",
  );
  const [loader, setLoader] = useState<LoaderKind>("vantage_core");
  const [report, setReport] = useState<PreflightReport | null>(null);
  const [shareCode, setShareCode] = useState("VNT-84K2");
  const [shareResult, setShareResult] = useState<ShareCodeResult | null>(null);
  const [mods, setMods] = useState(sampleMods);
  const [snapshots, setSnapshots] = useState<SnapshotSummary[]>([]);
  const [snapshotsLoading, setSnapshotsLoading] = useState(false);
  const [rendererStatus, setRendererStatus] = useState<RendererStatus | null>(null);
  const [presetStatus, setPresetStatus] = useState<PerformancePresetStatus | null>(null);
  const [presetBusy, setPresetBusy] = useState(false);
  const [argentumStatus, setArgentumStatus] = useState<PerformancePresetStatus | null>(null);
  const [argentumBusy, setArgentumBusy] = useState(false);

  const filtered = useMemo(() => {
    const needle = query.trim().toLowerCase();
    return versions
      .filter((version) => {
        const matchesEra = era === "all" || version.era === era;
        const matchesQuery =
          needle.length === 0 ||
          version.id.toLowerCase().includes(needle) ||
          version.runtime.toLowerCase().includes(needle);
        return matchesEra && matchesQuery;
      })
      .sort((a, b) => Number(b.installed) - Number(a.installed));
  }, [versions, query, era]);

  const totalPages = Math.max(1, Math.ceil(filtered.length / PAGE_SIZE));

  useEffect(() => {
    setPage(1);
  }, [provider, query, era]);

  const safePage = Math.min(page, totalPages);
  const paged = filtered.slice((safePage - 1) * PAGE_SIZE, safePage * PAGE_SIZE);

  const selected = versions.find((version) => version.id === selectedId) ?? versions[0];
  const modCount = profiles.find((profile) => profile.mcVersion === selected?.id)?.modCount ?? 0;
  const selectedProfile =
    profiles.find((profile) => profile.mcVersion === selected?.id) ?? null;
  const selectedProfileId = selectedProfile?.id ?? null;
  const selectedRenderer = selectedProfile?.renderer ?? "auto";
  const selectedLoader = selectedProfile?.loader ?? "vanilla";
  const selectedRuntime =
    selectedProfile?.loader === "ornithe" ? "Temurin 25" : (selected?.runtime ?? "Temurin");
  const ornitheProfile =
    profiles.find(
      (profile) => profile.mcVersion === "1.8.9" && profile.loader === "ornithe",
    ) ?? null;

  const loadSnapshots = () => {
    if (!selectedProfileId) {
      setSnapshots([]);
      return;
    }
    void api.listSnapshots(selectedProfileId).then(setSnapshots);
  };

  useEffect(() => {
    if (!selectedProfileId) {
      setSnapshots([]);
      return;
    }
    let alive = true;
    setSnapshotsLoading(true);
    void api
      .listSnapshots(selectedProfileId)
      .then((list) => {
        if (alive) setSnapshots(list);
      })
      .finally(() => {
        if (alive) setSnapshotsLoading(false);
      });
    return () => {
      alive = false;
    };
  }, [selectedProfileId]);

  useEffect(() => {
    if (!selected) return;
    let alive = true;
    setReport(null);
    void api.preflight(selected.id, 4, modCount, selectedLoader).then((next) => {
      if (alive) setReport(next);
    });
    return () => {
      alive = false;
    };
  }, [selected, modCount, selectedLoader]);

  useEffect(() => {
    if (!selected) return;
    let alive = true;
    void api
      .rendererStatus(selected.id, selectedLoader, selectedRenderer)
      .then((next) => {
        if (alive) setRendererStatus(next);
      });
    return () => {
      alive = false;
    };
  }, [selected, selectedLoader, selectedRenderer]);

  useEffect(() => {
    if (!selectedProfileId) {
      setPresetStatus(null);
      return;
    }
    let alive = true;
    void api.performancePresetStatus(selectedProfileId).then((next) => {
      if (alive) setPresetStatus(next);
    });
    return () => {
      alive = false;
    };
  }, [selectedProfileId]);

  useEffect(() => {
    if (!ornitheProfile) {
      setArgentumStatus(null);
      return;
    }
    let alive = true;
    void api.performancePresetStatus(ornitheProfile.id).then((next) => {
      if (alive) setArgentumStatus(next);
    });
    return () => {
      alive = false;
    };
  }, [ornitheProfile]);

  const installArgentum = () => {
    if (argentumBusy) return;
    setArgentumBusy(true);
    const profilePromise = ornitheProfile
      ? Promise.resolve(ornitheProfile)
      : api.createOrnitheProfile();
    void profilePromise
      .then((profile) => api.installArgentumPreset(profile.id))
      .then((status) => {
        setArgentumStatus(status);
        onProfileRestored();
        onNotify("Argentum installed · launch Hypixel 1.8.9 · Argentum from Home");
      })
      .catch((err: unknown) =>
        onNotify(err instanceof Error ? err.message : "Argentum install failed"),
      )
      .finally(() => setArgentumBusy(false));
  };

  const removeArgentum = () => {
    if (!ornitheProfile || argentumBusy) return;
    setArgentumBusy(true);
    void api
      .removePerformancePreset(ornitheProfile.id)
      .then(() => {
        setArgentumStatus(null);
        onProfileRestored();
        onNotify("Argentum removed");
      })
      .catch((err: unknown) =>
        onNotify(err instanceof Error ? err.message : "Argentum removal failed"),
      )
      .finally(() => setArgentumBusy(false));
  };

  const applyPreset = (next: "none" | "performance") => {
    if (!selectedProfile) {
      onNotify("No profile exists for this version yet");
      return;
    }
    if (presetBusy) return;
    const current = presetStatus?.preset === "performance" && presetStatus.active ? "performance" : "none";
    if (next === current) return;

    setPresetBusy(true);
    const action =
      next === "performance"
        ? api.installPerformancePreset(selectedProfile.id)
        : api.removePerformancePreset(selectedProfile.id);
    void action
      .then((result) => {
        setPresetStatus(next === "performance" ? (result as PerformancePresetStatus) : null);
        onProfileRestored();
        onNotify(
          next === "performance"
            ? "Performance preset installed · Sodium + Lithium + FerriteCore + Krypton"
            : "Performance preset removed",
        );
      })
      .catch((err: unknown) =>
        onNotify(err instanceof Error ? err.message : "Performance preset change failed"),
      )
      .finally(() => setPresetBusy(false));
  };

  useEffect(() => {
    let alive = true;
    void api.validateShareCode(shareCode).then((next) => {
      if (alive) setShareResult(next);
    });
    return () => {
      alive = false;
    };
  }, [shareCode]);

  const exportBundle = () => {
    if (!selectedProfile) {
      onNotify("No profile exists for this version yet");
      return;
    }
    void api
      .exportBundle(selectedProfile.id)
      .then(({ code, json }) => {
        setShareCode(code);
        const blob = new Blob([json], { type: "application/json" });
        const url = URL.createObjectURL(blob);
        const link = document.createElement("a");
        link.href = url;
        link.download = `${code}.vantage`;
        document.body.appendChild(link);
        link.click();
        link.remove();
        window.setTimeout(() => URL.revokeObjectURL(url), 0);
        onNotify(`Exported ${code}`);
      })
      .catch((err: unknown) =>
        onNotify(err instanceof Error ? err.message : "Bundle export failed"),
      );
  };

  const importBundleFile = (event: ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    event.target.value = "";
    if (!file) return;
    void file
      .text()
      .then((json) => api.importBundle(json))
      .then((profile) => {
        onProfileRestored();
        onProfileImported(profile);
        onNotify(`Imported ${profile.name}`);
      })
      .catch((err: unknown) =>
        onNotify(err instanceof Error ? err.message : "Bundle import failed"),
      );
  };

  return (
    <div className="page-wrap">
      <input
        ref={importInput}
        type="file"
        accept=".vantage,application/json"
        className="hidden"
        onChange={importBundleFile}
      />
      <div className="page-header">
        <div>
          <h1 className="page-title">Versions &amp; Profiles</h1>
          <p className="page-sub">
            Mojang's full release and snapshot catalogue · popular versions first · isolated Temurin runtimes
          </p>
        </div>
        <div className="chip-row">
          <button
            type="button"
            className="btn btn--sm"
            onClick={() => importInput.current?.click()}
          >
            <Share2 size={14} /> Import bundle
          </button>
          <button
            type="button"
            className="btn btn--primary btn--sm"
            onClick={() => onNotify(`Created profile on ${selected?.id ?? "1.8.9"}`)}
          >
            + New Profile
          </button>
        </div>
      </div>

      {/* Provider segmented bar + Era chips + Search */}
      <div className="filter-bar">
        <div className="provider-seg" role="group" aria-label="Content provider">
          <button
            type="button"
            className="provider-btn"
            aria-pressed={provider === "vantage"}
            onClick={() => setProvider("vantage")}
          >
            <span className="provider-dot provider-dot--vantage" aria-hidden="true" />
            Vantage
          </button>
          <button
            type="button"
            className="provider-btn"
            aria-pressed={provider === "modrinth"}
            onClick={() => {
              setProvider("modrinth");
              onNotify("Modrinth metadata resolver active");
            }}
          >
            <span className="provider-dot provider-dot--modrinth" aria-hidden="true" />
            Modrinth
          </button>
          <button
            type="button"
            className="provider-btn"
            aria-pressed={provider === "curseforge"}
            onClick={() => {
              setProvider("curseforge");
              onNotify("CurseForge manifest resolver active");
            }}
          >
            <span className="provider-dot provider-dot--curseforge" aria-hidden="true" />
            CurseForge
          </button>
        </div>

        <div className="chip-row" role="group" aria-label="Minecraft era filter">
          {eras.map((option) => (
            <button
              key={option.value}
              type="button"
              className="chip"
              aria-pressed={era === option.value}
              onClick={() => {
                setEra(option.value);
                setPage(1);
              }}
            >
              {option.label}
            </button>
          ))}
        </div>

        <label className="search-field ml-auto min-w-48">
          <Search size={14} />
          <input
            value={query}
            onChange={(event) => {
              setQuery(event.target.value);
              setPage(1);
            }}
            placeholder="Search 1.8.9, Temurin…"
            aria-label="Search Minecraft versions"
          />
        </label>
      </div>

      <div className="versions-grid">
        {/* Left: 3-column 16:9 Art-Wash Release Catalogue */}
        <div>
          <div className="catalogue-grid">
            {paged.map((version) => {
              const isSelected = version.id === selected?.id;
              return (
                <button
                  key={version.id}
                  type="button"
                  className="art-card"
                  data-selected={isSelected}
                  onClick={() => setSelectedId(version.id)}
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
            })}
          </div>

          {filtered.length === 0 ? (
            <div className="flat-card card-body row-sub text-center mt-3">
              No versions match “{query}”.
            </div>
          ) : null}

          <nav className="pagination" aria-label="Catalogue pages">
            <button
              type="button"
              className="page-chip"
              disabled={safePage <= 1}
              onClick={() => setPage(1)}
            >
              First
            </button>
            <button
              type="button"
              className="page-chip"
              disabled={safePage <= 1}
              onClick={() => setPage(safePage - 1)}
            >
              ← Prev
            </button>
            <span className="page-status mono" aria-live="polite">
              Page {safePage} / {totalPages}
            </span>
            <button
              type="button"
              className="page-chip"
              disabled={safePage >= totalPages}
              onClick={() => setPage(safePage + 1)}
            >
              Next →
            </button>
            <button
              type="button"
              className="page-chip"
              disabled={safePage >= totalPages}
              onClick={() => setPage(totalPages)}
            >
              Last
            </button>
          </nav>
        </div>

        {/* Right: Sticky 360px Detail Inspector */}
        {selected ? (
          <aside className="inspector" aria-label="Version inspector">
            <div className="inspector-head">
              <div className="chip-row">
                <strong className="section-title mono">{selected.id}</strong>
                <Pill tone={eraTone(selected.era)}>{eraLabels[selected.era]}</Pill>
                {selected.installed ? (
                  <Pill tone="ready" dot>
                    Installed
                  </Pill>
                ) : (
                  <Pill>Available</Pill>
                )}
              </div>
              <div className="row-sub mt-1">
                Released {selected.released} · {hudLabels[selected.hud]}
              </div>
            </div>

            <Tabs.Root defaultValue="overview" className="flex flex-col min-h-0">
              <Tabs.List className="underline-tabs">
                <Tabs.Trigger value="overview" className="underline-tab">
                  Overview
                </Tabs.Trigger>
                <Tabs.Trigger value="mods" className="underline-tab">
                  Mods
                </Tabs.Trigger>
                <Tabs.Trigger value="snapshots" className="underline-tab">
                  Snapshots
                </Tabs.Trigger>
                <Tabs.Trigger value="share" className="underline-tab">
                  Share
                </Tabs.Trigger>
              </Tabs.List>

              <div className="inspector-body">
                <Tabs.Content value="overview" className="flex flex-col gap-4">
                  <div>
                    <div className="kv-row">
                      <span className="kv-k">Isolated Runtime</span>
                      <span className="kv-v mono">{selectedRuntime}</span>
                    </div>
                    <div className="kv-row">
                      <span className="kv-k">Renderer</span>
                      <span className="kv-v mono">
                        {rendererStatus?.resolved === "vulkan"
                          ? "Vulkan (VulkanMod)"
                          : `OpenGL · ${selected.era === "legacy_pvp" ? "2.1 fallback" : "3.3+ core"}`}
                      </span>
                    </div>
                    <div className="kv-row">
                      <span className="kv-k">Auto-Profile Rule</span>
                      <span className="kv-v mono">
                        {selected.era === "legacy_pvp" ? "*.hypixel.net → PvP" : "Default → Survival"}
                      </span>
                    </div>
                  </div>

                  <div>
                    <div className="eyebrow mb-2">Mod Loader</div>
                    <div className="chip-row">
                      {loaderChoices.map((choice) => {
                        const supported = selected.loaders.includes(choice.value);
                        return (
                          <button
                            key={choice.value}
                            type="button"
                            className="chip"
                            aria-pressed={loader === choice.value}
                            disabled={!supported}
                            onClick={() => {
                              setLoader(choice.value);
                              onNotify(`${choice.label} selected for ${selected.id}`);
                            }}
                          >
                            {choice.label}
                          </button>
                        );
                      })}
                    </div>
                  </div>

                  <div>
                    <div className="flex items-center justify-between mb-1">
                      <span className="eyebrow">Renderer</span>
                      {rendererStatus ? (
                        <Pill
                          tone={rendererStatus.resolved === "vulkan" ? "ready" : "guide"}
                          dot
                          mono
                        >
                          {rendererStatus.resolved === "vulkan" ? "Vulkan" : "OpenGL"}
                        </Pill>
                      ) : null}
                    </div>
                    <Segmented<RendererPreference>
                      options={[
                        { value: "auto", label: "Auto" },
                        { value: "vulkan", label: "Vulkan" },
                        { value: "opengl", label: "OpenGL" },
                      ]}
                      value={selectedRenderer}
                      onChange={(next) => {
                        if (!selectedProfile) {
                          onNotify("No profile exists for this version yet");
                          return;
                        }
                        void api
                          .setProfileRenderer(selectedProfile.id, next)
                          .then(() => {
                            onProfileRestored();
                            return api.rendererStatus(
                              selected.id,
                              selectedProfile.loader,
                              next,
                            );
                          })
                          .then(setRendererStatus)
                          .catch((err: unknown) =>
                            onNotify(
                              err instanceof Error ? err.message : "Renderer update failed",
                            ),
                          );
                      }}
                    />
                    <div className="row-sub mt-1">
                      {selectedProfile
                        ? (rendererStatus?.note ?? "Checking Vulkan support…")
                        : "Create a profile to choose a renderer."}
                    </div>
                  </div>

                  {selectedProfile?.loader === "fabric" ? (
                    <div>
                      <div className="flex items-center justify-between mb-1">
                        <span className="eyebrow">Performance preset</span>
                        {presetStatus ? (
                          <Pill tone={presetStatus.active ? "ready" : "guide"} dot mono>
                            {presetStatus.active ? "Active" : "Inactive"}
                          </Pill>
                        ) : (
                          <Pill>Optional</Pill>
                        )}
                      </div>
                      <Segmented<"none" | "performance">
                        options={[
                          { value: "none", label: "None" },
                          { value: "performance", label: "Sodium" },
                        ]}
                        value={presetStatus ? "performance" : "none"}
                        onChange={applyPreset}
                      />
                      <div className="row-sub mt-1">
                        Sodium + Lithium + FerriteCore + Krypton for Fabric. Uses OpenGL, so it
                        replaces VulkanMod while active.
                        {presetStatus && !presetStatus.active
                          ? " Currently inactive because Vulkan is selected."
                          : ""}
                      </div>
                    </div>
                  ) : null}

                  {selected.id === "1.8.9" ? (
                    <div>
                      <div className="flex items-center justify-between mb-1">
                        <span className="eyebrow">Argentum (Ornithe)</span>
                        {argentumStatus ? (
                          <Pill tone={argentumStatus.active ? "ready" : "guide"} dot mono>
                            {argentumStatus.active ? "Active" : "Inactive"}
                          </Pill>
                        ) : (
                          <Pill>Legacy FPS</Pill>
                        )}
                      </div>
                      <div className="row-sub">
                        Celeritas renderer for 1.8.9 with 2–5× reported FPS. All Rights Reserved;
                        downloaded from Modrinth on demand. Runs on Temurin 25.
                      </div>
                      <div className="chip-row mt-2">
                        <button
                          type="button"
                          className="btn btn--sm"
                          disabled={argentumBusy}
                          onClick={installArgentum}
                        >
                          {ornitheProfile
                            ? argentumStatus?.active
                              ? "Reinstall Argentum"
                              : "Install Argentum"
                            : "Create Argentum profile"}
                        </button>
                        {argentumStatus ? (
                          <button
                            type="button"
                            className="btn btn--ghost btn--sm"
                            disabled={argentumBusy}
                            onClick={removeArgentum}
                          >
                            Remove
                          </button>
                        ) : null}
                      </div>
                      <div className="row-sub mt-1">
                        Creates a separate “Hypixel 1.8.9 · Argentum” profile. Vanilla 1.8.9 stays
                        untouched.
                      </div>
                    </div>
                  ) : null}

                  <div>
                    <div className="flex items-center justify-between mb-1">
                      <span className="eyebrow">Preflight Guard</span>
                      {report ? (
                        <Pill tone={report.canLaunch ? "ready" : "error"} dot mono>
                          {report.score}%
                        </Pill>
                      ) : (
                        <Pill>…</Pill>
                      )}
                    </div>
                    {report ? (
                      report.checks.slice(0, 3).map((check) => (
                        <CheckRow
                          key={check.id}
                          state={check.state}
                          label={check.label}
                          detail={check.detail}
                        />
                      ))
                    ) : (
                      <div className="row-sub">Validating runtime &amp; mod matrix…</div>
                    )}
                  </div>
                </Tabs.Content>

                <Tabs.Content value="mods" className="flex flex-col gap-2">
                  <div className="flex items-center justify-between">
                    <span className="eyebrow">Installed Mods</span>
                    <Pill mono>{mods.filter((mod) => mod.enabled).length} active</Pill>
                  </div>
                  {mods.map((mod) => (
                    <div key={mod.name} className="module-row">
                      <div className="min-w-0">
                        <div className="row-title">{mod.name}</div>
                        <div className="row-sub mono">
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
                  <div className="row-sub">Every mod toggle writes a Time-Machine snapshot first.</div>
                </Tabs.Content>

                <Tabs.Content value="snapshots" className="flex flex-col gap-3">
                  <div className="flex items-center justify-between">
                    <span className="eyebrow inline-flex items-center gap-1.5">
                      <History size={12} /> Time-Machine
                    </span>
                    <div className="chip-row">
                      <Pill tone="guide">20 retained</Pill>
                      <button
                        type="button"
                        className="btn btn--sm"
                        disabled={!selectedProfileId}
                        onClick={() => {
                          if (!selectedProfileId) return;
                          void api
                            .createSnapshot(selectedProfileId, "Manual snapshot")
                            .then((snapshot) => {
                              onNotify(`Snapshot #${snapshot.id} captured`);
                              loadSnapshots();
                            })
                            .catch((err: unknown) =>
                              onNotify(err instanceof Error ? err.message : "Snapshot failed"),
                            );
                        }}
                      >
                        Snapshot now
                      </button>
                    </div>
                  </div>

                  {!selectedProfileId ? (
                    <div className="row-sub">No profile exists for this version yet.</div>
                  ) : snapshots.length > 0 ? (
                    <div className="timeline">
                      {snapshots.map((snapshot, index) => (
                        <div key={snapshot.id} className="timeline-item" data-latest={index === 0}>
                          <div className="row-title">{snapshot.reason}</div>
                          <div className="row-sub mono">
                            {new Date(snapshot.createdAt * 1000).toLocaleString()} ·{" "}
                            {Math.max(1, Math.round(snapshot.sizeBytes / 1024))} KB
                          </div>
                          <button
                            type="button"
                            className="btn btn--sm mt-2"
                            onClick={() => {
                              void api
                                .restoreSnapshot(snapshot.id)
                                .then(() => {
                                  onNotify(`Restored: ${snapshot.reason}`);
                                  onProfileRestored();
                                  loadSnapshots();
                                })
                                .catch((err: unknown) =>
                                  onNotify(err instanceof Error ? err.message : "Restore failed"),
                                );
                            }}
                          >
                            <RotateCcw size={12} /> Rollback
                          </button>
                        </div>
                      ))}
                    </div>
                  ) : (
                    <div className="row-sub">
                      {snapshotsLoading ? "Loading snapshots…" : "No snapshots yet."}
                    </div>
                  )}

                  <div className="row-sub">
                    Captures profile settings and the HUD layout. Instance files and mods are not included yet.
                  </div>
                </Tabs.Content>

                <Tabs.Content value="share" className="flex flex-col gap-3">
                  <div className="eyebrow">Vantage Bundle (Zero JARs)</div>
                  <p className="row-sub">
                    Exports version, loader, Modrinth/CurseForge hashes, and HUD layout. Never bundles copyrighted JARs.
                  </p>
                  <div className="flex items-center gap-2">
                    <input
                      className="input flex-1 mono uppercase"
                      value={shareCode}
                      onChange={(event) => setShareCode(event.target.value)}
                      aria-label="Vantage bundle share code"
                      spellCheck={false}
                    />
                    <Pill tone={shareResult?.valid ? "ready" : "warn"} dot>
                      {shareResult?.valid ? "Valid" : "Check"}
                    </Pill>
                  </div>
                  <div className="row-sub mono">
                    Code: {shareResult?.normalized ?? "VNT-—"}
                  </div>
                  <div className="chip-row">
                    <button
                      type="button"
                      className="btn btn--primary btn--sm"
                      disabled={!selectedProfile}
                      onClick={exportBundle}
                    >
                      Export .vantage
                    </button>
                    <button
                      type="button"
                      className="btn btn--sm"
                      onClick={() => importInput.current?.click()}
                    >
                      Import .vantage
                    </button>
                  </div>
                  <div className="row-sub">
                    The code identifies the bundle. Share the `.vantage` file itself — it contains
                    profile settings, HUD layout and mod hashes, never JARs.
                  </div>
                </Tabs.Content>
              </div>
            </Tabs.Root>

            <div className="inspector-foot">
              <button
                type="button"
                className="btn btn--primary w-full"
                onClick={() => onLaunch(selected.id)}
              >
                <Play size={14} fill="currentColor" strokeWidth={0} />
                Launch {selected.id} · {selectedRuntime}
              </button>
              <button
                type="button"
                className="btn btn--sm w-full"
                onClick={() => onInstall(selected.id)}
              >
                <Download size={13} /> {selected.installed ? "Re-verify assets" : "Install version"}
              </button>
            </div>
          </aside>
        ) : null}
      </div>
    </div>
  );
}
