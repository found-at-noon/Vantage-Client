import * as Tabs from "@radix-ui/react-tabs";
import { Download, History, Play, RefreshCw, RotateCcw, Search, Share2 } from "lucide-react";
import { useEffect, useMemo, useRef, useState, type ChangeEvent } from "react";
import { CheckRow, Pill, Segmented } from "../components/common";
import { BundleSharePanel } from "../components/versions/BundleSharePanel";
import { CataloguePagination } from "../components/versions/CataloguePagination";
import { ModsPanel } from "../components/versions/ModsPanel";
import { ProfilesPanel } from "../components/versions/ProfilesPanel";
import { VersionCard } from "../components/versions/VersionCard";
import { downloadBundle } from "../lib/bundles";
import { api } from "../lib/ipc";
import { eraLabels, eraTone, hudLabels, loaderLabels } from "../lib/labels";
import type {
  AutoProfileRule,
  InstanceMod,
  LoaderKind,
  McEra,
  PerformancePresetStatus,
  PreflightReport,
  ProfileSummary,
  RendererPreference,
  RendererStatus,
  SnapshotSummary,
  VersionRow,
} from "../lib/types";

interface Props {
  versions: VersionRow[];
  profiles: ProfileSummary[];
  activeProfileId: string | null;
  snapshotRetention: number;
  onVersionsRefreshed: (versions: VersionRow[]) => void;
  onLaunch: (profileId: string) => void;
  onInstall: (version: string) => void;
  onSelectProfile: (profileId: string) => void;
  onProfileDeleted: (profileId: string) => void;
  onProfileRestored: () => void;
  onProfileImported: (profile: ProfileSummary) => void;
  onNotify: (message: string) => void;
}

type EraFilter = "all" | McEra;

const eras: Array<{ value: EraFilter; label: string }> = [
  { value: "all", label: "All" },
  { value: "modern", label: "Modern 1.20+" },
  { value: "classic", label: "Classic" },
  { value: "legacy_pvp", label: "Legacy PvP" },
  { value: "snapshot", label: "Snapshots" },
];

const PAGE_SIZE = 6;

const baseLoaders: LoaderKind[] = [
  "vantage_core",
  "fabric",
  "ornithe",
  "vanilla",
  "forge",
];
const modernLoaders: LoaderKind[] = ["neo_forge"];

function launchableLoaders(version: VersionRow): LoaderKind[] {
  return version.loaders.filter((kind) => {
    if (baseLoaders.includes(kind)) return true;
    return version.era === "modern" && modernLoaders.includes(kind);
  });
}

function parseVersionParts(version: string): number[] | null {
  const core = version.trim().split(/[- +]/)[0];
  if (!core) return null;
  const parts = core.split(".").map((part) => Number.parseInt(part, 10));
  return parts.some((part) => Number.isNaN(part)) ? null : parts;
}

function versionLe(left: string, right: string): boolean {
  const leftParts = parseVersionParts(left);
  const rightParts = parseVersionParts(right);
  if (!leftParts || !rightParts) return false;
  const length = Math.max(leftParts.length, rightParts.length);
  for (let index = 0; index < length; index += 1) {
    const a = leftParts[index] ?? 0;
    const b = rightParts[index] ?? 0;
    if (a !== b) return a < b;
  }
  return true;
}

function launchRuleFor(
  rules: AutoProfileRule[],
  mcVersion: string,
  loader: LoaderKind,
): AutoProfileRule | null {
  return (
    rules.find((rule) => {
      if (!rule.enabled) return false;
      if (rule.triggerKind === "version_max") return versionLe(mcVersion, rule.triggerValue);
      if (rule.triggerKind === "loader") return rule.triggerValue === loader;
      return rule.triggerKind === "default";
    }) ?? null
  );
}

function ruleDescription(rule: AutoProfileRule): string {
  if (rule.triggerKind === "version_max") return `Minecraft ≤ ${rule.triggerValue}`;
  if (rule.triggerKind === "loader") return `loader ${rule.triggerValue}`;
  return "default rule";
}

