import * as Dialog from "@radix-ui/react-dialog";
import { RotateCcw, X } from "lucide-react";
import {
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent as ReactKeyboardEvent,
  type PointerEvent as ReactPointerEvent,
} from "react";
import type { SkinVariant } from "../lib/skins";

type CssVars = Record<`--${string}`, string | number>;
const cssVars = (vars: CssVars) => vars as CSSProperties;

export interface Rotation {
  x: number;
  y: number;
}

interface UvFace {
  className: string;
  ux: number;
  uy: number;
  uw: number;
  uh: number;
}

interface CuboidProps {
  x: number;
  y: number;
  z: number;
  w: number;
  h: number;
  d: number;
  faces: UvFace[];
  texture: string | null;
  texW: number;
  texH: number;
  overlay?: boolean;
}

function boxFaces(texX: number, texY: number, w: number, h: number, d: number): UvFace[] {
  return [
    { className: "mc-face--front", ux: texX + d, uy: texY + d, uw: w, uh: h },
    { className: "mc-face--back", ux: texX + d + w + d, uy: texY + d, uw: w, uh: h },
    { className: "mc-face--left", ux: texX, uy: texY + d, uw: d, uh: h },
    { className: "mc-face--right", ux: texX + d + w, uy: texY + d, uw: d, uh: h },
    { className: "mc-face--top", ux: texX + d, uy: texY, uw: w, uh: d },
    { className: "mc-face--bottom", ux: texX + d + w, uy: texY, uw: w, uh: d },
  ];
}

function capeFaces(attached: boolean): UvFace[] {
  const outer = { ux: 1, uy: 1, uw: 10, uh: 16 };
  const inner = { ux: 12, uy: 1, uw: 10, uh: 16 };
  return [
    { className: "mc-face--front", ...(attached ? inner : outer) },
    { className: "mc-face--back", ...(attached ? outer : inner) },
    {
      className: "mc-face--left",
      ux: attached ? 11 : 0,
      uy: 1,
      uw: 1,
      uh: 16,
    },
    {
      className: "mc-face--right",
      ux: attached ? 0 : 11,
      uy: 1,
      uw: 1,
      uh: 16,
    },
    { className: "mc-face--top", ux: 1, uy: 0, uw: 10, uh: 1 },
    { className: "mc-face--bottom", ux: 11, uy: 0, uw: 10, uh: 1 },
  ];
}

function Cuboid({
  x,
  y,
  z,
  w,
  h,
  d,
  faces,
  texture,
  texW,
  texH,
  overlay = false,
}: CuboidProps) {
  return (
    <div
      className={`mc-part${overlay ? " mc-part--overlay" : ""}`}
      style={cssVars({
        "--x": x,
        "--y": y,
        "--z": z,
        "--w": w,
        "--h": h,
        "--d": d,
        "--skin-texture": texture ? `url("${texture}")` : "none",
        "--tex-w": texW,
        "--tex-h": texH,
      })}
    >
      {faces.map((face) => (
        <div
          key={face.className}
          className={`mc-face ${face.className}`}
          style={cssVars({
            "--uw": face.uw,
            "--uh": face.uh,
            "--bpx": -face.ux,
            "--bpy": -face.uy,
          })}
        />
      ))}
    </div>
  );
}

interface Part {
  key: string;
  x: number;
  y: number;
  z: number;
  w: number;
  h: number;
  d: number;
  texX: number;
  texY: number;
  overlay?: boolean;
}

