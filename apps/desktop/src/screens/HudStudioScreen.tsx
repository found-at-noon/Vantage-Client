import { Grid3X3, RotateCcw, Sparkles } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { HudCanvas, type HudScene } from "../components/HudCanvas";
import { Pill, SliderRow, Toggle } from "../components/common";
import { api, onAutoProfile } from "../lib/ipc";
import type {
  Anchor9,
  AutoProfileRule,
  HudSyncStatus,
  HudWidget,
} from "../lib/types";

interface Props {
  onNotify: (message: string) => void;
}

type InspectorTab = "modules" | "style" | "auto";

const scenes: Array<{ value: HudScene; label: string }> = [
  { value: "day", label: "Daylight" },
  { value: "night", label: "Night" },
  { value: "pvp", label: "PvP Arena" },
  { value: "grid", label: "Dark Grid" },
];

const anchors: Anchor9[] = [
  "top_left",
  "top_center",
  "top_right",
  "middle_left",
  "center",
  "middle_right",
  "bottom_left",
  "bottom_center",
  "bottom_right",
];

const liveWidgetIds = new Set(["fps", "keystrokes", "cps"]);
const fabricWidgetIds = new Set(["coords", "armor", "reach"]);

function widgetKindLabel(id: string): string {
  if (liveWidgetIds.has(id)) return "Live";
  if (fabricWidgetIds.has(id)) return "Fabric/Forge/Ornithe live";
  return "Preview only";
}

function widgetSuffix(id: string): string {
  if (liveWidgetIds.has(id)) return "";
  if (fabricWidgetIds.has(id)) return " · Fabric/Forge/Ornithe live";
  return " · preview only";
}

const loaderOptions = [
  { value: "fabric", label: "Fabric" },
  { value: "ornithe", label: "Ornithe" },
  { value: "forge", label: "Forge" },
  { value: "neo_forge", label: "NeoForge" },
  { value: "vantage_core", label: "Vantage Core" },
  { value: "vanilla", label: "Vanilla" },
  { value: "quilt", label: "Quilt" },
];

