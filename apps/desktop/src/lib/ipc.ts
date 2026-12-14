import { commands, events } from "./bindings.generated";
import * as fx from "./fixtures";
import type {
  AccountSummary,
  AppInfo,
  CrashSignature,
  DownloadProgress,
  GameDiagnosis,
  GameLogLine,
  GameStateEvent,
  HudSyncStatus,
  HudWidget,
  PreflightReport,
  ProfileSummary,
  ShareCodeResult,
  VersionRow,
} from "./types";

/**
 * The only module allowed to touch the generated bindings.
 * Outside Tauri (browser preview) it serves the Rust-shaped fixtures instead.
 */
export const IS_TAURI =
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

function live<T>(run: () => Promise<unknown>, mock: () => T | Promise<T>): Promise<T> {
  if (!IS_TAURI) return Promise.resolve().then(mock);
  return run() as Promise<T>;
}

/** Browser-only preview progress so the UI still animates without a backend. */
function simulateInstall(onProgress?: (progress: DownloadProgress) => void): void {
  if (!onProgress) return;
  const phases = ["manifest", "client", "libraries", "assets", "java", "launch"];
  let step = 0;
  const timer = window.setInterval(() => {
    const phase = phases[Math.min(step, phases.length - 1)];
    const done = Math.min(step + 1, phases.length);
    onProgress({ phase, done, total: phases.length, label: `preview · ${phase}` });
    step += 1;
    if (step >= phases.length) window.clearInterval(timer);
  }, 280);
}

export const api = {
  appInfo: () => live<AppInfo>(() => commands.appInfo(), () => fx.appInfo),

  accounts: () => live<AccountSummary[]>(() => commands.listAccounts(), () => fx.accounts),

  profiles: () => live<ProfileSummary[]>(() => commands.listProfiles(), () => fx.profiles),

  versions: () => live<VersionRow[]>(() => commands.listVersions(), () => fx.versions),

  preflight: (mcVersion: string, ramGb: number, modCount: number) =>
    live<PreflightReport>(
      () => commands.preflight(mcVersion, ramGb, modCount),
      () => fx.preflight(mcVersion, ramGb, modCount),
    ),

  crashSignatures: () =>
    live<CrashSignature[]>(() => commands.crashSignatures(), () => fx.crashSignatures),

  analyzeLog: (text: string) =>
    live<CrashSignature | null>(() => commands.analyzeLog(text), () => fx.detectSignature(text)),

  redactLog: (text: string) =>
    live<string>(
      () => commands.redactLog(text),
      () => text.replace(/[A-Z]:\\Users\\[^\\]+/g, "C:\\Users\\<REDACTED>"),
    ),

  validateShareCode: (code: string) =>
    live<ShareCodeResult>(
      () => commands.validateShareCode(code),
      () => ({ valid: fx.isValidShareCode(code), normalized: fx.normalizeShareCode(code) }),
    ),

  hudSyncStatus: () => live<HudSyncStatus>(() => commands.hudSyncStatus(), () => fx.hudSync),

  hudLayout: () => live<HudWidget[]>(() => commands.hudLayout(), () => fx.widgets),

  syncHudLayout: (widgets: HudWidget[]) =>
    live<HudSyncStatus>(
      () => commands.syncHudLayout(widgets),
      () => ({
        ...fx.hudSync,
        acceptedWidgets: widgets.length,
        lastMessageBytes: 28 + widgets.length * 46,
      }),
    ),

  installVersion: (version: string, onProgress?: (progress: DownloadProgress) => void) => {
    if (!IS_TAURI) simulateInstall(onProgress);
    return live<number>(
      () => commands.installVersion(version),
      () => (onProgress ? 766 : 0),
    );
  },

  setProfileRam: (profileId: string, ramGb: number) =>
    live<null>(
      () => commands.setProfileRam(profileId, ramGb),
      () => null,
    ),

  recentLogs: () =>
    live<GameLogLine[]>(() => commands.recentLogs(), () => []),

  launch: (profileId: string) =>
    live<ProfileSummary>(() => commands.launchProfile(profileId), () => {
      const profile = fx.profiles.find((item) => item.id === profileId);
      if (!profile) throw new Error(`unknown profile ${profileId}`);
      return profile;
    }),
};

export async function onDownloadProgress(
  callback: (progress: DownloadProgress) => void,
): Promise<() => void> {
  if (!IS_TAURI) return () => {};
  return events.downloadProgress.listen((event) => {
    callback(event.payload as DownloadProgress);
  });
}

export async function onGameLog(callback: (line: GameLogLine) => void): Promise<() => void> {
  if (!IS_TAURI) return () => {};
  return events.gameLog.listen((event) => {
    callback(event.payload as GameLogLine);
  });
}

export async function onGameState(
  callback: (state: GameStateEvent) => void,
): Promise<() => void> {
  if (!IS_TAURI) return () => {};
  return events.gameState.listen((event) => {
    callback(event.payload as GameStateEvent);
  });
}

export async function onGameDiagnosis(
  callback: (diagnosis: GameDiagnosis) => void,
): Promise<() => void> {
  if (!IS_TAURI) return () => {};
  return events.gameDiagnosis.listen((event) => {
    callback(event.payload as GameDiagnosis);
  });
}

export async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    return false;
  }
}
