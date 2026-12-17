import { Info, Play, RotateCcw } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { formatDateTime } from "../lib/format";
import { api } from "../lib/ipc";
import { loaderLabels } from "../lib/labels";
import type { BenchmarkRun, BenchmarkState, ProfileSummary } from "../lib/types";
import { Pill, StatTile } from "./common";

interface Props {
  profiles: ProfileSummary[];
  activeProfileId: string;
  refreshKey: number;
  onStartBenchmark: (
    profileId: string,
    label: string,
    sceneId: string | null,
  ) => Promise<void>;
  onProfileRestored: () => void;
  onNotify: (message: string) => void;
}

interface BenchmarkGroup {
  key: string;
  profileId: string;
  profileName: string;
  label: string;
  sceneId: string | null;
  sceneName: string | null;
  mcVersion: string;
  loader: BenchmarkRun["loader"];
  renderer: BenchmarkRun["renderer"];
  javaMajor: number;
  modCount: number;
  runs: BenchmarkRun[];
  validRuns: BenchmarkRun[];
  latestFinishedAt: number;
  contextVaried: boolean;
}

interface MetricStats {
  count: number;
  median: number;
  min: number;
  max: number;
}

interface MetricDefinition {
  id: string;
  label: string;
  digits: number;
  higherIsBetter: boolean;
  get: (run: BenchmarkRun) => number | null;
}

const metrics: MetricDefinition[] = [
  {
    id: "avg",
    label: "Average FPS",
    digits: 1,
    higherIsBetter: true,
    get: (run) => run.avgFps,
  },
  {
    id: "low",
    label: "1% low FPS",
    digits: 1,
    higherIsBetter: true,
    get: (run) => run.p1LowFps,
  },
  {
    id: "peak",
    label: "Peak FPS",
    digits: 1,
    higherIsBetter: true,
    get: (run) => run.peakFps,
  },
  {
    id: "p95",
    label: "95th percentile frame",
    digits: 1,
    higherIsBetter: false,
    get: (run) => run.p95FrameMs,
  },
  {
    id: "p99",
    label: "99th percentile frame",
    digits: 1,
    higherIsBetter: false,
    get: (run) => run.p99FrameMs,
  },
  {
    id: "slow",
    label: "Slow frames (<30 FPS)",
    digits: 2,
    higherIsBetter: false,
    get: (run) => run.slowFramePct,
  },
];

function metricStats(
  runs: BenchmarkRun[],
  get: (run: BenchmarkRun) => number | null,
): MetricStats | null {
  const values = runs
    .map(get)
    .filter((value): value is number => value != null && Number.isFinite(value))
    .sort((left, right) => left - right);
  if (values.length === 0) return null;
  const middle = Math.floor(values.length / 2);
  const median =
    values.length % 2 === 0
      ? ((values[middle - 1] ?? 0) + (values[middle] ?? 0)) / 2
      : (values[middle] ?? 0);
  return {
    count: values.length,
    median,
    min: values[0] ?? 0,
    max: values[values.length - 1] ?? 0,
  };
}

function formatMetric(value: number | null, metric: MetricDefinition): string {
  if (value == null) return "—";
  return value.toFixed(metric.digits);
}

function hasAutomaticOrbit(loader: string | undefined): boolean {
  return loader === "fabric" || loader === "forge" || loader === "neo_forge";
}

function contextLabel(
  run: Pick<BenchmarkRun, "mcVersion" | "loader" | "renderer" | "javaMajor" | "modCount">,
): string {
  const renderer =
    run.renderer === "opengl" ? "OpenGL" : run.renderer === "vulkan" ? "Vulkan" : "Auto";
  return `${run.mcVersion} · ${loaderLabels[run.loader]} · ${renderer} · Java ${run.javaMajor} · ${run.modCount} mods`;
}

