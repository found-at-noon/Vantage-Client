import type { ProfileSummary } from "./types";

/** Most recently played profiles first; never-played profiles fall back to list order. */
export function sortProfilesByRecency(profiles: ProfileSummary[]): ProfileSummary[] {
  return [...profiles].sort(
    (left, right) =>
      right.lastPlayedAt - left.lastPlayedAt || Number(right.pinned) - Number(left.pinned),
  );
}

/** The most recently played profiles for the Home screen. */
export function recentProfiles(profiles: ProfileSummary[], limit = 3): ProfileSummary[] {
  return sortProfilesByRecency(profiles).slice(0, limit);
}
