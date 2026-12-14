import { useRef, useState } from "react";
import type { CSSProperties, PointerEvent as ReactPointerEvent } from "react";
import type { HudWidget } from "../lib/types";

const SNAP = 8;

export type HudScene = "day" | "night" | "pvp" | "grid";

function clamp(value: number, min: number, max: number): number {
  return Math.min(Math.max(value, min), max);
}

function snap(value: number): number {
  return Math.round(value / SNAP) * SNAP;
}

function anchorContainerStyle(widget: HudWidget): CSSProperties {
  const style: CSSProperties = { position: "absolute" };
  const { x, y } = widget;

  switch (widget.anchor) {
    case "top_left":
      style.left = x;
      style.top = y;
      break;
    case "top_center":
      style.left = `calc(50% + ${x}px)`;
      style.top = y;
      style.transform = "translateX(-50%)";
      break;
    case "top_right":
      style.right = x;
      style.top = y;
      break;
    case "middle_left":
      style.left = x;
      style.top = `calc(50% + ${y}px)`;
      style.transform = "translateY(-50%)";
      break;
    case "center":
      style.left = `calc(50% + ${x}px)`;
      style.top = `calc(50% + ${y}px)`;
      style.transform = "translate(-50%, -50%)";
      break;
    case "middle_right":
      style.right = x;
      style.top = `calc(50% + ${y}px)`;
      style.transform = "translateY(-50%)";
      break;
    case "bottom_left":
      style.left = x;
      style.bottom = y;
      break;
    case "bottom_center":
      style.left = `calc(50% + ${x}px)`;
      style.bottom = y;
      style.transform = "translateX(-50%)";
      break;
    case "bottom_right":
      style.right = x;
      style.bottom = y;
      break;
  }

  return style;
}

function scaleOrigin(anchor: HudWidget["anchor"]): string {
  const vertical = anchor.startsWith("top") ? "top" : anchor.startsWith("bottom") ? "bottom" : "center";
  const horizontal = anchor.endsWith("left")
    ? "left"
    : anchor.endsWith("right")
      ? "right"
      : "center";
  return `${horizontal} ${vertical}`;
}

function WidgetPreview({ id }: { id: string }) {
  if (id === "keystrokes") {
    return (
      <div className="keys" aria-hidden="true">
        <i className="blank" />
        <i>W</i>
        <i className="blank" />
        <i>A</i>
        <i>S</i>
        <i>D</i>
      </div>
    );
  }

  const presets: Record<string, [string, string]> = {
    fps: ["FPS", "248 FPS"],
    cps: ["CPS", "7 CPS"],
    coords: ["XYZ", "128 / 71 / -342"],
    armor: ["Armor", "◆◆◆◇ 646"],
    reach: ["Reach", "3.02 m"],
  };

  const [label, value] = presets[id] ?? [id, "—"];

  return (
    <>
      <span className="w-label">{label}</span>
      <span className="w-value">{value}</span>
    </>
  );
}

interface Props {
  widgets: HudWidget[];
  selectedId: string | null;
  scene: HudScene;
  onSelect: (id: string | null) => void;
  onMove: (id: string, x: number, y: number) => void;
}

export function HudCanvas({ widgets, selectedId, scene, onSelect, onMove }: Props) {
  const [drag, setDrag] = useState<{
    id: string;
    startX: number;
    startY: number;
    x: number;
    y: number;
    scale: number;
  } | null>(null);
  const canvasRef = useRef<HTMLDivElement>(null);

  const beginDrag = (event: ReactPointerEvent<HTMLDivElement>, widget: HudWidget) => {
    event.stopPropagation();
    event.preventDefault();
    onSelect(widget.id);
    setDrag({
      id: widget.id,
      startX: event.clientX,
      startY: event.clientY,
      x: widget.x,
      y: widget.y,
      scale: widget.scale,
    });
    event.currentTarget.setPointerCapture(event.pointerId);
  };

  const moveDrag = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (!drag) return;
    const scale = drag.scale || 1;
    const nextX = clamp(snap(drag.x + (event.clientX - drag.startX) / scale), 0, 640);
    const nextY = clamp(snap(drag.y + (event.clientY - drag.startY) / scale), 0, 360);
    onMove(drag.id, nextX, nextY);
  };

  const endDrag = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (!drag) return;
    setDrag(null);
    if (event.currentTarget.hasPointerCapture(event.pointerId)) {
      event.currentTarget.releasePointerCapture(event.pointerId);
    }
  };

  const selected = widgets.find((widget) => widget.id === selectedId) ?? null;

  const onKeyDown = (event: React.KeyboardEvent<HTMLDivElement>) => {
    if (!selected) return;
    const step = event.shiftKey ? SNAP : 1;
    const deltas: Record<string, [number, number]> = {
      ArrowLeft: [-step, 0],
      ArrowRight: [step, 0],
      ArrowUp: [0, -step],
      ArrowDown: [0, step],
    };
    const delta = deltas[event.key];
    if (!delta) return;
    event.preventDefault();
    onMove(selected.id, clamp(selected.x + delta[0], 0, 640), clamp(selected.y + delta[1], 0, 360));
  };

  return (
    <div
      ref={canvasRef}
      className="hud-canvas"
      data-scene={scene}
      data-dragging={drag ? "true" : "false"}
      onPointerDown={() => onSelect(null)}
      onKeyDown={onKeyDown}
      tabIndex={0}
      role="application"
      aria-label="Magnetic HUD canvas. Select a widget, then drag or use arrow keys to align it."
    >
      <div className="hud-grid" />
      <div className="hud-safe" />

      <div className="hud-crosshair" aria-hidden="true">
        <span className="v" />
        <span className="h" />
      </div>

      {widgets.map((widget) => (
        <div key={widget.id} style={anchorContainerStyle(widget)}>
          <div
            className="hud-widget"
            data-selected={widget.id === selectedId}
            data-dragging={drag?.id === widget.id}
            data-disabled={!widget.enabled}
            style={{
              background: `rgba(10, 12, 16, ${widget.enabled ? widget.opacity : 0.72})`,
              borderStyle: widget.enabled ? "solid" : "dashed",
              opacity: widget.enabled ? 1 : 0.42,
              transform: `scale(${widget.scale})`,
              transformOrigin: scaleOrigin(widget.anchor),
            }}
            role="button"
            tabIndex={0}
            aria-label={`${widget.label}, anchored ${widget.anchor.replace(/_/g, " ")}, x ${widget.x}, y ${widget.y}`}
            onPointerDown={(event) => beginDrag(event, widget)}
            onPointerMove={moveDrag}
            onPointerUp={endDrag}
            onPointerCancel={endDrag}
          >
            <WidgetPreview id={widget.id} />
          </div>
        </div>
      ))}

      <div
        className="absolute left-3 bottom-3 mono text-[10px] px-2 py-1 rounded-[4px]"
        style={{
          background: "rgba(8,10,14,0.72)",
          border: "1px solid var(--border-subtle)",
          color: "var(--text-tertiary)",
        }}
      >
        {selected
          ? `${selected.label} · x ${selected.x} · y ${selected.y} · 8px grid`
          : "Drag widgets · 8px snap · arrow keys nudge"}
      </div>
    </div>
  );
}