export function PerformanceLab({
  profiles,
  activeProfileId,
  refreshKey,
  onStartBenchmark,
  onProfileRestored,
  onNotify,
}: Props) {
  const [state, setState] = useState<BenchmarkState | null>(null);
  const [loading, setLoading] = useState(true);
  const [starting, setStarting] = useState(false);
  const [restoringId, setRestoringId] = useState<number | null>(null);
  const [selectedProfileId, setSelectedProfileId] = useState(activeProfileId);
  const [label, setLabel] = useState("Baseline");
  const [sceneId, setSceneId] = useState<string | null>(null);
  const [compareA, setCompareA] = useState("");
  const [compareB, setCompareB] = useState("");

  const load = (showLoading = true) => {
    if (showLoading) setLoading(true);
    return api
      .benchmarkState()
      .then(setState)
      .catch((error: unknown) =>
        onNotify(
          error instanceof Error ? error.message : "Could not load Performance Lab runs",
        ),
      )
      .finally(() => {
        if (showLoading) setLoading(false);
      });
  };

  useEffect(() => {
    let alive = true;
    setLoading(true);
    void api
      .benchmarkState()
      .then((next) => {
        if (alive) setState(next);
      })
      .catch((error: unknown) => {
        if (alive) {
          onNotify(
            error instanceof Error ? error.message : "Could not load Performance Lab runs",
          );
        }
      })
      .finally(() => {
        if (alive) setLoading(false);
      });
    return () => {
      alive = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [refreshKey]);

  useEffect(() => {
    if (!profiles.some((profile) => profile.id === selectedProfileId)) {
      setSelectedProfileId(activeProfileId || profiles[0]?.id || "");
    }
  }, [activeProfileId, profiles, selectedProfileId]);

  const selectedProfile =
    profiles.find((profile) => profile.id === selectedProfileId) ?? profiles[0] ?? null;
  const availableScenes = (state?.scenes ?? []).filter(
    (scene) => scene.worldVersion === selectedProfile?.mcVersion,
  );
  const supportedVersionsLabel = Array.from(
    new Set((state?.scenes ?? []).map((scene) => scene.worldVersion)),
  ).join(", ");
  const chosenScene =
    sceneId === "manual"
      ? null
      : (availableScenes.find((scene) => scene.id === sceneId) ??
        (sceneId == null ? (availableScenes[0] ?? null) : null));

  const groups = useMemo(() => {
    const map = new Map<string, BenchmarkGroup>();
    const contexts = new Map<string, Set<string>>();
    for (const run of state?.runs ?? []) {
      const key = `${run.profileId}::${run.label}`;
      let group = map.get(key);
      if (!group) {
        group = {
          key,
          profileId: run.profileId,
          profileName: run.profileName,
          label: run.label,
          sceneId: run.sceneId,
          sceneName: run.sceneName,
          mcVersion: run.mcVersion,
          loader: run.loader,
          renderer: run.renderer,
          javaMajor: run.javaMajor,
          modCount: run.modCount,
          runs: [],
          validRuns: [],
          latestFinishedAt: run.finishedAt,
          contextVaried: false,
        };
        map.set(key, group);
        contexts.set(key, new Set());
      }
      group.runs.push(run);
      if (run.exitCode === 0) group.validRuns.push(run);
      if (run.finishedAt > group.latestFinishedAt) group.latestFinishedAt = run.finishedAt;
      contexts
        .get(key)
        ?.add(
          `${run.sceneId ?? "manual"}|${run.mcVersion}|${run.loader}|${run.renderer}|${run.javaMajor}|${run.modCount}`,
        );
    }
    for (const group of map.values()) {
      group.contextVaried = (contexts.get(group.key)?.size ?? 0) > 1;
    }
    return [...map.values()].sort(
      (left, right) => right.latestFinishedAt - left.latestFinishedAt,
    );
  }, [state]);

  const defaultA = groups.length > 1 ? (groups[1]?.key ?? "") : "";
  const defaultB = groups[0]?.key ?? "";
  const groupA =
    groups.find((group) => group.key === compareA) ??
    groups.find((group) => group.key === defaultA) ??
    null;
  const groupB =
    groups.find((group) => group.key === compareB) ??
    groups.find((group) => group.key === defaultB) ??
    null;
  const comparable = Boolean(groupA && groupB && groupA.key !== groupB.key);
  const contextMismatch =
    comparable && groupA && groupB
      ? groupA.profileId !== groupB.profileId ||
        groupA.mcVersion !== groupB.mcVersion ||
        groupA.loader !== groupB.loader ||
        groupA.sceneId !== groupB.sceneId
      : false;
  const onlyGroup = groups.length === 1 ? groups[0] : null;

  const pending = state?.pending ?? null;
  const warmupSeconds = state?.warmupSeconds ?? 10;
  const windowSeconds = state?.windowSeconds ?? 90;
  const runs = state?.runs ?? [];
  const latestRun = runs[0] ?? null;
  const validRuns = runs.filter((run) => run.exitCode === 0);
  const highestPeakRun = (validRuns.length > 0 ? validRuns : runs).reduce<
    BenchmarkRun | null
  >((best, run) => (!best || run.peakFps > best.peakFps ? run : best), null);
  const historyRuns = runs.slice(0, 8);
  const labelSuggestions = Array.from(
    new Set(
      runs
        .filter((run) => run.profileId === selectedProfileId)
        .map((run) => run.label),
    ),
  );

  const comparisonNotes = (() => {
    if (!groupA || !groupB) {
      return "Record two different run labels to compare setups.";
    }
    if (groupA.key === groupB.key) {
      return "Choose two different run labels to compare setups.";
    }
    if (contextMismatch) {
      return "These runs use different profiles, Minecraft versions, loaders, or scenes — treat the comparison as directional only.";
    }
    if (groupA.validRuns.length < 2 || groupB.validRuns.length < 2) {
      return "Each label has fewer than 2 successful runs. Treat differences as directional until you record 2–3 trials per label.";
    }
    const parts: string[] = [];
    for (const id of ["avg", "low", "p95"]) {
      const metric = metrics.find((item) => item.id === id);
      if (!metric) continue;
      const a = metricStats(groupA.validRuns, metric.get);
      const b = metricStats(groupB.validRuns, metric.get);
      if (!a || !b || a.median <= 0) continue;
      const delta = ((b.median - a.median) / a.median) * 100;
      const overlap = a.min <= b.max && b.min <= a.max;
      if (overlap) {
        parts.push(`${metric.label} is within run noise`);
      } else if (delta === 0) {
        parts.push(`${metric.label} is unchanged`);
      } else {
        const better =
          metric.higherIsBetter ? delta > 0 : delta < 0;
        parts.push(
          `${metric.label} ${better ? "improved" : "regressed"} by ${Math.abs(delta).toFixed(1)}%`,
        );
      }
    }
    return parts.length > 0
      ? `${parts.join(" · ")}. This compares local trial ranges only, not a universal score.`
      : "Not enough comparable metrics in these runs yet.";
  })();

  const handleStart = () => {
    const trimmed = label.trim();
    if (!selectedProfileId || !trimmed || starting || pending) return;
    setStarting(true);
    void onStartBenchmark(selectedProfileId, trimmed, chosenScene?.id ?? null)
      .then(() => load(false))
      .catch(() => {})
      .finally(() => setStarting(false));
  };

  const handleRollback = (run: BenchmarkRun) => {
    if (run.snapshotId == null || restoringId !== null) return;
    setRestoringId(run.id);
    void api
      .restoreSnapshot(run.snapshotId)
      .then((result) => {
        onProfileRestored();
        onNotify(
          `Rolled back before “${run.label}” · ${result.filesWritten} config file${
            result.filesWritten === 1 ? "" : "s"
          } · ${result.modsEnabled} mods restored`,
        );
      })
      .catch((error: unknown) =>
        onNotify(error instanceof Error ? error.message : "Benchmark rollback failed"),
      )
      .finally(() => setRestoringId(null));
  };

  return (
    <div className="stats-content">
      {pending ? (
        <section className="flat-card" aria-label="Benchmark trial in progress">
          <div className="card-head profile-card-head">
            <div>
              <h2 className="section-title">Trial in progress</h2>
              <p className="page-sub">
                {pending.profileName} · {pending.mcVersion} · {loaderLabels[pending.loader]} ·{" "}
                {pending.sceneName ?? "Manual scene"}
              </p>
            </div>
            <Pill tone="warn" dot>
              Recording
            </Pill>
          </div>
          <div className="card-body flex flex-col gap-4">
            <div className="benchmark-pending" role="status">
              <span className="session-dot" aria-hidden="true" />
              <div className="min-w-0">
                <div className="row-title">“{pending.label}” is recording now</div>
                <div className="row-sub">
                  {pending.sceneName
                    ? `Official world: ${pending.sceneName} · frozen ticks, fresh copy each trial.`
                    : "Manual scene · use the same world or server for every trial."}{" "}
                  Vantage waits {warmupSeconds}s for warm-up, records for {windowSeconds}s, then
                  closes Minecraft automatically. Quitting early discards the trial.
                  {pending.snapshotId != null
                    ? ` Rollback snapshot #${pending.snapshotId} is ready.`
                    : ""}
                </div>
              </div>
            </div>
            <ol className="benchmark-steps">
              <li>
                <span className="benchmark-step-num">1</span>
                <span>
                  {pending.sceneName
                    ? hasAutomaticOrbit(pending.loader)
                      ? "Minecraft opened in the frozen official scene — the camera orbits automatically, so keep hands off movement."
                      : "Minecraft opened in the frozen official scene — keep hands off movement; automatic camera orbit requires Fabric, Forge or NeoForge."
                    : "Keep your test world or server scene open."}
                </span>
              </li>
              <li>
                <span className="benchmark-step-num">2</span>
                <span>
                  {warmupSeconds}s warm-up, then {windowSeconds}s recording — keep the window
                  focused and stay in the scene.
                </span>
              </li>
              <li>
                <span className="benchmark-step-num">3</span>
                <span>Minecraft closes automatically — the trial saves and appears here.</span>
              </li>
            </ol>
          </div>
        </section>
      ) : (
        <section className="flat-card" aria-label="Start a benchmark trial">
          <div className="card-head profile-card-head">
            <div>
              <h2 className="section-title">Start a timed benchmark trial</h2>
              <p className="page-sub">
                Pick a profile, scene and label — Vantage records a fixed window and closes
                Minecraft automatically
              </p>
            </div>
            <Pill tone="guide">Local only</Pill>
          </div>
          <div className="card-body flex flex-col gap-4">
            <div className="benchmark-setup-row">
              <label className="benchmark-field">
                <span className="eyebrow">1 · Profile</span>
                <select
                  className="select"
                  value={selectedProfileId}
                  disabled={starting}
                  onChange={(event) => setSelectedProfileId(event.target.value)}
                >
                  {profiles.map((profile) => (
                    <option key={profile.id} value={profile.id}>
                      {profile.name} · {profile.mcVersion} · {loaderLabels[profile.loader]}
                    </option>
                  ))}
                </select>
              </label>
              <label className="benchmark-field">
                <span className="eyebrow">2 · Setup label</span>
                <input
                  className="input"
                  value={label}
                  maxLength={80}
                  list="benchmark-label-suggestions"
                  disabled={starting}
                  placeholder="e.g. Baseline or Polydium Vulkan"
                  onChange={(event) => setLabel(event.target.value)}
                  onKeyDown={(event) => {
                    if (event.key === "Enter") handleStart();
                  }}
                />
                <datalist id="benchmark-label-suggestions">
                  {labelSuggestions.map((suggestion) => (
                    <option key={suggestion} value={suggestion} />
                  ))}
                </datalist>
              </label>
              <button
                type="button"
                className="btn btn--primary btn--sm benchmark-run-btn"
                disabled={!selectedProfileId || !label.trim() || starting}
                onClick={handleStart}
              >
                <Play size={13} /> {starting ? "Preparing…" : "Start trial"}
              </button>
            </div>

            <div>
              <div className="eyebrow benchmark-scene-label">3 · Benchmark scene</div>
              <div
                className="benchmark-scene-grid"
                role="group"
                aria-label="Benchmark scene"
              >
                <button
                  type="button"
                  className="benchmark-scene-card"
                  data-selected={!chosenScene}
                  onClick={() => setSceneId("manual")}
                >
                  <span className="row-title">Manual scene</span>
                  <span className="row-sub">Any version · your own world</span>
                </button>
                {availableScenes.map((scene) => (
                  <button
                    key={scene.id}
                    type="button"
                    className="benchmark-scene-card"
                    data-selected={chosenScene?.id === scene.id}
                    title={scene.detail}
                    onClick={() => setSceneId(scene.id)}
                  >
                    <span className="row-title">{scene.name}</span>
                    <span className="row-sub">{scene.tagline}</span>
                  </button>
                ))}
              </div>
              <div className="row-sub benchmark-scene-detail">
                {chosenScene
                  ? `${chosenScene.detail} Frozen ticks, fresh copy each launch, HUD hidden${
                      hasAutomaticOrbit(selectedProfile?.loader)
                        ? " and a smooth camera orbit during recording."
                        : " (automatic camera orbit requires Fabric, Forge or NeoForge)."
                    }`
                  : availableScenes.length === 0 && supportedVersionsLabel
                    ? `Official scenes are available for ${supportedVersionsLabel}; this profile uses manual scene mode. Load your world or join a server, and the timer starts once you're in.`
                    : "Use your own world or server and keep the same scene and label across trials. HUD hides automatically during trials."}
              </div>
            </div>

            <div className="row-sub">
              Same label = repeat trials of this setup. Change a setting or mod, then use a new label
              to compare.
            </div>

            <ol className="benchmark-steps benchmark-steps--compact">
              <li>
                <span className="benchmark-step-num">1</span>
                <span>
                  {chosenScene
                    ? "Minecraft opens directly into the frozen official scene with a smooth camera orbit."
                    : "Load your test world or server scene — the timer starts once you're in."}
                </span>
              </li>
              <li>
                <span className="benchmark-step-num">2</span>
                <span>
                  {warmupSeconds}s warm-up, then {windowSeconds}s timed recording; loading stalls
                  over 1 second are ignored.
                </span>
              </li>
              <li>
                <span className="benchmark-step-num">3</span>
                <span>Minecraft closes automatically when the window ends — no manual quit.</span>
              </li>
            </ol>
          </div>
        </section>
      )}

      {runs.length > 0 ? (
        <section className="stats-row" aria-label="Performance Lab summary">
          <StatTile
            label="Trials recorded"
            value={loading ? "…" : runs.length.toLocaleString()}
          />
          <StatTile
            label="Setup labels"
            value={loading ? "…" : groups.length.toLocaleString()}
          />
          <StatTile
            label="Latest average"
            value={latestRun ? latestRun.avgFps.toFixed(1) : "—"}
            unit={latestRun ? "fps" : undefined}
          />
          <StatTile
            label="Latest 1% low"
            value={latestRun ? latestRun.p1LowFps.toFixed(1) : "—"}
            unit={latestRun ? "fps" : undefined}
          />
          <StatTile
            label="Highest FPS recorded"
            value={highestPeakRun ? highestPeakRun.peakFps.toFixed(1) : "—"}
            unit={highestPeakRun ? "fps" : undefined}
          />
        </section>
      ) : null}

      {runs.length > 0 ? (
        <section className="flat-card" aria-label="Compare benchmark runs">
          <div className="card-head profile-card-head">
            <div>
              <h2 className="section-title">Compare two setups</h2>
              <p className="page-sub">
                Pick baseline A and new setup B — we only call a difference when trial ranges
                separate
              </p>
            </div>
            <Pill tone={contextMismatch ? "warn" : "neutral"}>
              {groups.length < 2
                ? "Need a second label"
                : comparable
                  ? contextMismatch
                    ? "Context differs"
                    : "Same profile context"
                  : "Pick two labels"}
            </Pill>
          </div>
          <div className="card-body flex flex-col gap-4">
          {groups.length >= 2 ? (
            <>
              <div className="benchmark-compare-selects">
                <label className="benchmark-field">
                  <span className="eyebrow">A · Baseline setup</span>
                  <select
                    className="select"
                    value={groupA?.key ?? ""}
                    onChange={(event) => setCompareA(event.target.value)}
                  >
                    <option value="" disabled>
                      Select run label
                    </option>
                    {groups.map((group) => (
                      <option key={group.key} value={group.key}>
                        {group.label} · {group.profileName} ({group.validRuns.length} valid)
                      </option>
                    ))}
                  </select>
                </label>
                <label className="benchmark-field">
                  <span className="eyebrow">B · New setup</span>
                  <select
                    className="select"
                    value={groupB?.key ?? ""}
                    onChange={(event) => setCompareB(event.target.value)}
                  >
                    <option value="" disabled>
                      Select run label
                    </option>
                    {groups.map((group) => (
                      <option key={group.key} value={group.key}>
                        {group.label} · {group.profileName} ({group.validRuns.length} valid)
                      </option>
                    ))}
                  </select>
                </label>
              </div>

              {groupA && groupB ? (
                <div className="benchmark-group-summary">
                  {[groupA, groupB].map((group, index) => (
                    <div key={`${index}-${group.key}`} className="benchmark-group-card">
                      <div className="row-title truncate">
                        {index === 0 ? "A" : "B"} · {group.label}
                      </div>
                      <div className="row-sub">
                        {group.profileName} · {group.runs.length} run
                        {group.runs.length === 1 ? "" : "s"} · {group.validRuns.length} valid
                      </div>
                      <div className="row-sub truncate">
                        Scene: {group.sceneName ?? "Manual scene"}
                      </div>
                      <div className="row-sub mono truncate">{contextLabel(group)}</div>
                      {group.contextVaried ? (
                        <div className="row-sub benchmark-warning">
                          Context changed between trials under this label — keep scene, version,
                          loader, renderer, Java and mod count consistent for cleaner repeats.
                        </div>
                      ) : null}
                    </div>
                  ))}
                </div>
              ) : null}

              <div className="benchmark-metric-table" role="table" aria-label="Benchmark comparison">
                <div className="benchmark-metric-row benchmark-metric-head" role="row">
                  <span role="columnheader">Metric</span>
                  <span role="columnheader" className="truncate" title={groupA ? groupA.label : undefined}>
                    A · {groupA ? groupA.label : "—"}
                  </span>
                  <span role="columnheader" className="truncate" title={groupB ? groupB.label : undefined}>
                    B · {groupB ? groupB.label : "—"}
                  </span>
                  <span role="columnheader">B vs A</span>
                </div>
                {metrics.map((metric) => {
                  const a = groupA ? metricStats(groupA.validRuns, metric.get) : null;
                  const b = groupB ? metricStats(groupB.validRuns, metric.get) : null;
                  const delta =
                    a && b && a.median > 0 ? ((b.median - a.median) / a.median) * 100 : null;
                  const insufficient =
                    Boolean(a && b) && ((a?.count ?? 0) < 2 || (b?.count ?? 0) < 2);
                  const overlap = Boolean(a && b && a.min <= b.max && b.min <= a.max);
                  const direction =
                    delta == null || insufficient || overlap
                      ? "unclear"
                      : delta === 0
                        ? "same"
                        : (metric.higherIsBetter ? delta > 0 : delta < 0)
                          ? "better"
                          : "worse";
                  return (
                    <div key={metric.id} className="benchmark-metric-row" role="row">
                      <div className="min-w-0" role="cell">
                        <div className="row-title">{metric.label}</div>
                        <div className="row-sub">
                          {metric.id === "p95" || metric.id === "p99" || metric.id === "slow"
                            ? metric.id === "slow"
                              ? "lower is better"
                              : "ms · lower is better"
                            : "fps · higher is better"}
                        </div>
                      </div>
                      <div role="cell" className="mono num">
                        <div>{formatMetric(a?.median ?? null, metric)}</div>
                        {a && a.count > 1 ? (
                          <div className="row-sub mono">
                            {a.min.toFixed(metric.digits)}–{a.max.toFixed(metric.digits)}
                          </div>
                        ) : null}
                      </div>
                      <div role="cell" className="mono num">
                        <div>{formatMetric(b?.median ?? null, metric)}</div>
                        {b && b.count > 1 ? (
                          <div className="row-sub mono">
                            {b.min.toFixed(metric.digits)}–{b.max.toFixed(metric.digits)}
                          </div>
                        ) : null}
                      </div>
                      <div role="cell">
                        {delta == null ? (
                          <span className="row-sub">—</span>
                        ) : insufficient ? (
                          <Pill>Needs 2+ trials</Pill>
                        ) : overlap ? (
                          <Pill tone="warn">Within noise</Pill>
                        ) : direction === "same" ? (
                          <Pill>No change</Pill>
                        ) : (
                          <Pill tone={direction === "better" ? "ready" : "error"}>
                            {delta > 0 ? "+" : ""}
                            {delta.toFixed(1)}% · {direction}
                          </Pill>
                        )}
                      </div>
                    </div>
                  );
                })}
              </div>

              <div className="benchmark-note">
                <Info size={13} className="inline-icon" />
                {comparisonNotes}
              </div>
            </>
          ) : onlyGroup ? (
            <>
              <div className="benchmark-group-summary benchmark-group-summary--single">
                <div className="benchmark-group-card">
                  <div className="row-title truncate">{onlyGroup.label}</div>
                  <div className="row-sub">
                    {onlyGroup.profileName} · {onlyGroup.runs.length} run
                    {onlyGroup.runs.length === 1 ? "" : "s"} · {onlyGroup.validRuns.length} valid
                  </div>
                  <div className="row-sub truncate">
                    Scene: {onlyGroup.sceneName ?? "Manual scene"}
                  </div>
                  <div className="row-sub mono truncate">{contextLabel(onlyGroup)}</div>
                  {onlyGroup.contextVaried ? (
                    <div className="row-sub benchmark-warning">
                      Context changed between trials under this label — keep scene, version, loader,
                      renderer, Java and mod count consistent for cleaner repeats.
                    </div>
                  ) : null}
                </div>
              </div>
              <div className="benchmark-note">
                <Info size={13} className="inline-icon" />
                One setup label so far. Record another trial with the same label to measure noise,
                or change a setting and use a new label to compare two setups.
              </div>
            </>
          ) : null}
          </div>
        </section>
      ) : null}

      {runs.length > 0 ? (
        <section className="flat-card" aria-label="Benchmark run history">
          <div className="card-head profile-card-head">
            <div>
              <h2 className="section-title">Trial history</h2>
              <p className="page-sub">Each trial keeps its pre-run rollback snapshot</p>
            </div>
            <Pill mono>
              {runs.length > historyRuns.length
                ? `Latest ${historyRuns.length} of ${runs.length}`
                : `${runs.length} trial${runs.length === 1 ? "" : "s"}`}
            </Pill>
          </div>
          <div className="card-body flex flex-col">
          {historyRuns.length > 0 ? (
            historyRuns.map((run) => (
              <div key={run.id} className="benchmark-run-row">
                <div className="benchmark-run-main">
                  <div className="row-title truncate">
                    {run.label}
                    {run.exitCode !== 0 ? (
                      <Pill tone="error">Exit {run.exitCode}</Pill>
                    ) : null}
                  </div>
                  <div className="row-sub mono truncate">
                    {formatDateTime(run.finishedAt)} · {run.profileName} ·{" "}
                    {run.sceneName ?? "Manual scene"} · {contextLabel(run)} ·{" "}
                    {Math.round(run.seconds)}s
                  </div>
                </div>
                <div className="benchmark-run-metrics mono num">
                  <span>{run.avgFps.toFixed(1)} avg</span>
                  <span>{run.p1LowFps.toFixed(1)} 1% low</span>
                  <span>{run.peakFps.toFixed(1)} peak</span>
                </div>
                {run.snapshotId != null ? (
                  <button
                    type="button"
                    className="btn btn--sm"
                    disabled={restoringId === run.id}
                    title={`Restore snapshot #${run.snapshotId} captured before this run`}
                    onClick={() => handleRollback(run)}
                  >
                    <RotateCcw size={12} />{" "}
                    {restoringId === run.id ? "Restoring…" : "Rollback"}
                  </button>
                ) : (
                  <span className="row-sub">No snapshot</span>
                )}
              </div>
            ))
          ) : null}
          </div>
        </section>
      ) : null}
    </div>
  );
}
