import { Grid3X3, RotateCcw, Sparkles } from "lucide-react";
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

export function HudStudioScreen({ onNotify }: Props) {
  const [widgets, setWidgets] = useState<HudWidget[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [scene, setScene] = useState<HudScene>("day");
  const [tab, setTab] = useState<InspectorTab>("modules");
  const [status, setStatus] = useState<HudSyncStatus | null>(null);
  const [history, setHistory] = useState<HudWidget[][]>([]);
  const loaded = useRef(false);
  const [rules] = useState([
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

  return (
    <div className="page-wrap">
      <div className="page-header">
        <div>
          <h1 className="page-title">HUD Studio</h1>
          <p className="page-sub">
            8px magnetic snap · 9-point anchors · live sync for FPS, keystrokes and CPS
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
            <span>· coords, armor &amp; reach preview-only</span>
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
                          onClick={() => {
                            setSelectedId(widget.id);
                            setTab("style");
                          }}
                        >
                          <div className="min-w-0">
                            <div className="row-title truncate">{widget.label}</div>
                            <div className="row-sub mono">
                              {widget.anchor.replace(/_/g, " ")} · {widget.x}/{widget.y}
                              {liveWidgetIds.has(widget.id) ? "" : " · preview only"}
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
                          Live
                        </Pill>
                      ) : (
                        <Pill tone="warn">Preview only</Pill>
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
                  Preview only — these rules are not saved and are not applied in-game yet.
                </p>
                {rules.map((rule) => (
                  <div key={rule.id} className="module-row">
                    <div className="min-w-0">
                      <div className="row-title truncate">{rule.when}</div>
                      <div className="row-sub">→ {rule.then}</div>
                    </div>
                    <Toggle
                      label={`Toggle rule ${rule.when}`}
                      checked={rule.enabled}
                      onCheckedChange={() => {}}
                      disabled
                    />
                  </div>
                ))}
              </div>
            ) : null}
          </div>
        </aside>
      </div>
    </div>
  );
}
