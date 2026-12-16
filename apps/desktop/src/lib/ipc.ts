import { commands, events } from "./bindings.generated";
import * as fx from "./fixtures";
import type {
  AccountSummary,
  AppInfo,
  AutoProfileEvent,
  AutoProfileRule,
  AutoProfilesState,
  BundleExport,
  CrashFixResult,
  CrashSignature,
  DeviceCodeInfo,
  DownloadProgress,
  GameDiagnosis,
  GameLogLine,
  GameStateEvent,
  HudSyncStatus,
  HudWidget,
  InstanceMod,
  LoaderKind,
  LocalWorldScan,
  PerformancePresetStatus,
  PlaytimeStats,
  PreflightReport,
  ProfileSummary,
  RendererPreference,
  RendererStatus,
  SessionStats,
  SnapshotRestoreResult,
  SnapshotSummary,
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

function simulateInstall(onProgress?: (progress: DownloadProgress) => void): Promise<number> {
  if (!onProgress) return Promise.resolve(766);
  return new Promise((resolve) => {
    const phases = ["manifest", "client", "libraries", "assets", "java", "launch"];
    let step = 0;
    const timer = window.setInterval(() => {
      const phase = phases[Math.min(step, phases.length - 1)];
      const done = Math.min(step + 1, phases.length);
      onProgress({ phase, done, total: phases.length, label: `preview · ${phase}` });
      step += 1;
      if (step >= phases.length) {
        window.clearInterval(timer);
        window.setTimeout(() => resolve(766), 180);
      }
    }, 280);
  });
}

let mockSnapshots: SnapshotSummary[] = [
  {
    id: 2,
    profileId: "hypixel-189",
    reason: "Before install 1.8.9",
    createdAt: Math.floor(Date.now() / 1000) - 7200,
    sizeBytes: 1460,
  },
  {
    id: 1,
    profileId: "hypixel-189",
    reason: "Manual snapshot",
    createdAt: Math.floor(Date.now() / 1000) - 86400,
    sizeBytes: 1380,
  },
];

export const api = {
  appInfo: () => live<AppInfo>(() => commands.appInfo(), () => fx.appInfo),

  accounts: () => live<AccountSummary[]>(() => commands.listAccounts(), () => fx.accounts),

  accountSkin: (uuid: string) =>
    live<string | null>(() => commands.accountSkin(uuid), () => null),

  startMicrosoftLogin: () =>
    live<DeviceCodeInfo>(
      () => commands.startMicrosoftLogin(),
      () => ({
        userCode: "ABCD-1234",
        verificationUri: "https://microsoft.com/link",
        message: "Preview only — open the link and enter the code.",
        interval: 5,
        expiresIn: 900,
      }),
    ),

  pollMicrosoftLogin: () =>
    live<AccountSummary | null>(
      () => commands.pollMicrosoftLogin(),
      () => ({
        uuid: "preview-msa",
        name: "PreviewMSA",
        kind: "microsoft",
        active: true,
        skinHue: 212,
      }),
    ),

  createOfflineAccount: (uuid: string, name: string, skinHue: number) =>
    live<AccountSummary>(
      () => commands.createOfflineAccount(uuid, name, skinHue),
      () => ({ uuid, name, kind: "offline", active: true, skinHue }),
    ),

  selectAccount: (uuid: string) =>
    live<null>(
      () => commands.selectAccount(uuid),
      () => {
        for (const account of fx.accounts) account.active = account.uuid === uuid;
        return null;
      },
    ),

  profiles: () =>
    live<ProfileSummary[]>(
      () => commands.listProfiles(),
      () => fx.profiles.map((profile) => ({ ...profile })),
    ),

  versions: () => live<VersionRow[]>(() => commands.listVersions(), () => fx.versions),

  preflight: (profileId: string) =>
    live<PreflightReport>(
      () => commands.preflight(profileId),
      () => {
        const profile = fx.profiles.find((item) => item.id === profileId);
        return profile
          ? fx.preflight(profile.mcVersion, profile.ramGb, profile.modCount, profile.loader)
          : fx.preflight("1.8.9", 2, 0, "vanilla");
      },
    ),

  preflightDraft: (mcVersion: string, ramGb: number, modCount: number, loader: LoaderKind) =>
    live<PreflightReport>(
      () => commands.preflightDraft(mcVersion, ramGb, modCount, loader),
      () => fx.preflight(mcVersion, ramGb, modCount, loader),
    ),

  crashSignatures: () =>
    live<CrashSignature[]>(() => commands.crashSignatures(), () => fx.crashSignatures),

  analyzeLog: (text: string) =>
    live<CrashSignature | null>(() => commands.analyzeLog(text), () => fx.detectSignature(text)),

  lastSessionStats: (profileId: string) =>
    live<SessionStats | null>(
      () => commands.lastSessionStats(profileId),
      () => null,
    ),

  playtimeStats: () =>
    live<PlaytimeStats>(() => commands.playtimeStats(), () => fx.playtimeStats),

  scanLocalWorlds: () =>
    live<LocalWorldScan>(() => commands.scanLocalWorlds(), () => fx.localWorldScan),

  redactLog: (text: string) =>
    live<string>(
      () => commands.redactLog(text),
      () => text.replace(/[A-Z]:\\Users\\[^\\]+/g, "C:\\Users\\<REDACTED>"),
    ),

  hudSyncStatus: () => live<HudSyncStatus>(() => commands.hudSyncStatus(), () => fx.hudSync),

  hudLayout: () => live<HudWidget[]>(() => commands.hudLayout(), () => fx.widgets),

  autoProfiles: () =>
    live<AutoProfilesState>(
      () => commands.autoProfiles(),
      () => ({
        rules: fx.autoProfiles.rules.map((rule) => ({ ...rule })),
        presets: [...fx.autoProfiles.presets],
      }),
    ),

  saveAutoProfiles: (rules: AutoProfileRule[]) =>
    live<AutoProfilesState>(
      () => commands.saveAutoProfiles(rules),
      () => ({
        rules: rules.map((rule) => ({ ...rule })),
        presets: [...fx.autoProfiles.presets],
      }),
    ),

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
    if (!IS_TAURI) return simulateInstall(onProgress);
    return live<number>(() => commands.installVersion(version), () => 0);
  },

  setProfileRam: (profileId: string, ramGb: number) =>
    live<null>(
      () => commands.setProfileRam(profileId, ramGb),
      () => null,
    ),

  setProfileRenderer: (profileId: string, renderer: RendererPreference) =>
    live<null>(
      () => commands.setProfileRenderer(profileId, renderer),
      () => {
        const profile = fx.profiles.find((item) => item.id === profileId);
        if (profile) profile.renderer = renderer;
        return null;
      },
    ),

  applyCrashFix: (profileId: string, signatureId: string, modFile?: string) =>
    live<CrashFixResult>(
      () => commands.applyCrashFix(profileId, signatureId, modFile ?? null),
      () => {
        const snapshot: SnapshotSummary = {
          id: mockSnapshots.length + 1,
          profileId,
          reason: "Before Crash Doctor fix",
          createdAt: Math.floor(Date.now() / 1000),
          sizeBytes: 1460,
        };
        mockSnapshots = [snapshot, ...mockSnapshots];
        if (signatureId === "oom-heap") {
          const profile = fx.profiles.find((item) => item.id === profileId);
          if (profile) profile.ramGb = Math.min(16, Math.max(6, profile.ramGb + 2));
          return { message: "Allocated RAM raised · snapshot saved", snapshot };
        }
        return { message: `Disabled ${modFile ?? "mod"} · snapshot saved`, snapshot };
      },
    ),

  performancePresetStatus: (profileId: string) =>
    live<PerformancePresetStatus | null>(
      () => commands.performancePresetStatus(profileId),
      () => null,
    ),

  installPerformancePreset: (profileId: string) =>
    live<PerformancePresetStatus>(
      () => commands.installPerformancePreset(profileId),
      () => ({
        preset: "performance",
        active: true,
        mods: [],
      }),
    ),

  installPerformanceVulkanPreset: (profileId: string) =>
    live<PerformancePresetStatus>(
      () => commands.installPerformanceVulkanPreset(profileId),
      () => ({
        preset: "performance-vulkan",
        active: true,
        mods: [],
      }),
    ),

  removePerformancePreset: (profileId: string) =>
    live<null>(
      () => commands.removePerformancePreset(profileId),
      () => null,
    ),

  createOrnitheProfile: () =>
    live<ProfileSummary>(
      () => commands.createOrnitheProfile(),
      () => fx.profiles.find((profile) => profile.loader === "ornithe") ?? fx.profiles[0],
    ),

  installArgentumPreset: (profileId: string) =>
    live<PerformancePresetStatus>(
      () => commands.installArgentumPreset(profileId),
      () => ({
        preset: "argentum",
        active: true,
        mods: [],
      }),
    ),

  apply189Performance: (profileId: string) =>
    live<number>(() => commands.apply189Performance(profileId), () => 2),

  exportBundle: (profileId: string) =>
    live<BundleExport>(
      () => commands.exportBundle(profileId),
      () => ({
        code: "VNT-84K2",
        json: JSON.stringify({ schema: 1, name: "Preview bundle" }, null, 2),
      }),
    ),

  importBundle: (json: string) =>
    live<ProfileSummary>(
      () => commands.importBundle(json),
      () => {
        const parsed = JSON.parse(json) as { name?: string };
        const base = fx.profiles[0];
        return { ...base, id: "bundle-preview", name: parsed.name ?? "Imported bundle" };
      },
    ),

  createProfile: (mcVersion: string, loader: LoaderKind, name: string) =>
    live<ProfileSummary>(
      () => commands.createProfile(mcVersion, loader, name),
      () => ({
        ...fx.profiles[0],
        id: `preview-${mcVersion}`,
        name,
        mcVersion,
        loader,
      }),
    ),

  deleteProfile: (profileId: string) =>
    live<null>(
      () => commands.deleteProfile(profileId),
      () => {
        const index = fx.profiles.findIndex((profile) => profile.id === profileId);
        if (index >= 0) fx.profiles.splice(index, 1);
        return null;
      },
    ),

  uninstallProfile: (profileId: string) =>
    live<null>(
      () => commands.uninstallProfile(profileId),
      () => {
        const profile = fx.profiles.find((item) => item.id === profileId);
        if (profile) {
          profile.installed = false;
          profile.modCount = 0;
          profile.lastPlayed = "Never";
        }
        return null;
      },
    ),

  listMods: (profileId: string) =>
    live<InstanceMod[]>(
      () => commands.listMods(profileId),
      () => [
        { filename: "sodium-fabric-0.6.13+mc1.21.4.jar", enabled: true, managed: true },
        { filename: "lithium-fabric-0.15.3+mc1.21.4.jar", enabled: true, managed: true },
        { filename: "old-mod.jar", enabled: false, managed: false },
      ],
    ),

  openSnapshotsFolder: () => live<null>(() => commands.openSnapshotsFolder(), () => null),

  verifyJava: (major: number) =>
    live<boolean>(() => commands.verifyJava(major), () => major !== 25),

  rendererStatus: (
    mcVersion: string,
    loader: LoaderKind,
    preference: RendererPreference,
  ) =>
    live<RendererStatus>(
      () => commands.rendererStatus(mcVersion, loader, preference),
      () => {
        const [major = 0, minor = 0, patch = 0] = mcVersion
          .split("-")[0]
          .split(".")
          .map((part) => Number.parseInt(part, 10));
        const supported =
          (loader === "fabric" || loader === "quilt") &&
          (major > 1 || minor > 18 || (minor === 18 && patch >= 2));
        const vulkanRuntime = true;
        const resolved: RendererPreference =
          preference === "auto"
            ? supported && vulkanRuntime
              ? "vulkan"
              : "opengl"
            : preference;
        return {
          preference,
          resolved,
          vulkanSupported: supported,
          vulkanRuntime,
          note: !supported
            ? "OpenGL only - VulkanMod needs 1.18.2+ on Fabric."
            : preference === "opengl"
              ? "OpenGL forced; Vantage keeps VulkanMod out of mods."
              : "VulkanMod installs and verifies automatically on launch.",
        };
      },
    ),

  listSnapshots: (profileId: string) =>
    live<SnapshotSummary[]>(
      () => commands.listSnapshots(profileId),
      () => mockSnapshots.filter((snapshot) => snapshot.profileId === profileId),
    ),

  createSnapshot: (profileId: string, reason: string) =>
    live<SnapshotSummary>(
      () => commands.createSnapshot(profileId, reason),
      () => {
        const snapshot: SnapshotSummary = {
          id: mockSnapshots.length + 1,
          profileId,
          reason,
          createdAt: Math.floor(Date.now() / 1000),
          sizeBytes: 1460,
        };
        mockSnapshots = [snapshot, ...mockSnapshots];
        return snapshot;
      },
    ),

  applyHudPreset: (presetName: string) =>
    live<HudWidget[]>(
      () => commands.applyHudPreset(presetName),
      () => {
        const enabledByPreset: Record<string, string[]> = {
          "Minimal PvP": ["fps", "keystrokes", "cps"],
          "Survival Focus": ["fps", "keystrokes"],
          "Tech Grid": ["fps", "cps"],
          Clean: ["fps"],
        };
        const enabled = new Set(enabledByPreset[presetName] ?? ["fps"]);
        return fx.widgets.map((widget) => ({ ...widget, enabled: enabled.has(widget.id) }));
      },
    ),

  restoreSnapshot: (snapshotId: number) =>
    live<SnapshotRestoreResult>(
      () => commands.restoreSnapshot(snapshotId),
      () => {
        const snapshot = mockSnapshots.find((item) => item.id === snapshotId);
        const profile = fx.profiles.find((item) => item.id === snapshot?.profileId);
        if (!profile) throw new Error(`unknown snapshot ${snapshotId}`);
        return {
          profile,
          filesWritten: 0,
          modsEnabled: 0,
          modsDisabled: 0,
          extraModsDisabled: 0,
          missingMods: [],
        };
      },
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

export async function onAutoProfile(
  callback: (event: AutoProfileEvent) => void,
): Promise<() => void> {
  if (!IS_TAURI) return () => {};
  return events.hudAutoProfile.listen((event) => {
    callback(event.payload as AutoProfileEvent);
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
