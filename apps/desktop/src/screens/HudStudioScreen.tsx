import { Grid3X3, Lock, MousePointerClick, RotateCcw, Sparkles } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { HudCanvas, type HudScene } from "../components/HudCanvas";
import { Pill, SliderRow, Toggle } from "../components/common";
import { api } from "../lib/ipc";
import type { Anchor9, HudSyncStatus, HudWidget } from "../lib/types";

interface Props {
  onNotify: (message: string) => void;
}

type InspectorTab = "modules" | "style" | "auto";

const scenes: Array<{ value: HudScene; label: string }> = [
  { value: "day", label: "Daylight" },
  { value: "night", label: "Night" },
  { value: "pvp", label: "PvP arena" },
  { value: "grid", label: "Dark grid" },
];

const presets = ["Minimal PvP", "Survival Focus", "Tech Grid"];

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

export function HudStudioScreen({ onNotify }: Props) {
  const [widgets, setWidgets] = useState<HudWidget[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [scene, setScene] = useState<HudScene>("day");
  const [tab, setTab] = useState<InspectorTab>("modules");
  const [preset, setPreset] = useState(presets[0]);
  const [status, setStatus] = useState<HudSyncStatus | null>(null);
  const loaded = useRef(false);
  const [rules, setRules] = useState([
    { id: "hypixel", when: "Server matches *.hypixel.net", then: "Minimal PvP", enabled: true },
    { id: "legacy", when: "Minecraft version ≤ 1.12.2", then: "Tech Grid", enabled: true },
    { id: "default", when: "Otherwise", then: "Survival Focus", enabled: false },
  ]);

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
    return () => {
      alive = false;
    };
  }, []);

  useEffect(() => {
    if (!loaded.current) return;
    const timer = window.setTimeout(() => {
      void api.syncHudLayout(widgets).then(setStatus);
    }, 400);
    return () => window.clearTimeout(timer);
  }, [widgets]);

  const update = (id: string, patch: Partial<HudWidget>) => {
    setWidgets((current) =>
      current.map((widget) => (widget.id === id ? { ...widget, ...patch } : widget)),
    );
  };

  const selected = widgets.find((widget) => widget.id === selectedId) ?? null;
  const categories = Array.from(new Set(widgets.map((widget) => widget.category)));
  const enabledCount = widgets.filter((widget) => widget.enabled).length;

  return (
    <div className="screen-inner">
      <div className="screen-head">
        <div>
          <h1 className="screen-title">HUD Studio</h1>
          <p className="screen-sub">
            8px magnetic grid · 9-point anchors · live sync to the in-game overlay over{" "}
            <span className="mono">{status?.transport ?? "named-pipe"}</span>
          </p>
        </div>
        <div className="screen-head-actions">
          <div className="chip-row">
            {presets.map((name) => (
              <button
                key={name}
                type="button"
                className="chip"
                aria-pressed={preset === name}
                onClick={() => {
                  setPreset(name);
                  onNotify(`Preset switched → ${name} (snapshot created)`);
                }}
              >
                {name}
              </button>
            ))}
          </div>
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
            <div className="ml-auto flex items-center gap-1.5">
              <Pill tone="teal">
                <Grid3X3 size={11} /> 8px snap
              </Pill>
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => onNotify("Undo: reverted the last widget move")}
              >
                <RotateCcw size={12} /> Undo
              </button>
            </div>
          </div>

          <HudCanvas
            widgets={widgets}
            selectedId={selectedId}
            scene={scene}
            onSelect={setSelectedId}
            onMove={(id, x, y) => update(id, { x, y })}
          />

          <div className="hud-footer">
            <span className="live-dot" />
            <span>Synced just now</span>
            <span className="text-[var(--text-disabled)]">·</span>
            <span className="mono">{status?.endpoint ?? "vantage-hud-session"}</span>
            <span className="text-[var(--text-disabled)]">·</span>
            <span>protocol v{status?.protocol ?? 1}</span>
            <span className="text-[var(--text-disabled)]">·</span>
            <span className="mono">1920×1080</span>
            <span className="ml-auto flex items-center gap-3">
              <span>
                <span className="num text-[var(--text-primary)]">{enabledCount}</span>/{widgets.length} modules
              </span>
              <span className="mono">{status?.lastMessageBytes ?? 0} B/frame</span>
              <Lock size={12} />
            </span>
          </div>
        </section>

        <aside className="card inspector" aria-label="HUD inspector">
          <div className="p-3 border-b border-[var(--border-subtle)]">
            <div className="chip-row">
              {(["modules", "style", "auto"] as InspectorTab[]).map((value) => (
                <button
                  key={value}
                  type="button"
                  className="chip capitalize"
                  aria-pressed={tab === value}
                  onClick={() => setTab(value)}
                >
                  {value}
                </button>
              ))}
            </div>
          </div>

          <div className="inspector-scroll">
            {tab === "modules" ? (
              <>
                {categories.map((category) => (
                  <div key={category}>
                    <div className="section-label">
                      <span className="eyebrow">{category}</span>
                    </div>
                    {widgets
                      .filter((widget) => widget.category === category)
                      .map((widget) => (
                        <div
                          key={widget.id}
                          className="row"
                          data-selected={widget.id === selectedId}
                          style={
                            widget.id === selectedId
                              ? { background: "var(--bg-surface-hover)" }
                              : undefined
                          }
                          onClick={() => {
                            setSelectedId(widget.id);
                            setTab("style");
                          }}
                        >
                          <span className="flex-1 min-w-0">
                            <span className="row-title block truncate">{widget.label}</span>
                            <span className="row-sub mono">
                              {widget.anchor.replace(/_/g, " ")} · {widget.x}/{widget.y}
                            </span>
                          </span>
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

                <div className="row-sub mt-3 flex items-start gap-1.5">
                  <MousePointerClick size={12} className="mt-0.5" />
                  Select a module to edit scale, opacity and its responsive anchor.
                </div>
              </>
            ) : null}

            {tab === "style" ? (
              selected ? (
                <>
                  <div className="flex items-center gap-2 mb-3">
                    <span className="card-title">{selected.label}</span>
                    <Pill>{selected.category}</Pill>
                  </div>

                  <div className="flex flex-col gap-4">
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

                    <div>
                      <div className="flex items-center justify-between mb-2">
                        <span className="text-[var(--text-secondary)] text-[12px]">Anchor</span>
                        <span className="mono text-[11px] text-[var(--text-tertiary)]">
                          {selected.anchor.replace(/_/g, " ")}
                        </span>
                      </div>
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
                      <div className="row-sub mt-2">
                        Anchoring keeps margins identical from 1080p to ultrawide.
                      </div>
                    </div>

                    <button
                      type="button"
                      className="btn"
                      onClick={() =>
                        update(selected.id, {
                          scale: 1,
                          opacity: 0.56,
                          anchor: "top_left",
                          x: 12,
                          y: 12,
                        })
                      }
                    >
                      Reset widget
                    </button>
                  </div>
                </>
              ) : (
                <div className="row-sub py-6 text-center">Select a widget on the canvas.</div>
              )
            ) : null}

            {tab === "auto" ? (
              <>
                <div className="flex items-center gap-2 mb-1">
                  <Sparkles size={13} className="text-[var(--accent-secondary)]" />
                  <span className="eyebrow">Contextual auto-profiles</span>
                </div>
                <div className="row-sub mb-3">
                  Presets switch themselves based on server address or game version.
                </div>
                {rules.map((rule) => (
                  <div key={rule.id} className="row">
                    <span className="flex-1 min-w-0">
                      <span className="row-title block truncate">{rule.when}</span>
                      <span className="row-sub">→ {rule.then}</span>
                    </span>
                    <Toggle
                      label={`Toggle rule ${rule.when}`}
                      checked={rule.enabled}
                      onCheckedChange={(next) =>
                        setRules((current) =>
                          current.map((item) =>
                            item.id === rule.id ? { ...item, enabled: next } : item,
                          ),
                        )
                      }
                    />
                  </div>
                ))}
                <button
                  type="button"
                  className="btn w-full mt-3"
                  onClick={() => onNotify("Auto-rule editor opens in Milestone 3")}
                >
                  Add rule
                </button>
              </>
            ) : null}
          </div>
        </aside>
      </div>
    </div>
  );
}
