import type {
  AccountSummary,
  AppInfo,
  AutoProfilesState,
  CheckState,
  CrashSignature,
  HudSyncStatus,
  HudWidget,
  LoaderKind,
  LocalWorldScan,
  LogLine,
  McEra,
  PlaytimeStats,
  PreflightReport,
  ProfileSummary,
  VersionRow,
} from "./types";
import { eraLabels } from "./labels";

/**
 * Preview fixtures. These mirror the Rust seed data 1:1 so the interface can be
 * developed and reviewed in a browser. In the Tauri app every value below comes
 * from the Rust host — this module is never bundled into a release build's data
 * path because `IS_TAURI` short-circuits it.
 */

export { eraLabels, loaderLabels } from "./labels";

export function classifyEra(version: string): McEra {
  if (/^1\.(7|8|9|10|11|12)/.test(version)) return "legacy_pvp";
  if (version.startsWith("1.20") || version.startsWith("1.21")) return "modern";
  if (version.startsWith("1.")) return "classic";
  return "snapshot";
}

export function requiredJava(era: McEra): number {
  if (era === "legacy_pvp") return 8;
  if (era === "classic") return 17;
  return 21;
}

export function runtimeLabel(era: McEra): string {
  return era === "legacy_pvp" ? "Temurin 8" : era === "classic" ? "Temurin 17" : "Temurin 21";
}

const readyMadeIds = new Set(["hypixel-189", "smp-1214", "vanilla-204", "ornithe-189"]);

const makeProfile = (
  id: string,
  name: string,
  mcVersion: string,
  loader: LoaderKind,
  modCount: number,
  ramGb: number,
  hudPreset: string,
  lastPlayed: string,
  playedAgoSeconds: number | null,
  pinned: boolean,
): ProfileSummary => {
  const era = classifyEra(mcVersion);
  const javaMajor = loader === "ornithe" ? 25 : requiredJava(era);
  return {
    id,
    name,
    mcVersion,
    era,
    loader,
    javaMajor,
    runtime: javaMajor === 25 ? "Temurin 25" : runtimeLabel(era),
    modCount,
    ramGb,
    hudPreset,
    renderer: "auto",
    lastPlayed,
    lastPlayedAt:
      playedAgoSeconds === null
        ? 0
        : Math.floor(Date.now() / 1000) - playedAgoSeconds,
    pinned,
    readyMade: readyMadeIds.has(id),
    installed: true,
  };
};

export const profiles: ProfileSummary[] = [
  makeProfile("hypixel-189", "Hypixel 1.8.9 PvP", "1.8.9", "vantage_core", 0, 2, "Minimal PvP", "2 hours ago", 7200, true),
  makeProfile("smp-1214", "Performance 1.21.11 Fabric", "1.21.11", "fabric", 14, 6, "Survival Focus", "Yesterday", 86_400, true),
  makeProfile("tech-1122", "GTNH 1.12.2 Tech", "1.12.2", "forge", 82, 8, "Tech Grid", "4 days ago", 345_600, true),
  makeProfile("vanilla-204", "Vanilla+ 1.20.4", "1.20.4", "fabric", 12, 4, "Clean", "Last week", 604_800, false),
  makeProfile("legacy-1710", "Old Survival 1.7.10", "1.7.10", "forge", 26, 4, "Legacy Core", "3 weeks ago", 1_814_400, false),
  makeProfile("ornithe-189", "Hypixel 1.8.9 · Argentum", "1.8.9", "ornithe", 2, 3, "Minimal PvP", "Never", null, false),
];

export const accounts: AccountSummary[] = [
  {
    uuid: "0f1c2d3e-4a5b-6c7d-8e9f-0a1b2c3d4e5f",
    name: "Steve_PvP",
    kind: "microsoft",
    active: true,
    skinHue: 212,
  },
  {
    uuid: "9a8b7c6d-5e4f-3a2b-1c0d-9e8f7a6b5c4d",
    name: "RedstoneLab",
    kind: "microsoft",
    active: false,
    skinHue: 18,
  },
];

