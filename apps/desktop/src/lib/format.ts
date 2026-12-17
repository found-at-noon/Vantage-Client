/** Small formatting helpers shared by every screen. */

export function joinClass(...values: Array<string | false | null | undefined>): string {
  return values.filter(Boolean).join(" ");
}

export function titleCase(value: string): string {
  return value
    .replace(/_/g, " ")
    .replace(/\b\w/g, (char) => char.toUpperCase());
}

export function shortVersion(version: string): string {
  return version.length > 0 ? version : "—";
}

export function percent(value: number): string {
  return `${Math.round(value)}%`;
}

export function memoryLabel(gb: number): string {
  return `${gb.toFixed(gb % 1 === 0 ? 0 : 1)} GB`;
}

export function formatDuration(seconds: number): string {
  const total = Math.max(0, Math.round(seconds));
  const days = Math.floor(total / 86_400);
  const hours = Math.floor((total % 86_400) / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const rest = total % 60;
  if (days > 0) return `${days}d ${hours}h`;
  if (hours > 0) return `${hours}h ${String(minutes).padStart(2, "0")}m`;
  if (minutes > 0) return `${minutes}m ${String(rest).padStart(2, "0")}s`;
  return `${rest}s`;
}

export function formatRelativeTime(
  unixSeconds: number,
  fallback = "Never",
  nowSeconds = Math.floor(Date.now() / 1000),
): string {
  if (!Number.isFinite(unixSeconds) || unixSeconds <= 0) return fallback;
  const diff = Math.max(0, nowSeconds - Math.floor(unixSeconds));
  if (diff < 60) return "just now";
  if (diff < 3600) return `${Math.floor(diff / 60)}m ago`;
  if (diff < 86_400) return `${Math.floor(diff / 3600)}h ago`;
  if (diff < 172_800) return "Yesterday";
  if (diff < 604_800) return `${Math.floor(diff / 86_400)} days ago`;
  if (diff < 1_209_600) return "Last week";
  if (diff < 2_592_000) return `${Math.floor(diff / 604_800)} weeks ago`;
  return formatShortDate(unixSeconds);
}

export function formatShortDate(unixSeconds: number): string {
  return new Intl.DateTimeFormat("en", {
    month: "short",
    day: "numeric",
    year: "numeric",
  }).format(new Date(unixSeconds * 1000));
}

export function formatMonthDay(unixSeconds: number): string {
  return new Intl.DateTimeFormat("en", {
    month: "short",
    day: "numeric",
  }).format(new Date(unixSeconds * 1000));
}

export function formatDateTime(unixSeconds: number): string {
  return new Intl.DateTimeFormat("en", {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  }).format(new Date(unixSeconds * 1000));
}

export function formatDayLabel(day: string): string {
  const parsed = new Date(`${day}T00:00:00Z`);
  if (Number.isNaN(parsed.getTime())) return day;
  return new Intl.DateTimeFormat("en", {
    month: "short",
    day: "numeric",
    timeZone: "UTC",
  }).format(parsed);
}