function skinParts(variant: SkinVariant): Part[] {
  const armWidth = variant === "slim" ? 3 : 4;
  const armX = 4 + armWidth / 2;
  return [
    { key: "head", x: 0, y: -12, z: 0, w: 8, h: 8, d: 8, texX: 0, texY: 0 },
    { key: "body", x: 0, y: -2, z: 0, w: 8, h: 12, d: 4, texX: 16, texY: 16 },
    {
      key: "right-arm",
      x: -armX,
      y: -2,
      z: 0,
      w: armWidth,
      h: 12,
      d: 4,
      texX: 40,
      texY: 16,
    },
    {
      key: "left-arm",
      x: armX,
      y: -2,
      z: 0,
      w: armWidth,
      h: 12,
      d: 4,
      texX: 32,
      texY: 48,
    },
    { key: "right-leg", x: -2, y: 10, z: 0, w: 4, h: 12, d: 4, texX: 0, texY: 16 },
    { key: "left-leg", x: 2, y: 10, z: 0, w: 4, h: 12, d: 4, texX: 16, texY: 48 },
    {
      key: "hat",
      x: 0,
      y: -12,
      z: 0,
      w: 8,
      h: 8,
      d: 8,
      texX: 32,
      texY: 0,
      overlay: true,
    },
    {
      key: "jacket",
      x: 0,
      y: -2,
      z: 0,
      w: 8,
      h: 12,
      d: 4,
      texX: 16,
      texY: 32,
      overlay: true,
    },
    {
      key: "right-sleeve",
      x: -armX,
      y: -2,
      z: 0,
      w: armWidth,
      h: 12,
      d: 4,
      texX: 40,
      texY: 32,
      overlay: true,
    },
    {
      key: "left-sleeve",
      x: armX,
      y: -2,
      z: 0,
      w: armWidth,
      h: 12,
      d: 4,
      texX: 48,
      texY: 48,
      overlay: true,
    },
    {
      key: "right-pant",
      x: -2,
      y: 10,
      z: 0,
      w: 4,
      h: 12,
      d: 4,
      texX: 0,
      texY: 32,
      overlay: true,
    },
    {
      key: "left-pant",
      x: 2,
      y: 10,
      z: 0,
      w: 4,
      h: 12,
      d: 4,
      texX: 0,
      texY: 48,
      overlay: true,
    },
  ];
}

function rotationStyle(rotation: Rotation): CSSProperties {
  return {
    transform: `rotateX(${rotation.x}deg) rotateY(${rotation.y}deg)`,
  };
}

export function SkinModel3D({
  texture,
  variant = "classic",
  capeTexture = null,
  rotation = { x: 0, y: 0 },
}: {
  texture: string | null;
  variant?: SkinVariant;
  capeTexture?: string | null;
  rotation?: Rotation;
}) {
  return (
    <div className="mc-stage mc-stage--skin" aria-hidden="true">
      <div className="mc-rig" style={rotationStyle(rotation)}>
        {skinParts(variant).map((part) => (
          <Cuboid
            key={part.key}
            x={part.x}
            y={part.y}
            z={part.z}
            w={part.w}
            h={part.h}
            d={part.d}
            faces={boxFaces(part.texX, part.texY, part.w, part.h, part.d)}
            texture={texture}
            texW={64}
            texH={64}
            overlay={part.overlay}
          />
        ))}
        {capeTexture ? (
          <Cuboid
            x={0}
            y={0}
            z={-2.75}
            w={10}
            h={16}
            d={1}
            faces={capeFaces(true)}
            texture={capeTexture}
            texW={64}
            texH={32}
          />
        ) : null}
      </div>
    </div>
  );
}

export function CapeModel3D({
  texture,
  rotation = { x: 0, y: 0 },
}: {
  texture: string | null;
  rotation?: Rotation;
}) {
  return (
    <div className="mc-stage mc-stage--cape" aria-hidden="true">
      <div className="mc-rig" style={rotationStyle(rotation)}>
        <Cuboid
          x={0}
          y={0}
          z={0}
          w={10}
          h={16}
          d={1}
          faces={capeFaces(false)}
          texture={texture}
          texW={64}
          texH={32}
        />
      </div>
    </div>
  );
}

export interface ViewerTarget {
  kind: "skin" | "cape";
  title: string;
  subtitle: string;
  texture: string | null;
  variant?: SkinVariant;
  capeTexture?: string | null;
}

function defaultRotation(kind: ViewerTarget["kind"]): Rotation {
  return kind === "skin" ? { x: -6, y: -26 } : { x: -6, y: 24 };
}

function clampTilt(value: number): number {
  return Math.max(-78, Math.min(78, value));
}