const versionRow = (id: string, released: string, installed: boolean, pinned: boolean): VersionRow => {
  const era = classifyEra(id);
  const modern = era !== "legacy_pvp";
  const loaders: LoaderKind[] = ["vanilla", "forge", "vantage_core"];
  if (modern) loaders.push("fabric", "quilt");
  if (id === "1.8.9") loaders.push("ornithe");
  if (era === "modern") loaders.push("neo_forge");
  return {
    id,
    label: `${id} · ${eraLabels[era]}`,
    era,
    javaMajor: requiredJava(era),
    runtime: runtimeLabel(era),
    loaders,
    hud: id === "1.7.10" ? "core" : "full",
    installed,
    pinned,
    released,
  };
};

export const versions: VersionRow[] = [
  versionRow("1.21.11", "Dec 2025", false, true),
  versionRow("1.21.4", "Dec 2024", true, true),
  versionRow("1.21.1", "Aug 2024", false, false),
  versionRow("1.20.6", "Apr 2024", false, false),
  versionRow("1.20.4", "Dec 2023", true, true),
  versionRow("1.19.4", "Mar 2023", false, false),
  versionRow("1.18.2", "Feb 2022", false, false),
  versionRow("1.16.5", "Jan 2021", false, false),
  versionRow("1.12.2", "Sep 2017", true, true),
  versionRow("1.8.9", "Dec 2015", true, true),
  versionRow("1.7.10", "Jun 2014", false, false),
];

export const widgets: HudWidget[] = [
  { id: "fps", label: "FPS Counter", category: "Performance", enabled: true, anchor: "top_left", x: 12, y: 12, scale: 1, opacity: 0.56 },
  { id: "keystrokes", label: "Keystrokes", category: "Combat", enabled: true, anchor: "top_right", x: 12, y: 12, scale: 1, opacity: 0.56 },
  { id: "cps", label: "CPS Counter", category: "Combat", enabled: true, anchor: "middle_left", x: 12, y: 96, scale: 1, opacity: 0.56 },
  { id: "coords", label: "Coordinates", category: "Survival", enabled: true, anchor: "bottom_center", x: 0, y: 48, scale: 1, opacity: 0.56 },
  { id: "armor", label: "Armor Durability", category: "Survival", enabled: false, anchor: "bottom_right", x: 12, y: 48, scale: 1, opacity: 0.56 },
  { id: "reach", label: "Reach Display", category: "Combat", enabled: false, anchor: "middle_left", x: 12, y: 32, scale: 1, opacity: 0.56 },
];

