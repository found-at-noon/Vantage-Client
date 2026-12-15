import * as Slider from "@radix-ui/react-slider";
import * as Switch from "@radix-ui/react-switch";
import { AlertTriangle, Check, X } from "lucide-react";
import type { ReactNode } from "react";
import { joinClass } from "../lib/format";
import type { CheckState } from "../lib/types";

type PillTone = "neutral" | "ready" | "warn" | "error" | "legacy" | "accent" | "guide";

export function Pill({
  tone = "neutral",
  dot = false,
  mono = false,
  children,
}: {
  tone?: PillTone;
  dot?: boolean;
  mono?: boolean;
  children: ReactNode;
}) {
  return (
    <span className={joinClass("pill", tone !== "neutral" && `pill--${tone}`, mono && "mono")}>
      {dot ? <span className="pill-dot" aria-hidden="true" /> : null}
      {children}
    </span>
  );
}

export function Avatar({
  name,
  skin,
  active = true,
  size = 24,
}: {
  name: string;
  skin?: string | null;
  active?: boolean;
  size?: number;
}) {
  return (
    <span
      className={joinClass(
        "avatar-square",
        !active && "avatar-square--alt",
        skin && "avatar-square--skin",
      )}
      aria-hidden="true"
      style={{ width: size, height: size }}
    >
      {skin ? (
        <img className="avatar-skin" src={skin} alt="" draggable={false} />
      ) : (
        name.slice(0, 1).toUpperCase()
      )}
    </span>
  );
}

export function Toggle({
  checked,
  onCheckedChange,
  label,
  disabled,
}: {
  checked: boolean;
  onCheckedChange: (value: boolean) => void;
  label: string;
  disabled?: boolean;
}) {
  return (
    <Switch.Root
      className="switch"
      checked={checked}
      onCheckedChange={onCheckedChange}
      aria-label={label}
      disabled={disabled}
    >
      <Switch.Thumb asChild>
        <span />
      </Switch.Thumb>
    </Switch.Root>
  );
}

export function SliderRow({
  label,
  value,
  min,
  max,
  step,
  onChange,
  display,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  onChange: (value: number) => void;
  display: string;
}) {
  return (
    <div>
      <div className="flex items-center justify-between mb-2">
        <span className="row-sub">{label}</span>
        <span className="num text-sm">{display}</span>
      </div>
      <Slider.Root
        className="slider"
        value={[value]}
        min={min}
        max={max}
        step={step}
        onValueChange={(next) => onChange(next[0] ?? value)}
      >
        <Slider.Track className="slider-track">
          <Slider.Range className="slider-range" />
        </Slider.Track>
        <Slider.Thumb className="slider-thumb" aria-label={label} />
      </Slider.Root>
    </div>
  );
}

export function Segmented<T extends string>({
  options,
  value,
  onChange,
}: {
  options: Array<{ value: T; label: string; disabled?: boolean; title?: string }>;
  value: T;
  onChange: (value: T) => void;
}) {
  return (
    <div className="chip-row" role="group">
      {options.map((option) => (
        <button
          key={option.value}
          type="button"
          className="chip"
          aria-pressed={value === option.value}
          disabled={option.disabled}
          title={option.title}
          onClick={() => onChange(option.value)}
        >
          {option.label}
        </button>
      ))}
    </div>
  );
}

export function CheckRow({
  state,
  label,
  detail,
}: {
  state: CheckState;
  label: string;
  detail: string;
}) {
  return (
    <div className="check-row">
      <span className={`check-icon check-icon--${state}`}>
        {state === "ok" ? (
          <Check size={12} />
        ) : state === "warn" ? (
          <AlertTriangle size={12} />
        ) : (
          <X size={12} />
        )}
      </span>
      <div className="min-w-0">
        <div className="row-title">{label}</div>
        <div className="row-sub">{detail}</div>
      </div>
    </div>
  );
}

export function StatTile({
  label,
  value,
  unit,
}: {
  label: string;
  value: string;
  unit?: string;
}) {
  return (
    <div className="stat-tile">
      <div className="stat-tile-label">{label}</div>
      <div className="stat-tile-value">
        {value}
        {unit ? <span className="stat-tile-unit">{unit}</span> : null}
      </div>
    </div>
  );
}
