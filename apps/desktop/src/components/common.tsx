import * as Slider from "@radix-ui/react-slider";
import * as Switch from "@radix-ui/react-switch";
import type { ReactNode } from "react";
import type { CheckState } from "../lib/types";
import { joinClass } from "../lib/format";
import { AlertTriangle, Check, X } from "lucide-react";

type PillTone = "neutral" | "ready" | "active" | "warn" | "error" | "legacy" | "teal";

export function Pill({
  tone = "neutral",
  dot = false,
  children,
}: {
  tone?: PillTone;
  dot?: boolean;
  children: ReactNode;
}) {
  return (
    <span className={joinClass("pill", tone !== "neutral" && `pill-${tone}`)}>
      {dot ? <i className="pill-dot" /> : null}
      {children}
    </span>
  );
}

export function Avatar({
  name,
  hue,
  size = 20,
}: {
  name: string;
  hue: number;
  size?: number;
}) {
  return (
    <span
      className="avatar"
      aria-hidden="true"
      style={{
        width: size,
        height: size,
        fontSize: Math.max(9, Math.round(size * 0.42)),
        background: `linear-gradient(145deg, hsl(${hue} 62% 46%), hsl(${hue + 24} 58% 32%))`,
      }}
    >
      {name.slice(0, 1).toUpperCase()}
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
        <span className="text-[var(--text-secondary)] text-[12px]">{label}</span>
        <span className="num text-[12px] text-[var(--text-primary)]">{display}</span>
      </div>
      <Slider.Root
        className="slider"
        value={[value]}
        min={min}
        max={max}
        step={step}
        onValueChange={(next) => onChange(next[0] ?? value)}
      >
        <Slider.Track className="track">
          <Slider.Range className="range" />
        </Slider.Track>
        <Slider.Thumb className="thumb" aria-label={label} />
      </Slider.Root>
    </div>
  );
}

export function Segmented<T extends string>({
  options,
  value,
  onChange,
}: {
  options: Array<{ value: T; label: string }>;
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
          onClick={() => onChange(option.value)}
        >
          {option.label}
        </button>
      ))}
    </div>
  );
}

export function CheckRow({ state, label, detail }: { state: CheckState; label: string; detail: string }) {
  return (
    <div className="check-row">
      <span className={`check-icon ${state}`}>
        {state === "ok" ? <Check size={12} /> : state === "warn" ? <AlertTriangle size={12} /> : <X size={12} />}
      </span>
      <div className="min-w-0">
        <div className="row-title">{label}</div>
        <div className="row-sub">{detail}</div>
      </div>
    </div>
  );
}

export function KeyValue({ k, v }: { k: string; v: ReactNode }) {
  return (
    <div className="kv">
      <span className="k">{k}</span>
      <span className="v">{v}</span>
    </div>
  );
}

export function StatBlock({ label, value, unit }: { label: string; value: string; unit?: string }) {
  return (
    <div>
      <div className="stat-label">{label}</div>
      <div className="stat-value">
        {value}
        {unit ? <small>{unit}</small> : null}
      </div>
    </div>
  );
}