export function HudStudioScreen({ onNotify }: Props) {
  const [widgets, setWidgets] = useState<HudWidget[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [scene, setScene] = useState<HudScene>("day");
  const [tab, setTab] = useState<InspectorTab>("modules");
  const [status, setStatus] = useState<HudSyncStatus | null>(null);
  const [history, setHistory] = useState<HudWidget[][]>([]);
  const loaded = useRef(false);
  const [rules, setRules] = useState<AutoProfileRule[]>([]);
  const [presets, setPresets] = useState<string[]>([]);
  const [rulesLoaded, setRulesLoaded] = useState(false);
  const [rulesDirty, setRulesDirty] = useState(false);
  const [savingRules, setSavingRules] = useState(false);

  useEffect(() => {
    let alive = true;
    void api.hudLayout().then((layout) => {
      if (!alive) return;
      setWidgets(layout);
      setSelectedId(layout.find((widget) => widget.enabled)?.id ?? layout[0]?.id ?? null);
      loaded.current = true;
    });
    void api.hudSyncStatus().then((next) => {
      if (alive) setStatus(next);
    });
    void api.autoProfiles().then((state) => {
      if (!alive) return;
      setRules(state.rules);
      setPresets(state.presets);
      setRulesLoaded(true);
    });
    return () => {
      alive = false;
    };
  }, []);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    void onAutoProfile(() => {
      void api.hudLayout().then(setWidgets);
    }).then((fn) => {
      unlisten = fn;
    });
    return () => unlisten?.();
  }, []);

  useEffect(() => {
    if (!loaded.current) return;
    const timer = window.setTimeout(() => {
      void api.syncHudLayout(widgets).then(setStatus);
    }, 350);
    return () => window.clearTimeout(timer);
  }, [widgets]);

  const update = (id: string, patch: Partial<HudWidget>) => {
    setHistory((current) => [...current.slice(-19), widgets]);
    setWidgets((current) =>
      current.map((widget) => (widget.id === id ? { ...widget, ...patch } : widget)),
    );
  };

  const undo = () => {
    const previous = history[history.length - 1];
    if (!previous) return;
    setHistory((current) => current.slice(0, -1));
    setWidgets(previous);
    onNotify("Reverted last widget change");
  };

  const selected = widgets.find((widget) => widget.id === selectedId) ?? null;
  const categories = Array.from(new Set(widgets.map((widget) => widget.category)));
  const enabledCount = widgets.filter((widget) => widget.enabled).length;

  const updateRule = (id: string, patch: Partial<AutoProfileRule>) => {
    setRules((current) =>
      current.map((rule) => (rule.id === id ? { ...rule, ...patch } : rule)),
    );
    setRulesDirty(true);
  };

  const changeRuleTrigger = (rule: AutoProfileRule, triggerKind: string) => {
    let triggerValue = rule.triggerValue;
    if (triggerKind === "default") triggerValue = "";
    if (triggerKind === "loader" && !loaderOptions.some((option) => option.value === triggerValue)) {
      triggerValue = "fabric";
    }
    if (triggerKind === "version_max" && !triggerValue.trim()) triggerValue = "1.12.2";
    if (triggerKind === "server" && !triggerValue.trim()) triggerValue = "*.example.net";
    updateRule(rule.id, { triggerKind, triggerValue });
  };

  const addRule = () => {
    const id = `rule-${Date.now()}-${Math.floor(Math.random() * 1000)}`;
    setRules((current) => [
      ...current,
      {
        id,
        triggerKind: "server",
        triggerValue: "*.example.net",
        presetName: presets[0] ?? "Minimal PvP",
        enabled: true,
      },
    ]);
    setRulesDirty(true);
  };

  const moveRule = (index: number, direction: -1 | 1) => {
    const target = index + direction;
    if (target < 0 || target >= rules.length) return;
    setRules((current) => {
      const next = [...current];
      const currentRule = next[index];
      const targetRule = next[target];
      if (!currentRule || !targetRule) return current;
      next[index] = targetRule;
      next[target] = currentRule;
      return next;
    });
    setRulesDirty(true);
  };

  const removeRule = (id: string) => {
    setRules((current) => current.filter((rule) => rule.id !== id));
    setRulesDirty(true);
  };

  const applyPreset = (presetName: string) => {
    setHistory((current) => [...current.slice(-19), widgets]);
    void api
      .applyHudPreset(presetName)
      .then((layout) => {
        setWidgets(layout);
        setSelectedId(
          layout.find((widget) => widget.enabled)?.id ?? layout[0]?.id ?? selectedId,
        );
        onNotify(`Applied ${presetName} preset`);
        return api.hudSyncStatus();
      })
      .then(setStatus)
      .catch((error: unknown) =>
        onNotify(error instanceof Error ? error.message : "Could not apply HUD preset"),
      );
  };

  const saveRules = () => {
    setSavingRules(true);
    void api
      .saveAutoProfiles(rules)
      .then((state) => {
        setRules(state.rules);
        setPresets(state.presets);
        setRulesDirty(false);
        onNotify("Auto-profiles saved locally");
      })
      .catch((error: unknown) =>
        onNotify(error instanceof Error ? error.message : "Could not save auto-profiles"),
      )
      .finally(() => setSavingRules(false));
  };

  return (
    <div className="page-wrap">
      <div className="page-header">
        <div>
          <h1 className="page-title">HUD Studio</h1>
          <p className="page-sub">
            8px magnetic snap · 9-point anchors · live FPS, keystrokes, CPS and Fabric/Forge/NeoForge/Ornithe game-state widgets
          </p>
        </div>
        <div className="chip-row">
          <Pill tone="guide">Layout editor</Pill>
        </div>
      </div>

      <div className="hud-layout">
        <section className="hud-stage">
          <div className="hud-toolbar">
            <div className="chip-row">
              {scenes.map((option) => (
                <button
                  key={option.value}
                  type="button"
                  className="chip"
                  aria-pressed={scene === option.value}
                  onClick={() => setScene(option.value)}
                >
                  {option.label}
                </button>
              ))}
            </div>
            <div className="chip-row">
              <Pill tone="guide">
                <Grid3X3 size={11} /> 8px snap
              </Pill>
              <button
                type="button"
                className="btn btn--sm"
                disabled={history.length === 0}
                onClick={undo}
              >
                <RotateCcw size={12} /> Undo
              </button>
            </div>
          </div>

          {presets.length > 0 ? (
            <div className="hud-preset-row" aria-label="HUD presets">
              <span className="eyebrow">Presets</span>
              <div className="chip-row">
                {presets.map((preset) => (
                  <button
                    key={preset}
                    type="button"
                    className="chip"
                    onClick={() => applyPreset(preset)}
                  >
                    {preset}
                  </button>
                ))}
              </div>
            </div>
          ) : null}

          <HudCanvas
            widgets={widgets}
            selectedId={selectedId}
            scene={scene}
            onSelect={setSelectedId}
            onMove={(id, x, y) => update(id, { x, y })}
          />

          <div className="hud-footer">
            <Pill tone="guide" dot>
              {status?.authenticated ? "Live IPC sync" : "Layout file sync"}
            </Pill>
            <span>OpenGL + Vulkan overlays · Right Shift toggles</span>
            <span>· FPS, keystrokes &amp; CPS live</span>
            <span>· coords, armor &amp; reach Fabric/Forge/NeoForge/Ornithe live</span>
            <span className="ml-auto inline-flex items-center gap-3 mono">
              <span>
                {enabledCount}/{widgets.length} modules
              </span>
              {status && status.lastMessageBytes > 0 ? (
                <span>
                  {status.transport === "named_pipe" ? "pipe" : "file"} ·{" "}
                  {status.lastMessageBytes} B
                </span>
              ) : null}
            </span>
          </div>
        </section>

        {/* 360px Sectioned Inspector (mirrors in-game Right Shift panel) */}
        <aside className="inspector" aria-label="HUD Inspector">
          <div className="underline-tabs" role="tablist">
            {(["modules", "style", "auto"] as InspectorTab[]).map((value) => (
              <button
                key={value}
                type="button"
                role="tab"
                className="underline-tab capitalize"
                aria-selected={tab === value}
                onClick={() => setTab(value)}
              >
                {value === "auto" ? "Auto-Profiles" : value}
              </button>
            ))}
          </div>

          <div className="inspector-body">
            {tab === "modules" ? (
              <div className="flex flex-col gap-3">
                {categories.map((category) => (
                  <div key={category} className="flex flex-col gap-1">
                    <div className="eyebrow">{category}</div>
                    {widgets
                      .filter((widget) => widget.category === category)
                      .map((widget) => (
                        <div
                          key={widget.id}
                          className="module-row"
                          data-selected={widget.id === selectedId}
                          role="button"
                          tabIndex={0}
                          onKeyDown={(event) => {
                            if (event.target !== event.currentTarget) return;
                            if (event.key !== "Enter" && event.key !== " ") return;
                            event.preventDefault();
                            setSelectedId(widget.id);
                            setTab("style");
                          }}
                          onClick={() => {
                            setSelectedId(widget.id);
                            setTab("style");
                          }}
                        >
                          <div className="min-w-0">
                            <div className="row-title truncate">{widget.label}</div>
                            <div className="row-sub mono">
                              {widget.anchor.replace(/_/g, " ")} · {widget.x}/{widget.y}
                              {widgetSuffix(widget.id)}
                            </div>
                          </div>
                          <span onClick={(event) => event.stopPropagation()}>
                            <Toggle
                              label={`Toggle ${widget.label}`}
                              checked={widget.enabled}
                              onCheckedChange={(next) => update(widget.id, { enabled: next })}
                            />
                          </span>
                        </div>
                      ))}
                  </div>
                ))}
              </div>
            ) : null}

            {tab === "style" ? (
              selected ? (
                <div className="flex flex-col gap-4">
                  <div className="flex items-center justify-between gap-3">
                    <strong className="section-title">{selected.label}</strong>
                    <div className="chip-row">
                      <Pill>{selected.category}</Pill>
                      {liveWidgetIds.has(selected.id) ? (
                        <Pill tone="ready" dot>
                          {widgetKindLabel(selected.id)}
                        </Pill>
                      ) : fabricWidgetIds.has(selected.id) ? (
                        <Pill tone="guide">{widgetKindLabel(selected.id)}</Pill>
                      ) : (
                        <Pill tone="warn">{widgetKindLabel(selected.id)}</Pill>
                      )}
                    </div>
                  </div>

                  <div className="eyebrow">Scale &amp; Background</div>
                  <SliderRow
                    label="Scale"
                    value={selected.scale}
                    min={0.6}
                    max={2}
                    step={0.05}
                    display={`${selected.scale.toFixed(2)}×`}
                    onChange={(value) => update(selected.id, { scale: value })}
                  />
                  <SliderRow
                    label="Backdrop opacity"
                    value={selected.opacity}
                    min={0.2}
                    max={1}
                    step={0.02}
                    display={`${Math.round(selected.opacity * 100)}%`}
                    onChange={(value) => update(selected.id, { opacity: value })}
                  />

                  <div className="eyebrow">Position &amp; Anchor</div>
                  <div className="flex items-center justify-between">
                    <div className="anchor-grid">
                      {anchors.map((anchor) => (
                        <button
                          key={anchor}
                          type="button"
                          className="anchor-cell"
                          data-active={selected.anchor === anchor}
                          aria-label={`Anchor ${anchor.replace(/_/g, " ")}`}
                          onClick={() => update(selected.id, { anchor })}
                        >
                          <i />
                        </button>
                      ))}
                    </div>
                    <div className="row-sub mono text-right">
                      <div>{selected.anchor.replace(/_/g, " ")}</div>
                      <div>
                        x {selected.x} · y {selected.y}
                      </div>
                    </div>
                  </div>

                  <button
                    type="button"
                    className="btn btn--primary btn--sm w-full"
                    onClick={() =>
                      update(selected.id, {
                        scale: 1,
                        opacity: 0.62,
                        anchor: "top_left",
                        x: 12,
                        y: 12,
                      })
                    }
                  >
                    Reset widget
                  </button>
                </div>
              ) : (
                <div className="row-sub text-center py-6">Select a widget on the canvas.</div>
              )
            ) : null}

            {tab === "auto" ? (
              <div className="flex flex-col gap-3">
                <div className="eyebrow inline-flex items-center gap-1.5">
                  <Sparkles size={12} /> Contextual Auto-Profiles
                </div>
                <p className="row-sub">
                  Saved locally. Launch checks version, loader and default rules in order; joining a
                  server applies matching server rules live over HUD IPC. First match wins.
                </p>
                {!rulesLoaded ? (
                  <div className="row-sub">Loading rules…</div>
                ) : rules.length === 0 ? (
                  <div className="row-sub">
                    No rules yet. Add one to automatically apply a HUD preset.
                  </div>
                ) : (
                  rules.map((rule, index) => (
                    <div key={rule.id} className="auto-rule">
                      <div className="auto-rule-head">
                        <span className="row-title">Rule {index + 1}</span>
                        <Toggle
                          label={`Enable rule ${index + 1}`}
                          checked={rule.enabled}
                          onCheckedChange={(next) => updateRule(rule.id, { enabled: next })}
                        />
                      </div>
                      <label className="auto-rule-field">
                        <span className="row-sub">When</span>
                        <select
                          className="select auto-rule-control"
                          value={rule.triggerKind}
                          onChange={(event) => changeRuleTrigger(rule, event.target.value)}
                        >
                          <option value="server">Server matches</option>
                          <option value="version_max">Minecraft version ≤</option>
                          <option value="loader">Loader is</option>
                          <option value="default">Otherwise</option>
                        </select>
                      </label>
                      {rule.triggerKind === "loader" ? (
                        <label className="auto-rule-field">
                          <span className="row-sub">Loader</span>
                          <select
                            className="select auto-rule-control"
                            value={rule.triggerValue}
                            onChange={(event) =>
                              updateRule(rule.id, { triggerValue: event.target.value })
                            }
                          >
                            {loaderOptions.map((option) => (
                              <option key={option.value} value={option.value}>
                                {option.label}
                              </option>
                            ))}
                          </select>
                        </label>
                      ) : rule.triggerKind !== "default" ? (
                        <label className="auto-rule-field">
                          <span className="row-sub">
                            {rule.triggerKind === "server" ? "Host pattern" : "Max version"}
                          </span>
                          <input
                            className="input auto-rule-control"
                            value={rule.triggerValue}
                            placeholder={
                              rule.triggerKind === "server" ? "*.hypixel.net" : "1.12.2"
                            }
                            onChange={(event) =>
                              updateRule(rule.id, { triggerValue: event.target.value })
                            }
                          />
                        </label>
                      ) : null}
                      <label className="auto-rule-field">
                        <span className="row-sub">Apply HUD preset</span>
                        <select
                          className="select auto-rule-control"
                          value={rule.presetName}
                          onChange={(event) =>
                            updateRule(rule.id, { presetName: event.target.value })
                          }
                        >
                          {presets.map((preset) => (
                            <option key={preset} value={preset}>
                              {preset}
                            </option>
                          ))}
                        </select>
                      </label>
                      <div className="chip-row auto-rule-actions">
                        <button
                          type="button"
                          className="btn btn--ghost btn--sm"
                          disabled={index === 0}
                          onClick={() => moveRule(index, -1)}
                        >
                          Up
                        </button>
                        <button
                          type="button"
                          className="btn btn--ghost btn--sm"
                          disabled={index === rules.length - 1}
                          onClick={() => moveRule(index, 1)}
                        >
                          Down
                        </button>
                        <button
                          type="button"
                          className="btn btn--danger btn--sm"
                          onClick={() => removeRule(rule.id)}
                        >
                          Remove
                        </button>
                      </div>
                    </div>
                  ))
                )}
                <div className="chip-row">
                  <button
                    type="button"
                    className="btn btn--sm"
                    disabled={rules.length >= 50}
                    onClick={addRule}
                  >
                    + Add rule
                  </button>
                  <button
                    type="button"
                    className="btn btn--primary btn--sm"
                    disabled={!rulesDirty || savingRules}
                    onClick={saveRules}
                  >
                    {savingRules ? "Saving…" : rulesDirty ? "Save rules" : "Saved"}
                  </button>
                </div>
              </div>
            ) : null}
          </div>
        </aside>
      </div>
    </div>
  );
}