export const crashSignatures: CrashSignature[] = [
  {
    id: "oom-heap",
    title: "Java heap exhausted",
    severity: "fatal",
    rootCause:
      "The game ran out of allocated memory. This is the #1 cause of crashes on modded 1.12.2 and 1.19+ packs.",
    fixKind: "raise_ram",
    fixLabel: "Raise allocated RAM",
    fixDetail:
      "Vantage raises this profile's heap and saves a Time-Machine snapshot first. Keep at least 2 GB free for the OS.",
    needles: ["java.lang.outofmemoryerror", "java heap space"],
  },
  {
    id: "class-version",
    title: "Wrong Java version",
    severity: "fatal",
    rootCause:
      "The selected JRE is older than the Minecraft version requires (for example Java 8 launching 1.21).",
    fixKind: "guidance",
    fixLabel: "Verify the provisioned Java runtime",
    fixDetail:
      "Vantage already pins Temurin per era. Settings → Java & Memory can re-verify the runtime; if this repeats, reinstall the detected JRE.",
    needles: ["unsupportedclassversionerror", "has been compiled by a more recent version of the java runtime"],
  },
  {
    id: "missing-dependency",
    title: "Missing mod dependency",
    severity: "error",
    rootCause: "A mod needs another mod (or a newer compatible version) that is missing from the instance.",
    fixKind: "resolve_deps",
    fixLabel: "Resolve missing mods",
    fixDetail:
      "Vantage saves a Time-Machine snapshot, then downloads missing required dependencies from Modrinth for this Minecraft version and loader, verifies their SHA-1 hashes, and replaces incompatible user-installed dependency jars (moving the old jar to mods-disabled). Managed preset jars are never replaced.",
    needles: ["missingdependencyexception", "requires", "mod resolution encountered an incompatible mod set"],
  },
  {
    id: "mixin-conflict",
    title: "Mixin conflict",
    severity: "error",
    rootCause:
      "Two mods patch the same game class. Usually an OptiFine + Sodium/Iris mix, or two performance mods.",
    fixKind: "disable_mod",
    fixLabel: "Disable a mod",
    fixDetail:
      "Pick the mod named in the stack trace. Vantage moves it to mods-disabled and saves a Time-Machine snapshot first; re-enable it by moving the file back.",
    needles: ["mixinapplyerror", "mixin apply failed", "org.spongepowered.asm.mixin"],
  },
  {
    id: "opengl-unsupported",
    title: "OpenGL not accelerated",
    severity: "fatal",
    rootCause:
      "The GPU driver did not provide a hardware OpenGL context. Common on fresh Windows installs using the Microsoft Basic Display Adapter.",
    fixKind: "use_vulkan",
    fixLabel: "Try Vulkan renderer",
    fixDetail:
      "Vantage saves a Time-Machine snapshot and switches this profile to Vulkan. VulkanMod downloads on the next launch for Fabric/Quilt 1.18.2+ profiles when a Vulkan loader exists; if Vulkan is unavailable, install the vendor GPU driver (NVIDIA/AMD/Intel) instead.",
    needles: ["pixel format not accelerated", "failed to create window", "glfw error 65542"],
  },
  {
    id: "outdated-loader",
    title: "Loader / game mismatch",
    severity: "error",
    rootCause: "The mod loader build does not support this Minecraft version.",
    fixKind: "guidance",
    fixLabel: "Check the loader build",
    fixDetail:
      "Vantage resolves the newest loader build that supports the selected game version on the next launch. If this repeats, update or remove the mod that pins an older loader.",
    needles: ["incompatible mod set", "requires minecraft version", "loader version"],
  },
];

export function detectSignature(text: string): CrashSignature | null {
  const haystack = text.toLowerCase();
  return crashSignatures.find((sig) => sig.needles.some((needle) => haystack.includes(needle))) ?? null;
}

export function preflight(
  mcVersion: string,
  ramGb: number,
  modCount: number,
  loader: LoaderKind = "vanilla",
): PreflightReport {
  const era = classifyEra(mcVersion);
  const javaMajor = loader === "ornithe" ? 25 : requiredJava(era);
  const runtime = javaMajor === 25 ? "Temurin 25" : runtimeLabel(era);
  const checks: PreflightReport["checks"] = [];

  checks.push({
    id: "runtime",
    label: "Java runtime",
    state: "ok",
    detail: `${runtime} provisioned automatically for ${mcVersion}.`,
  });

  let ramState: CheckState = "ok";
  let ramDetail = `${ramGb} GB is within the recommended range.`;
  if (ramGb === 0) {
    ramState = "error";
    ramDetail = "Allocate at least 1 GB before launching.";
  } else if (ramGb === 1) {
    ramState = "warn";
    ramDetail = "Under 2 GB will stutter on any render distance above 8.";
  } else if (ramGb > 8) {
    ramState = "warn";
    ramDetail = `${ramGb} GB is more than most packs need and can lengthen GC pauses.`;
  }
  checks.push({ id: "memory", label: "Allocated memory", state: ramState, detail: ramDetail });

  checks.push({
    id: "mods",
    label: "Mod resolution",
    state: modCount > 150 ? "warn" : "ok",
    detail:
      modCount === 0
        ? "Vanilla profile — no mod resolution needed."
        : `${modCount} mods resolved against Modrinth metadata.`,
  });

  checks.push({
    id: "loader",
    label: "Loader compatibility",
    state: "ok",
    detail: `${eraLabels[era]} era loader matrix matched.`,
  });

  checks.push({
    id: "jvm",
    label: "JVM flags",
    state: "ok",
    detail: "G1GC tuned preset (Aikar-style) enabled.",
  });

  const ok = checks.filter((c) => c.state === "ok").length;
  return {
    mcVersion,
    era,
    javaMajor,
    runtime,
    checks,
    canLaunch: !checks.some((c) => c.state === "error"),
    score: Math.round((ok / checks.length) * 100),
  };
}