function defaultLoader(version: VersionRow): LoaderKind {
  if (version.era === "legacy_pvp" && version.loaders.includes("vantage_core")) {
    return "vantage_core";
  }
  if (version.loaders.includes("fabric")) return "fabric";
  if (version.loaders.includes("ornithe")) return "ornithe";
  if (version.loaders.includes("vantage_core")) return "vantage_core";
  return "vanilla";
}

export function VersionsScreen({
  versions,
  profiles,
  activeProfileId,
  snapshotRetention,
  onVersionsRefreshed,
  onLaunch,
  onInstall,
  onSelectProfile,
  onProfileDeleted,
  onProfileRestored,
  onProfileImported,
  onNotify,
}: Props) {
  const importInput = useRef<HTMLInputElement>(null);
  const [refreshing, setRefreshing] = useState(false);
  const [autoRules, setAutoRules] = useState<AutoProfileRule[]>([]);
  const [query, setQuery] = useState("");
  const [era, setEra] = useState<EraFilter>("all");
  const [page, setPage] = useState(1);
  const [selectedId, setSelectedId] = useState<string>(
    versions.find((item) => item.id === "1.8.9")?.id ?? versions[0]?.id ?? "1.8.9",
  );
  const [report, setReport] = useState<PreflightReport | null>(null);
  const [shareCode, setShareCode] = useState("");
  const [modFiles, setModFiles] = useState<InstanceMod[]>([]);
  const [modsLoading, setModsLoading] = useState(false);
  const [modBusyFile, setModBusyFile] = useState<string | null>(null);
  const [newProfileOpen, setNewProfileOpen] = useState(false);
  const [newProfileName, setNewProfileName] = useState("");
  const [newProfileLoader, setNewProfileLoader] = useState<LoaderKind>("vanilla");
  const [inspectedProfileId, setInspectedProfileId] = useState<string | null>(null);
  const [snapshots, setSnapshots] = useState<SnapshotSummary[]>([]);
  const [snapshotsLoading, setSnapshotsLoading] = useState(false);
  const [rendererStatus, setRendererStatus] = useState<RendererStatus | null>(null);
  const [presetStatus, setPresetStatus] = useState<PerformancePresetStatus | null>(null);
  const [presetBusy, setPresetBusy] = useState(false);
  const [argentumStatus, setArgentumStatus] = useState<PerformancePresetStatus | null>(null);
  const [argentumBusy, setArgentumBusy] = useState(false);
  const [legacyPerfBusy, setLegacyPerfBusy] = useState(false);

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
  }, [query, era]);

  useEffect(() => {
    setNewProfileOpen(false);
  }, [selectedId]);

  const safePage = Math.min(page, totalPages);
  const paged = filtered.slice((safePage - 1) * PAGE_SIZE, safePage * PAGE_SIZE);

  const selected = versions.find((version) => version.id === selectedId) ?? versions[0];
  const versionProfiles = useMemo(
    () =>
      selected ? profiles.filter((profile) => profile.mcVersion === selected.id) : [],
    [profiles, selected],
  );
  const selectedProfile =
    versionProfiles.find((profile) => profile.id === inspectedProfileId) ??
    versionProfiles.find((profile) => profile.id === activeProfileId) ??
    versionProfiles[0] ??
    null;
  const selectedProfileId = selectedProfile?.id ?? null;
  const modCount = selectedProfile?.modCount ?? 0;
  const selectedRenderer = selectedProfile?.renderer ?? "auto";
  const selectedLoader = selectedProfile?.loader ?? "vanilla";
  const selectedRuntime =
    selectedProfile?.runtime ?? selected?.runtime ?? "Temurin";
  const ornitheProfile =
    profiles.find(
      (profile) => profile.mcVersion === "1.8.9" && profile.loader === "ornithe",
    ) ?? null;
  const draftRam = selectedProfile?.ramGb ?? (selected?.era === "legacy_pvp" ? 2 : 4);
  const launchRule = selected
    ? launchRuleFor(
        autoRules,
        selectedProfile?.mcVersion ?? selected.id,
        selectedProfile?.loader ?? defaultLoader(selected),
      )
    : null;

  useEffect(() => {
    let alive = true;
    void api
      .autoProfiles()
      .then((state) => {
        if (alive) setAutoRules(state.rules);
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, []);

  const refreshCatalogue = () => {
    if (refreshing) return;
    setRefreshing(true);
    void api
      .refreshVersions()
      .then((next) => {
        onVersionsRefreshed(next);
        onNotify(`Version catalogue refreshed · ${next.length} versions`);
      })
      .catch((err: unknown) =>
        onNotify(
          err instanceof Error ? err.message : "Could not refresh the version catalogue",
        ),
      )
      .finally(() => setRefreshing(false));
  };

  const loadSnapshots = () => {
    if (!selectedProfileId) {
      setSnapshots([]);
      return;
    }
    void api.listSnapshots(selectedProfileId).then(setSnapshots).catch(() => {});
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
      .catch(() => {
        if (alive) setSnapshots([]);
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
    void api
      .preflightDraft(selected.id, draftRam, modCount, selectedLoader)
      .then((next) => {
        if (alive) setReport(next);
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [selected, draftRam, modCount, selectedLoader]);

  useEffect(() => {
    if (!selected) return;
    let alive = true;
    void api
      .rendererStatus(selected.id, selectedLoader, selectedRenderer)
      .then((next) => {
        if (alive) setRendererStatus(next);
      })
      .catch(() => {});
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
    void api
      .performancePresetStatus(selectedProfileId)
      .then((next) => {
        if (alive) setPresetStatus(next);
      })
      .catch(() => {});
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
    void api
      .performancePresetStatus(ornitheProfile.id)
      .then((next) => {
        if (alive) setArgentumStatus(next);
      })
      .catch(() => {});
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
        refreshMods();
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
        refreshMods();
        onProfileRestored();
        onNotify("Argentum removed");
      })
      .catch((err: unknown) =>
        onNotify(err instanceof Error ? err.message : "Argentum removal failed"),
      )
      .finally(() => setArgentumBusy(false));
  };

  type PresetChoice = "none" | "performance" | "performance-vulkan";
  const currentPreset: PresetChoice =
    presetStatus?.active !== true
      ? "none"
      : presetStatus.preset === "performance-vulkan"
        ? "performance-vulkan"
        : "performance";

  const applyLegacyPerformance = () => {
    if (!selectedProfile || legacyPerfBusy) return;
    setLegacyPerfBusy(true);
    void api
      .apply189Performance(selectedProfile.id)
      .then((files) => {
        onNotify(
          files > 0
            ? `1.8.9 performance settings applied (${files} ${files === 1 ? "file" : "files"} updated)`
            : "1.8.9 performance settings already active",
        );
        loadSnapshots();
      })
      .catch((err: unknown) =>
        onNotify(err instanceof Error ? err.message : "Could not apply 1.8.9 performance settings"),
      )
      .finally(() => setLegacyPerfBusy(false));
  };

  const applyPreset = (next: PresetChoice) => {
    if (!selectedProfile) {
      onNotify("No profile exists for this version yet");
      return;
    }
    if (presetBusy) return;
    if (next === currentPreset) return;

    setPresetBusy(true);
    const action =
      next === "performance"
        ? api.installPerformancePreset(selectedProfile.id)
        : next === "performance-vulkan"
          ? api.installPerformanceVulkanPreset(selectedProfile.id)
          : api.removePerformancePreset(selectedProfile.id);
    void action
      .then((result) => {
        setPresetStatus(next === "none" ? null : (result as PerformancePresetStatus));
        refreshMods();
        onProfileRestored();
        onNotify(
          next === "performance"
            ? "Performance preset installed — Sodium performance stack"
            : next === "performance-vulkan"
              ? "Vulkan performance preset installed — Sodium + Polydium"
              : "Performance preset removed",
        );
      })
      .catch((err: unknown) =>
        onNotify(err instanceof Error ? err.message : "Performance preset change failed"),
      )
      .finally(() => setPresetBusy(false));
  };

  useEffect(() => {
    if (!selectedProfileId) {
      setModFiles([]);
      return;
    }
    let alive = true;
    setModsLoading(true);
    void api
      .listMods(selectedProfileId)
      .then((next) => {
        if (alive) setModFiles(next);
      })
      .catch(() => {})
      .finally(() => {
        if (alive) setModsLoading(false);
      });
    return () => {
      alive = false;
    };
  }, [selectedProfileId]);

  const refreshMods = () => {
    if (!selectedProfileId) {
      setModFiles([]);
      return;
    }
    void api.listMods(selectedProfileId).then(setModFiles).catch(() => {});
  };

  const toggleMod = (mod: InstanceMod) => {
    if (!selectedProfileId || modBusyFile !== null) return;
    setModBusyFile(mod.filename);
    const nextEnabled = !mod.enabled;
    void api
      .setModEnabled(selectedProfileId, mod.filename, nextEnabled)
      .then(() => {
        refreshMods();
        onProfileRestored();
        onNotify(`${nextEnabled ? "Enabled" : "Disabled"} ${mod.filename}`);
      })
      .catch((err: unknown) =>
        onNotify(err instanceof Error ? err.message : "Could not change the mod state"),
      )
      .finally(() => setModBusyFile(null));
  };

  const copyBundleCode = () => {
    if (!shareCode) return;
    void navigator.clipboard
      .writeText(shareCode)
      .then(() => onNotify("Bundle code copied"))
      .catch(() => onNotify("Could not copy the bundle code"));
  };

  const createProfile = () => {
    if (!selected) return;
    void api
      .createProfile(selected.id, newProfileLoader, newProfileName)
      .then((profile) => {
        setNewProfileOpen(false);
        onProfileRestored();
        onProfileImported(profile);
        onNotify(`Created ${profile.name}`);
      })
      .catch((err: unknown) =>
        onNotify(err instanceof Error ? err.message : "Profile creation failed"),
      );
  };

  const openNewProfile = () => {
    if (!selected) return;
    const loader = defaultLoader(selected);
    setNewProfileLoader(loader);
    setNewProfileName(`${selected.id} ${loaderLabels[loader]}`);
    setNewProfileOpen(true);
  };

  const selectVersion = (versionId: string) => {
    setSelectedId(versionId);
    setInspectedProfileId(null);
  };

  const exportBundle = () => {
    if (!selectedProfile) {
      onNotify("No profile exists for this version yet");
      return;
    }
    void api
      .exportBundle(selectedProfile.id)
      .then(({ code, json }) => {
        setShareCode(code);
        downloadBundle(code, json);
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
            disabled={refreshing}
            title="Fetch Mojang's Piston Meta manifest now"
            onClick={refreshCatalogue}
          >
            <RefreshCw size={14} /> {refreshing ? "Refreshing…" : "Refresh catalogue"}
          </button>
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
            onClick={openNewProfile}
          >
            + New Profile
          </button>
        </div>
      </div>

      {newProfileOpen && selected ? (
        <div className="flat-card card-body mb-4 flex flex-col gap-3">
          <div>
            <div className="eyebrow">New profile</div>
            <div className="row-sub">
              Creates a local profile for {selected.id}. Only loaders Vantage can launch are
              available.
            </div>
          </div>
          <input
            className="input"
            value={newProfileName}
            maxLength={80}
            onChange={(event) => setNewProfileName(event.target.value)}
            aria-label="New profile name"
            placeholder="Profile name"
          />
          <div className="chip-row" role="group" aria-label="Profile loader">
            {launchableLoaders(selected).map((kind) => (
              <button
                key={kind}
                type="button"
                className="chip"
                aria-pressed={newProfileLoader === kind}
                onClick={() => setNewProfileLoader(kind)}
              >
                {loaderLabels[kind]}
              </button>
            ))}
          </div>
          <div className="chip-row">
            <button
              type="button"
              className="btn btn--primary btn--sm"
              disabled={!newProfileName.trim()}
              onClick={createProfile}
            >
              Create profile
            </button>
            <button
              type="button"
              className="btn btn--sm"
              onClick={() => setNewProfileOpen(false)}
            >
              Cancel
            </button>
          </div>
        </div>
      ) : null}

      <ProfilesPanel
        profiles={profiles}
        activeProfileId={activeProfileId}
        onSelect={(profileId) => {
          const profile = profiles.find((item) => item.id === profileId);
          onSelectProfile(profileId);
          if (profile && versions.some((version) => version.id === profile.mcVersion)) {
            setSelectedId(profile.mcVersion);
            setInspectedProfileId(profile.id);
          }
        }}
        onDeleted={onProfileDeleted}
        onProfileChanged={onProfileRestored}
        onNotify={onNotify}
      />

      {/* Era chips + Search */}
      <div className="filter-bar">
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
            {paged.map((version) => (
              <VersionCard
                key={version.id}
                version={version}
                selected={version.id === selected?.id}
                onSelect={() => selectVersion(version.id)}
              />
            ))}
          </div>

          {filtered.length === 0 ? (
            <div className="flat-card card-body row-sub text-center mt-3">
              No versions match “{query}”.
            </div>
          ) : null}

          <CataloguePagination
            page={safePage}
            totalPages={totalPages}
            onPage={setPage}
          />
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
              {versionProfiles.length > 1 ? (
                <div className="mt-3">
                  <div className="eyebrow mb-1">Profiles for this version</div>
                  <div className="chip-row" role="group" aria-label="Profiles for this version">
                    {versionProfiles.map((profile) => (
                      <button
                        key={profile.id}
                        type="button"
                        className="chip"
                        aria-pressed={profile.id === selectedProfileId}
                        onClick={() => {
                          setInspectedProfileId(profile.id);
                          onSelectProfile(profile.id);
                        }}
                      >
                        {profile.name}
                        {profile.id === activeProfileId ? " · active" : ""}
                        {profile.installed ? "" : " · not installed"}
                      </button>
                    ))}
                  </div>
                </div>
              ) : (
                <div className="row-sub mt-1">
                  {selectedProfile
                    ? `Profile: ${selectedProfile.name}${selectedProfile.id === activeProfileId ? " · active" : ""}${selectedProfile.installed ? "" : " · not installed"}`
                    : "No profile yet — create one to configure or launch."}
                </div>
              )}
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
                        {launchRule
                          ? `${launchRule.presetName} · ${ruleDescription(launchRule)}`
                          : "No launch rule matches"}
                      </span>
                    </div>
                  </div>

                  <div>
                    <div className="eyebrow mb-2">Launchable loaders</div>
                    <div className="chip-row" role="list" aria-label="Launchable loaders">
                      {launchableLoaders(selected).map((kind) => (
                        <span key={kind} className="chip" role="listitem">
                          {loaderLabels[kind]}
                        </span>
                      ))}
                    </div>
                    <div className="row-sub mt-1">
                      Create a profile to choose a loader. Forge/NeoForge use their official
                      installers; Quilt remains planned.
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
                        {
                          value: "auto",
                          label: "Auto",
                          disabled:
                            presetBusy ||
                            (presetStatus?.active === true),
                          title:
                            presetStatus?.active === true
                              ? "Performance preset manages rendering — set Performance preset to None to change renderer"
                              : undefined,
                        },
                        {
                          value: "vulkan",
                          label: "Vulkan",
                          disabled:
                            presetBusy ||
                            (presetStatus?.active === true),
                          title:
                            presetStatus?.active === true
                              ? "Performance preset manages rendering — set Performance preset to None to change renderer"
                              : undefined,
                        },
                        { value: "opengl", label: "OpenGL" },
                      ]}
                      value={selectedRenderer}
                      onChange={(next) => {
                        if (!selectedProfile) {
                          onNotify("No profile exists for this version yet");
                          return;
                        }
                        if (
                          next !== "opengl" &&
                          (presetBusy ||
                            (presetStatus?.active === true))
                        ) {
                          onNotify(
                            "Performance preset manages rendering — set it to None to change renderer",
                          );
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
                      <Segmented<PresetChoice>
                        options={[
                          { value: "none", label: "None" },
                          { value: "performance", label: "Sodium" },
                          { value: "performance-vulkan", label: "Sodium + Vulkan" },
                        ]}
                        value={currentPreset}
                        onChange={applyPreset}
                      />
                      <div className="row-sub mt-1">
                        {presetBusy
                          ? "Installing preset — resolving, downloading and verifying mods…"
                          : currentPreset === "performance-vulkan"
                            ? "Sodium + Polydium Vulkan stack for Fabric 1.21.11 on Temurin 25 with C2ME, ModernFix and Vantage Config. Polydium owns rendering, so VulkanMod stays disabled while active."
                            : "Sodium performance stack for Fabric. Uses OpenGL, so it replaces VulkanMod while active."}
                        {presetStatus && !presetStatus.active && !presetBusy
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

                  {selected.id === "1.8.9" ? (
                    <div>
                      <div className="flex items-center justify-between mb-1">
                        <span className="eyebrow">1.8.9 performance settings</span>
                      </div>
                      <div className="row-sub">
                        Max FPS video defaults (render distance 8, VBOs, fast graphics, no clouds
                        or entity shadows) plus tuned Argentum biome blending for Ornithe. Keybinds
                        and custom keys stay unchanged.
                      </div>
                      <div className="chip-row mt-2">
                        <button
                          type="button"
                          className="btn btn--ghost btn--sm"
                          disabled={!selectedProfile || legacyPerfBusy}
                          onClick={applyLegacyPerformance}
                        >
                          {legacyPerfBusy ? "Applying…" : "Reapply performance settings"}
                        </button>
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
                  <ModsPanel
                    mods={modFiles}
                    loading={modsLoading}
                    busyFile={modBusyFile}
                    onToggle={toggleMod}
                  />
                </Tabs.Content>

                <Tabs.Content value="snapshots" className="flex flex-col gap-3">
                  <div className="flex items-center justify-between">
                    <span className="eyebrow inline-flex items-center gap-1.5">
                      <History size={12} /> Time-Machine
                    </span>
                    <div className="chip-row">
                      <Pill tone="guide">{snapshotRetention} retained</Pill>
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
                                .then((result) => {
                                  const parts = [
                                    `${result.filesWritten} config files`,
                                    `${result.modsEnabled} enabled / ${result.modsDisabled} disabled mods`,
                                  ];
                                  if (result.extraModsDisabled > 0) {
                                    parts.push(`${result.extraModsDisabled} newer mods moved to mods-disabled`);
                                  }
                                  if (result.missingMods.length > 0) {
                                    parts.push(`${result.missingMods.length} mods missing on disk`);
                                  }
                                  onNotify(
                                    `Restored: ${snapshot.reason} · ${parts.join(" · ")}`,
                                  );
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
                    Captures profile settings, HUD layout, instance configs and mod JARs. Singleplayer
                    worlds/saves are not included.
                  </div>
                </Tabs.Content>

                <Tabs.Content value="share" className="flex flex-col gap-3">
                  <BundleSharePanel
                    shareCode={shareCode}
                    canExport={Boolean(selectedProfile)}
                    onExport={exportBundle}
                    onCopy={copyBundleCode}
                    onImport={() => importInput.current?.click()}
                  />
                </Tabs.Content>
              </div>
            </Tabs.Root>

            <div className="inspector-foot">
              <button
                type="button"
                className="btn btn--primary w-full"
                disabled={!selectedProfile}
                onClick={() => {
                  if (selectedProfile) onLaunch(selectedProfile.id);
                }}
              >
                <Play size={14} fill="currentColor" strokeWidth={0} />
                Launch {selected.id} · {selectedRuntime}
              </button>
              {!selectedProfile ? (
                <div className="row-sub text-center">
                  Create a profile for this version first.
                </div>
              ) : null}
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
