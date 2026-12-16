/** Shapes mirrored from `apps/desktop/src-tauri/src/lib.rs` via tauri-specta. */

export type McEra = "legacy_pvp" | "classic" | "modern" | "snapshot";

export type LoaderKind =
  | "vantage_core"
  | "fabric"
  | "ornithe"
  | "neo_forge"
  | "forge"
  | "quilt"
  | "vanilla";

export type RendererPreference = "auto" | "vulkan" | "opengl";

export type HudSupport = "full" | "core" | "none";

export type CheckState = "ok" | "warn" | "error";

export type Anchor9 =
  | "top_left"
  | "top_center"
  | "top_right"
  | "middle_left"
  | "center"
  | "middle_right"
  | "bottom_left"
  | "bottom_center"
  | "bottom_right";

export interface AppInfo {
  version: string;
  tauriVersion: string;
  os: string;
  arch: string;
  zeroTelemetry: boolean;
  license: string;
  keyringService: string;
  ipcProtocol: number;
  cacheDir: string;
  snapshotRetention: number;
  dataDir: string;
}

export interface AccountSummary {
  uuid: string;
  name: string;
  kind: string;
  active: boolean;
  skinHue: number;
}

export interface DeviceCodeInfo {
  userCode: string;
  verificationUri: string;
  message: string;
  interval: number;
  expiresIn: number;
}

export interface ProfileSummary {
  id: string;
  name: string;
  mcVersion: string;
  era: McEra;
  loader: LoaderKind;
  javaMajor: number;
  runtime: string;
  modCount: number;
  ramGb: number;
  hudPreset: string;
  renderer: RendererPreference;
  lastPlayed: string;
  pinned: boolean;
  readyMade: boolean;
  installed: boolean;
}

export interface RendererStatus {
  preference: RendererPreference;
  resolved: RendererPreference;
  vulkanSupported: boolean;
  vulkanRuntime: boolean;
  note: string;
}

export interface PerformancePresetMod {
  slug: string;
  version: string;
  filename: string;
  sha1: string;
}

export interface PerformancePresetStatus {
  preset: string;
  active: boolean;
  mods: PerformancePresetMod[];
}

export interface BundleExport {
  code: string;
  json: string;
}

export interface InstanceMod {
  filename: string;
  enabled: boolean;
  managed: boolean;
}

export interface VersionRow {
  id: string;
  label: string;
  era: McEra;
  javaMajor: number;
  runtime: string;
  loaders: LoaderKind[];
  hud: HudSupport;
  installed: boolean;
  pinned: boolean;
  released: string;
}

export interface PreflightCheck {
  id: string;
  label: string;
  state: CheckState;
  detail: string;
}

export interface PreflightReport {
  mcVersion: string;
  era: McEra;
  javaMajor: number;
  runtime: string;
  checks: PreflightCheck[];
  canLaunch: boolean;
  score: number;
}

export interface CrashSignature {
  id: string;
  title: string;
  severity: string;
  rootCause: string;
  fixKind: "raise_ram" | "disable_mod" | "guidance";
  fixLabel: string;
  fixDetail: string;
  needles: string[];
}

export interface CrashFixResult {
  message: string;
  snapshot: SnapshotSummary;
}

export interface SessionStats {
  profileId: string;
  finishedAt: number;
  seconds: number;
  frames: number;
  avgFps: number;
  p1LowFps: number;
  peakFps: number;
  exitCode: number;
}

export interface PlaytimeProfile {
  profileId: string;
  name: string;
  mcVersion: string;
  seconds: number;
  frames: number;
  sessionCount: number;
  lastSessionAt: number;
}

export interface PlaytimeSession {
  profileId: string;
  profileName: string;
  finishedAt: number;
  seconds: number;
  frames: number;
  avgFps: number;
}

export interface DailyPlaytime {
  day: string;
  seconds: number;
}

export interface ServerPlaytime {
  serverHost: string;
  seconds: number;
  sessionCount: number;
  lastPlayedAt: number;
}

export interface PlaytimeStats {
  totalSeconds: number;
  totalFrames: number;
  sessionCount: number;
  profileCount: number;
  averageSessionSeconds: number;
  longestSessionSeconds: number;
  mostPlayedProfileId: string | null;
  mostPlayedProfileName: string | null;
  firstSessionAt: number | null;
  lastSessionAt: number | null;
  profiles: PlaytimeProfile[];
  recentSessions: PlaytimeSession[];
  activity: DailyPlaytime[];
  serverTotalSeconds: number;
  serverCount: number;
  servers: ServerPlaytime[];
}

export interface LocalWorldPlaytime {
  name: string;
  source: string;
  seconds: number;
}

export interface LocalWorldScan {
  rootsScanned: number;
  worldsScanned: number;
  statsFilesScanned: number;
  totalSeconds: number;
  worlds: LocalWorldPlaytime[];
}

export interface HudWidget {
  id: string;
  label: string;
  category: string;
  enabled: boolean;
  anchor: Anchor9;
  x: number;
  y: number;
  scale: number;
  opacity: number;
}

export interface HudSyncStatus {
  protocol: number;
  endpoint: string;
  transport: string;
  authenticated: boolean;
  acceptedWidgets: number;
  lastMessageBytes: number;
}

export interface AutoProfileRule {
  id: string;
  triggerKind: string;
  triggerValue: string;
  presetName: string;
  enabled: boolean;
}

export interface AutoProfilesState {
  rules: AutoProfileRule[];
  presets: string[];
}

export interface AutoProfileEvent {
  ruleId: string;
  triggerKind: string;
  triggerValue: string;
  presetName: string;
  message: string;
}

export interface DownloadProgress {
  phase: string;
  done: number;
  total: number;
  label: string;
}

export interface GameLogLine {
  level: string;
  line: string;
}

export interface GameStateEvent {
  state: string;
  profileId: string;
  code: number;
  message: string;
}

export interface GameDiagnosis {
  profileId: string;
  exitCode: number;
  signature: CrashSignature | null;
}

export interface LogLine {
  time: string;
  level: "info" | "warn" | "error" | "vantage" | "fix";
  message: string;
}

export interface SnapshotSummary {
  id: number;
  profileId: string;
  reason: string;
  createdAt: number;
  sizeBytes: number;
}

export interface SnapshotRestoreResult {
  profile: ProfileSummary;
  filesWritten: number;
  modsEnabled: number;
  modsDisabled: number;
  extraModsDisabled: number;
  missingMods: string[];
}