export const logLines: LogLine[] = [
  { time: "00:00:01", level: "vantage", message: "Vantage Client 0.1.0 · OpenGL 3.3 core · HUD bridge ready" },
  { time: "00:00:01", level: "info", message: "[Preflight] Temurin 21 (21.0.5+11) isolated JRE verified" },
  { time: "00:00:02", level: "info", message: "[Assets] 3,412 objects verified from content-addressed cache" },
  { time: "00:00:04", level: "info", message: "[Launch] JVM args: -Xmx6G -XX:+UseG1GC -XX:G1NewSizePercent=20 -XX:G1ReservePercent=20" },
  { time: "00:00:09", level: "info", message: "[Render thread/INFO] Setting user: Steve_PvP" },
  { time: "00:00:12", level: "warn", message: "[Render thread/WARN] Loaded 34 mods · 2 duplicate mixin targets detected" },
  { time: "00:00:19", level: "info", message: "[Render thread/INFO] Sound engine started" },
  { time: "00:00:20", level: "info", message: "[Render thread/INFO] Created: 1024x512 minecraft:textures/atlas/blocks.png-atlas" },
  { time: "00:01:44", level: "vantage", message: "[HUD] Synced 6 widgets · preset 'Minimal PvP' · 8px grid · protocol v1" },
  { time: "00:02:41", level: "info", message: "[Render thread/INFO] Saving chunks for level 'ServerLevel[world]'/minecraft:overworld" },
  { time: "00:03:12", level: "error", message: "java.lang.OutOfMemoryError: Java heap space" },
  { time: "00:03:12", level: "error", message: "\tat net.minecraft.client.renderer.chunk.RenderChunk.rebuild(RenderChunk.java:184)" },
  { time: "00:03:12", level: "error", message: "\tat net.minecraft.client.renderer.LevelRenderer.compileChunkLayer(LevelRenderer.java:1204)" },
  { time: "00:03:13", level: "vantage", message: "[Crash Doctor] Signature matched: oom-heap → raised -Xmx to 6 GB, snapshot #42 created" },
];

export const appInfo: AppInfo = {
  version: "0.1.0",
  tauriVersion: "2.13.1",
  os: "windows",
  arch: "x86_64",
  zeroTelemetry: true,
  license: "MIT",
  keyringService: "dev.vantage.client",
  ipcProtocol: 1,
  cacheDir: "cache/objects",
  snapshotRetention: 20,
  dataDir: "C:\\Users\\<REDACTED>\\AppData\\Roaming\\dev.vantage.client",
};

export const hudSync: HudSyncStatus = {
  protocol: 1,
  endpoint: "offline",
  transport: "none",
  authenticated: false,
  acceptedWidgets: 0,
  lastMessageBytes: 0,
};

export const autoProfiles: AutoProfilesState = {
  rules: [
    {
      id: "hypixel",
      triggerKind: "server",
      triggerValue: "*.hypixel.net",
      presetName: "Minimal PvP",
      enabled: true,
    },
    {
      id: "legacy",
      triggerKind: "version_max",
      triggerValue: "1.12.2",
      presetName: "Tech Grid",
      enabled: true,
    },
    {
      id: "default",
      triggerKind: "default",
      triggerValue: "",
      presetName: "Survival Focus",
      enabled: false,
    },
  ],
  presets: ["Minimal PvP", "Survival Focus", "Tech Grid", "Clean"],
};

const previewNow = Math.floor(Date.now() / 1000);
const previewDay = (offset: number): string => {
  const date = new Date();
  date.setUTCDate(date.getUTCDate() + offset);
  return date.toISOString().slice(0, 10);
};