function ViewerContent({ target }: { target: ViewerTarget }) {
  const [rotation, setRotation] = useState<Rotation>(() =>
    defaultRotation(target.kind),
  );
  const [dragging, setDragging] = useState(false);
  const drag = useRef<{
    pointerId: number;
    startX: number;
    startY: number;
    base: Rotation;
  } | null>(null);

  const beginDrag = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (event.pointerType === "mouse" && event.button !== 0) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    drag.current = {
      pointerId: event.pointerId,
      startX: event.clientX,
      startY: event.clientY,
      base: rotation,
    };
    setDragging(true);
  };

  const moveDrag = (event: ReactPointerEvent<HTMLDivElement>) => {
    const active = drag.current;
    if (!active || active.pointerId !== event.pointerId) return;
    const dx = event.clientX - active.startX;
    const dy = event.clientY - active.startY;
    setRotation({
      x: clampTilt(active.base.x - dy * 0.55),
      y: active.base.y + dx * 0.65,
    });
  };

  const endDrag = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (drag.current?.pointerId !== event.pointerId) return;
    drag.current = null;
    setDragging(false);
    if (event.currentTarget.hasPointerCapture(event.pointerId)) {
      event.currentTarget.releasePointerCapture(event.pointerId);
    }
  };

  const handleKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    const step = 15;
    switch (event.key) {
      case "ArrowLeft":
        setRotation((current) => ({ ...current, y: current.y - step }));
        break;
      case "ArrowRight":
        setRotation((current) => ({ ...current, y: current.y + step }));
        break;
      case "ArrowUp":
        setRotation((current) => ({
          ...current,
          x: clampTilt(current.x + step),
        }));
        break;
      case "ArrowDown":
        setRotation((current) => ({
          ...current,
          x: clampTilt(current.x - step),
        }));
        break;
      default:
        return;
    }
    event.preventDefault();
  };

  return (
    <Dialog.Portal>
      <Dialog.Overlay className="modal-overlay" />
      <Dialog.Content
        className="modal-content viewer-dialog"
        onKeyDown={handleKeyDown}
      >
        <div className="skin-dialog-head">
          <div className="min-w-0">
            <Dialog.Title className="skin-dialog-title">{target.title}</Dialog.Title>
            <Dialog.Description className="skin-dialog-sub">
              {target.subtitle}
            </Dialog.Description>
          </div>
          <Dialog.Close asChild>
            <button
              type="button"
              className="chrome-btn shrink-0"
              aria-label="Close 3D preview"
            >
              <X size={15} />
            </button>
          </Dialog.Close>
        </div>

        <div
          className={`viewer-stage${dragging ? " viewer-stage--dragging" : ""}`}
          role="group"
          tabIndex={0}
          aria-label="3D preview. Drag or use arrow keys to rotate."
          onPointerDown={beginDrag}
          onPointerMove={moveDrag}
          onPointerUp={endDrag}
          onPointerCancel={endDrag}
          onLostPointerCapture={endDrag}
        >
          {target.kind === "skin" ? (
            <SkinModel3D
              texture={target.texture}
              variant={target.variant ?? "classic"}
              capeTexture={target.capeTexture ?? null}
              rotation={rotation}
            />
          ) : (
            <CapeModel3D texture={target.texture} rotation={rotation} />
          )}
          <span className="viewer-drag-hint">Drag to rotate · arrow keys work too</span>
        </div>

        <div className="viewer-footer">
          <button
            type="button"
            className="skin-quiet-action"
            onClick={() => setRotation(defaultRotation(target.kind))}
          >
            <RotateCcw size={12} /> Reset view
          </button>
          <Dialog.Close asChild>
            <button type="button" className="btn btn--sm">
              Done
            </button>
          </Dialog.Close>
        </div>
      </Dialog.Content>
    </Dialog.Portal>
  );
}

export function ModelViewerDialog({
  target,
  onClose,
}: {
  target: ViewerTarget | null;
  onClose: () => void;
}) {
  return (
    <Dialog.Root
      open={target !== null}
      onOpenChange={(nextOpen) => {
        if (!nextOpen) onClose();
      }}
    >
      {target ? <ViewerContent target={target} /> : null}
    </Dialog.Root>
  );
}
