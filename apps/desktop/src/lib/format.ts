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