export const playtimeStats: PlaytimeStats = {
  totalSeconds: 53_940,
  totalFrames: 4_030_000,
  sessionCount: 20,
  profileCount: 5,
  averageSessionSeconds: 2697,
  longestSessionSeconds: 7200,
  mostPlayedProfileId: "smp-1214",
  mostPlayedProfileName: "Performance 1.21.11 Fabric",
  firstSessionAt: previewNow - 86_400 * 20,
  lastSessionAt: previewNow - 3600,
  profiles: [
    {
      profileId: "smp-1214",
      name: "Performance 1.21.11 Fabric",
      mcVersion: "1.21.11",
      seconds: 33_840,
      frames: 2_120_000,
      sessionCount: 7,
      lastSessionAt: previewNow - 3600,
    },
    {
      profileId: "hypixel-189",
      name: "Hypixel 1.8.9 PvP",
      mcVersion: "1.8.9",
      seconds: 12_300,
      frames: 1_100_000,
      sessionCount: 9,
      lastSessionAt: previewNow - 172_800,
    },
    {
      profileId: "vanilla-204",
      name: "Vanilla+ 1.20.4",
      mcVersion: "1.20.4",
      seconds: 5400,
      frames: 600_000,
      sessionCount: 2,
      lastSessionAt: previewNow - 432_000,
    },
    {
      profileId: "ornithe-189",
      name: "Hypixel 1.8.9 · Argentum",
      mcVersion: "1.8.9",
      seconds: 1800,
      frames: 160_000,
      sessionCount: 1,
      lastSessionAt: previewNow - 604_800,
    },
    {
      profileId: "legacy-1710",
      name: "Old Survival 1.7.10",
      mcVersion: "1.7.10",
      seconds: 600,
      frames: 50_000,
      sessionCount: 1,
      lastSessionAt: previewNow - 1_209_600,
    },
  ],
  recentSessions: [
    {
      profileId: "smp-1214",
      profileName: "Performance 1.21.11 Fabric",
      finishedAt: previewNow - 3600,
      seconds: 7200,
      frames: 540_000,
      avgFps: 187.4,
    },
    {
      profileId: "hypixel-189",
      profileName: "Hypixel 1.8.9 PvP",
      finishedAt: previewNow - 172_800,
      seconds: 2400,
      frames: 210_000,
      avgFps: 312.8,
    },
    {
      profileId: "smp-1214",
      profileName: "Performance 1.21.11 Fabric",
      finishedAt: previewNow - 259_200,
      seconds: 4800,
      frames: 360_000,
      avgFps: 192.1,
    },
    {
      profileId: "vanilla-204",
      profileName: "Vanilla+ 1.20.4",
      finishedAt: previewNow - 432_000,
      seconds: 1800,
      frames: 140_000,
      avgFps: 164.7,
    },
    {
      profileId: "hypixel-189",
      profileName: "Hypixel 1.8.9 PvP",
      finishedAt: previewNow - 518_400,
      seconds: 1200,
      frames: 110_000,
      avgFps: 318.2,
    },
  ],
  activity: Array.from({ length: 30 }, (_, index) => ({
    day: previewDay(index - 29),
    seconds: index % 4 === 0 ? 0 : [0, 320, 760, 1400, 2100, 2900][index % 6] ?? 0,
  })),
  serverTotalSeconds: 13_200,
  serverCount: 5,
  servers: [
    {
      serverHost: "mc.hypixel.net",
      seconds: 9600,
      sessionCount: 7,
      lastPlayedAt: previewNow - 172_800,
    },
    {
      serverHost: "play.cubecraft.net",
      seconds: 1800,
      sessionCount: 2,
      lastPlayedAt: previewNow - 345_600,
    },
    {
      serverHost: "pvp.example.net",
      seconds: 900,
      sessionCount: 1,
      lastPlayedAt: previewNow - 518_400,
    },
    {
      serverHost: "survival.example.net",
      seconds: 600,
      sessionCount: 1,
      lastPlayedAt: previewNow - 864_000,
    },
    {
      serverHost: "build.example.org",
      seconds: 300,
      sessionCount: 1,
      lastPlayedAt: previewNow - 1_296_000,
    },
  ],
};

export const localWorldScan: LocalWorldScan = {
  rootsScanned: 2,
  worldsScanned: 3,
  statsFilesScanned: 3,
  totalSeconds: 18_300,
  worlds: [
    { name: "Survival", source: "Performance 1.21.11 Fabric", seconds: 9600 },
    { name: "Creative Build", source: "Official launcher", seconds: 6000 },
    { name: "Old 1.8.9 World", source: "Hypixel 1.8.9 PvP", seconds: 2700 },
  ],
};
