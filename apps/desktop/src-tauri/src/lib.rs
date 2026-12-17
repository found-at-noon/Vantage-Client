// Tauri's `generate_context!` / IPC macros emit FFI glue inside this crate.
// Hand-written `unsafe` remains banned everywhere else (see AGENTS.md).
#![allow(unsafe_code)]
// Tauri deserializes every command argument into an owned value before the
// handler runs, so `String`/`Vec` parameters are the correct IPC boundary.
#![allow(clippy::needless_pass_by_value)]

use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Read};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;

use serde::{Deserialize, Serialize};
use tauri::{Emitter, Manager};
use vantage_core::{Anchor9, LoaderKind, McEra, RendererPreference, UiError};

mod gpu_pref;
mod preset_config;
mod rtss;

/// Global app handle, captured once during setup so commands never need
/// `AppHandle` parameters (keeps specta annotations simple and macro-safe).
static APP: OnceLock<tauri::AppHandle> = OnceLock::new();

/// Long-lived services shared by every command.
struct Services {
    store: vantage_store::Store,
    snapshots: vantage_snapshots::SnapshotStore,
    paths: vantage_launch::Paths,
    downloader: vantage_downloader::Downloader,
}

static SERVICES: OnceLock<Services> = OnceLock::new();
static RUNNING: AtomicBool = AtomicBool::new(false);
static HUD_NONCE: Mutex<Option<String>> = Mutex::new(None);
static HUD_SYNC_STATUS: Mutex<Option<HudSyncStatus>> = Mutex::new(None);
static GAME_LOG: OnceLock<Mutex<Vec<GameLogLine>>> = OnceLock::new();
static PENDING_LOGIN: OnceLock<Mutex<Option<String>>> = OnceLock::new();
static PENDING_BENCHMARK: Mutex<Option<PendingBenchmark>> = Mutex::new(None);

fn pending_login() -> &'static Mutex<Option<String>> {
    PENDING_LOGIN.get_or_init(|| Mutex::new(None))
}

fn game_log() -> &'static Mutex<Vec<GameLogLine>> {
    GAME_LOG.get_or_init(|| Mutex::new(Vec::new()))
}

fn services() -> Result<&'static Services, UiError> {
    SERVICES.get().ok_or_else(|| HostError::NotReady.into())
}

fn app_handle() -> Result<tauri::AppHandle, UiError> {
    APP.get().cloned().ok_or_else(|| HostError::NotReady.into())
}

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

#[derive(Debug, thiserror::Error)]
pub enum HostError {
    #[error("unknown profile: {0}")]
    UnknownProfile(String),
    #[error("hud ipc unavailable: {0}")]
    Ipc(String),
    #[error("core services are still starting")]
    NotReady,
    #[error("a Minecraft session is already running")]
    AlreadyRunning,
    #[error("at least one profile must remain")]
    LastProfile,
    #[error("Vantage profiles cannot be deleted — uninstall them instead")]
    ReadyMadeProfile,
    #[error("loader {0} is not installed yet — use a vanilla profile for now")]
    LoaderNotInstalled(String),
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("storage error: {0}")]
    Storage(String),
    #[error("could not refresh the version catalogue: {0}")]
    Catalogue(String),
    #[error("could not start Java: {0}")]
    Spawn(String),
}

impl From<HostError> for UiError {
    fn from(err: HostError) -> Self {
        Self {
            code: match err {
                HostError::UnknownProfile(_) => "PROFILE_NOT_FOUND".to_owned(),
                HostError::Ipc(_) => "HUD_IPC_ERROR".to_owned(),
                HostError::NotReady => "SERVICES_NOT_READY".to_owned(),
                HostError::AlreadyRunning => "ALREADY_RUNNING".to_owned(),
                HostError::LastProfile => "LAST_PROFILE".to_owned(),
                HostError::ReadyMadeProfile => "READY_MADE_PROFILE".to_owned(),
                HostError::LoaderNotInstalled(_) => "LOADER_NOT_INSTALLED".to_owned(),
                HostError::InvalidInput(_) => "INVALID_INPUT".to_owned(),
                HostError::Storage(_) => "STORAGE_ERROR".to_owned(),
                HostError::Catalogue(_) => "CATALOGUE_ERROR".to_owned(),
                HostError::Spawn(_) => "LAUNCH_SPAWN_FAILED".to_owned(),
            },
            message: vantage_core::redact(&err.to_string()),
            remediation: match err {
                HostError::UnknownProfile(_) => {
                    Some("Re-import the profile or create a new one.".to_owned())
                }
                HostError::Ipc(_) => {
                    Some("Launch Minecraft first, then press Right Shift.".to_owned())
                }
                HostError::NotReady => Some("Wait a moment and try again.".to_owned()),
                HostError::AlreadyRunning => Some("Close the running session first.".to_owned()),
                HostError::LastProfile => {
                    Some("Create another profile before deleting this one.".to_owned())
                }
                HostError::ReadyMadeProfile => Some(
                    "Use Uninstall to remove its files while keeping the Vantage profile."
                        .to_owned(),
                ),
                HostError::LoaderNotInstalled(_) => Some(
                    "Use a Vanilla, Vantage Core, Fabric or Ornithe profile in Versions."
                        .to_owned(),
                ),
                HostError::InvalidInput(_) => Some("Check the value and try again.".to_owned()),
                HostError::Storage(_) => {
                    Some("Check that the Vantage data folder is writable.".to_owned())
                }
                HostError::Catalogue(_) => Some(
                    "Check your connection and retry, or keep using the cached catalogue."
                        .to_owned(),
                ),
                HostError::Spawn(_) => {
                    Some("Java could not be started. Re-verify the runtime in Settings.".to_owned())
                }
            },
        }
    }
}

// ---------------------------------------------------------------------------
// DTOs (serialized to TypeScript by tauri-specta)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    pub tauri_version: String,
    pub os: String,
    pub arch: String,
    pub zero_telemetry: bool,
    pub license: String,
    pub keyring_service: String,
    pub ipc_protocol: u16,
    pub cache_dir: String,
    pub snapshot_retention: u32,
    pub data_dir: String,
}

/// Local launcher preferences persisted in the SQLite settings table.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub reduce_motion: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AccountSummary {
    pub uuid: String,
    pub name: String,
    pub kind: String,
    pub active: bool,
    pub skin_hue: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ProfileSummary {
    pub id: String,
    pub name: String,
    pub mc_version: String,
    pub era: McEra,
    pub loader: LoaderKind,
    pub java_major: u8,
    pub runtime: String,
    pub mod_count: u32,
    pub ram_gb: u32,
    pub hud_preset: String,
    #[serde(default)]
    pub renderer: RendererPreference,
    pub last_played: String,
    #[serde(default)]
    pub last_played_at: u32,
    pub pinned: bool,
    #[serde(default)]
    pub ready_made: bool,
    #[serde(default)]
    pub installed: bool,
}

/// Renderer capabilities for the selected version + profile preference.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RendererStatus {
    pub preference: RendererPreference,
    pub resolved: RendererPreference,
    pub vulkan_supported: bool,
    pub vulkan_runtime: bool,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct BundleExport {
    pub code: String,
    pub json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct InstanceMod {
    pub filename: String,
    pub enabled: bool,
    pub managed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PerformancePresetMod {
    pub slug: String,
    pub version: String,
    pub filename: String,
    pub sha1: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PerformancePresetStatus {
    pub preset: String,
    pub active: bool,
    pub mods: Vec<PerformancePresetMod>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum HudSupport {
    Full,
    Core,
    None,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct VersionRow {
    pub id: String,
    pub label: String,
    pub era: McEra,
    pub java_major: u8,
    pub runtime: String,
    pub loaders: Vec<LoaderKind>,
    pub hud: HudSupport,
    pub installed: bool,
    pub pinned: bool,
    pub released: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum CheckState {
    Ok,
    Warn,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PreflightCheck {
    pub id: String,
    pub label: String,
    pub state: CheckState,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PreflightReport {
    pub mc_version: String,
    pub era: McEra,
    pub java_major: u8,
    pub runtime: String,
    pub checks: Vec<PreflightCheck>,
    pub can_launch: bool,
    pub score: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CrashSignatureDto {
    pub id: String,
    pub title: String,
    pub severity: String,
    pub root_cause: String,
    pub fix_kind: String,
    pub fix_label: String,
    pub fix_detail: String,
    pub needles: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CrashFixResult {
    pub message: String,
    pub snapshot: SnapshotSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct DependencyResolveResult {
    pub installed: Vec<String>,
    pub remaining_issues: Vec<String>,
    pub message: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AgentStats {
    frames: u32,
    seconds: f64,
    avg_fps: f64,
    p1_low_fps: f64,
    peak_fps: f64,
    #[serde(default)]
    p95_frame_ms: Option<f64>,
    #[serde(default)]
    p99_frame_ms: Option<f64>,
    #[serde(default)]
    slow_frame_pct: Option<f64>,
    #[serde(default)]
    benchmark_complete: Option<bool>,
    #[serde(default)]
    servers: Vec<AgentServerPlaytime>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AgentServerPlaytime {
    host: String,
    seconds: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SessionStatsSummary {
    pub profile_id: String,
    pub finished_at: u32,
    pub seconds: f64,
    pub frames: u32,
    pub avg_fps: f64,
    pub p1_low_fps: f64,
    pub peak_fps: f64,
    pub exit_code: i32,
}

fn session_summary(stats: vantage_store::SessionStats) -> SessionStatsSummary {
    SessionStatsSummary {
        profile_id: stats.profile_id,
        finished_at: u32::try_from(stats.finished_at).unwrap_or(u32::MAX),
        seconds: stats.seconds,
        frames: stats.frames,
        avg_fps: stats.avg_fps,
        p1_low_fps: stats.p1_low_fps,
        peak_fps: stats.peak_fps,
        exit_code: stats.exit_code,
    }
}

#[derive(Debug, Clone)]
struct PendingBenchmark {
    profile_id: String,
    label: String,
    scene_id: Option<String>,
    scene_name: Option<String>,
    snapshot_id: Option<u32>,
    mc_version: String,
    loader: LoaderKind,
    renderer: RendererPreference,
    java_major: u8,
    mod_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct BenchmarkSceneDto {
    pub id: String,
    pub name: String,
    pub tagline: String,
    pub detail: String,
    pub world_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PendingBenchmarkDto {
    pub profile_id: String,
    pub profile_name: String,
    pub label: String,
    pub scene_id: Option<String>,
    pub scene_name: Option<String>,
    pub snapshot_id: Option<u32>,
    pub mc_version: String,
    pub loader: LoaderKind,
    pub renderer: RendererPreference,
    pub java_major: u8,
    pub mod_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct BenchmarkRunDto {
    pub id: u32,
    pub profile_id: String,
    pub profile_name: String,
    pub label: String,
    pub scene_id: Option<String>,
    pub scene_name: Option<String>,
    pub finished_at: u32,
    pub mc_version: String,
    pub loader: LoaderKind,
    pub renderer: RendererPreference,
    pub java_major: u8,
    pub mod_count: u32,
    pub snapshot_id: Option<u32>,
    pub seconds: f64,
    pub frames: u32,
    pub avg_fps: f64,
    pub p1_low_fps: f64,
    pub peak_fps: f64,
    pub p95_frame_ms: Option<f64>,
    pub p99_frame_ms: Option<f64>,
    pub slow_frame_pct: Option<f64>,
    pub exit_code: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct BenchmarkStateDto {
    pub runs: Vec<BenchmarkRunDto>,
    pub pending: Option<PendingBenchmarkDto>,
    pub scenes: Vec<BenchmarkSceneDto>,
    pub warmup_seconds: u32,
    pub window_seconds: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PlaytimeProfileDto {
    pub profile_id: String,
    pub name: String,
    pub mc_version: String,
    pub seconds: f64,
    pub frames: u32,
    pub session_count: u32,
    pub last_session_at: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PlaytimeSessionDto {
    pub profile_id: String,
    pub profile_name: String,
    pub finished_at: u32,
    pub seconds: f64,
    pub frames: u32,
    pub avg_fps: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct DailyPlaytimeDto {
    pub day: String,
    pub seconds: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ServerPlaytimeDto {
    pub server_host: String,
    pub seconds: f64,
    pub session_count: u32,
    pub last_played_at: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PlaytimeStatsDto {
    pub total_seconds: f64,
    pub total_frames: u32,
    pub session_count: u32,
    pub profile_count: u32,
    pub average_session_seconds: f64,
    pub longest_session_seconds: f64,
    pub most_played_profile_id: Option<String>,
    pub most_played_profile_name: Option<String>,
    pub first_session_at: Option<u32>,
    pub last_session_at: Option<u32>,
    pub profiles: Vec<PlaytimeProfileDto>,
    pub recent_sessions: Vec<PlaytimeSessionDto>,
    pub activity: Vec<DailyPlaytimeDto>,
    pub server_total_seconds: f64,
    pub server_count: u32,
    pub servers: Vec<ServerPlaytimeDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct LocalWorldPlaytimeDto {
    pub name: String,
    pub source: String,
    pub seconds: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct LocalWorldScanDto {
    pub roots_scanned: u32,
    pub worlds_scanned: u32,
    pub stats_files_scanned: u32,
    pub total_seconds: f64,
    pub worlds: Vec<LocalWorldPlaytimeDto>,
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX)
        })
}

fn timestamp_u32(value: i64) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn signature_dto(sig: &vantage_diagnostics::CrashSignature) -> CrashSignatureDto {
    CrashSignatureDto {
        id: sig.id.to_owned(),
        title: sig.title.to_owned(),
        severity: sig.severity.as_str().to_owned(),
        root_cause: sig.root_cause.to_owned(),
        fix_kind: sig.fix_kind.as_str().to_owned(),
        fix_label: sig.fix_label.to_owned(),
        fix_detail: sig.fix_detail.to_owned(),
        needles: sig
            .needles
            .iter()
            .map(|needle| (*needle).to_owned())
            .collect(),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct HudWidgetDto {
    pub id: String,
    pub label: String,
    pub category: String,
    pub enabled: bool,
    pub anchor: Anchor9,
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub opacity: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AutoProfileRuleDto {
    pub id: String,
    pub trigger_kind: String,
    pub trigger_value: String,
    pub preset_name: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AutoProfilesStateDto {
    pub rules: Vec<AutoProfileRuleDto>,
    pub presets: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "hud://auto-profile")]
#[serde(rename_all = "camelCase")]
pub struct AutoProfileEvent {
    pub rule_id: String,
    pub trigger_kind: String,
    pub trigger_value: String,
    pub preset_name: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct HudSyncStatus {
    pub protocol: u16,
    pub endpoint: String,
    pub transport: String,
    pub authenticated: bool,
    pub accepted_widgets: u32,
    pub last_message_bytes: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotSummary {
    pub id: u32,
    pub profile_id: String,
    pub reason: String,
    pub created_at: u32,
    pub size_bytes: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotRestoreResult {
    pub profile: ProfileSummary,
    pub files_written: u32,
    pub mods_enabled: u32,
    pub mods_disabled: u32,
    pub extra_mods_disabled: u32,
    pub missing_mods: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "download://progress")]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgress {
    pub phase: String,
    pub done: u32,
    pub total: u32,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "game://log")]
#[serde(rename_all = "camelCase")]
pub struct GameLogLine {
    pub level: String,
    pub line: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "game://state")]
#[serde(rename_all = "camelCase")]
pub struct GameStateEvent {
    pub state: String,
    pub profile_id: String,
    pub code: i32,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "game://diagnosis")]
#[serde(rename_all = "camelCase")]
pub struct GameDiagnosisEvent {
    pub profile_id: String,
    pub exit_code: i32,
    pub signature: Option<CrashSignatureDto>,
}

// ---------------------------------------------------------------------------
// Seed data (replaced by the snapshot/profile store in Milestone 3)
// ---------------------------------------------------------------------------

fn era_label(era: McEra) -> &'static str {
    match era {
        McEra::LegacyPvp => "Legacy PvP",
        McEra::Classic => "Classic",
        McEra::Modern => "Modern",
        McEra::Snapshot => "Snapshot",
    }
}

fn ease_era(version: &str) -> McEra {
    vantage_versions::classify_era(version)
}

#[allow(clippy::too_many_arguments)]
fn version_row(id: &str, released: &str, installed: bool, pinned: bool) -> VersionRow {
    let era = ease_era(id);
    let major = vantage_java::required_java_major(era);
    let modern = !matches!(era, McEra::LegacyPvp);
    let mut loaders = vec![
        LoaderKind::Vanilla,
        LoaderKind::Forge,
        LoaderKind::VantageCore,
    ];
    if modern {
        loaders.push(LoaderKind::Fabric);
        loaders.push(LoaderKind::Quilt);
    }
    if id == "1.8.9" {
        loaders.push(LoaderKind::Ornithe);
    }
    if matches!(era, McEra::Modern) && vantage_loaders::neoforge_supported(id) {
        loaders.push(LoaderKind::NeoForge);
    }
    let hud = if id == "1.7.10" {
        HudSupport::Core
    } else {
        HudSupport::Full
    };
    VersionRow {
        id: id.to_owned(),
        label: format!("{id} · {}", era_label(era)),
        era,
        java_major: major,
        runtime: vantage_java::runtime_label(era).to_owned(),
        loaders,
        hud,
        installed,
        pinned,
        released: released.to_owned(),
    }
}

/// Versions the launcher audience actually asks for, most-requested first.
const POPULAR_VERSIONS: &[&str] = &[
    "1.21.11", "1.21.4", "1.8.9", "1.20.1", "1.20.4", "1.12.2", "1.16.5", "1.18.2", "1.19.2",
    "1.21.1", "1.7.10", "1.19.4", "1.20.6", "1.20", "1.21", "1.17.1", "1.15.2", "1.14.4", "1.13.2",
    "1.11.2", "1.10.2", "1.9.4", "1.6.4",
];

fn popular_rank(version: &str) -> Option<u32> {
    POPULAR_VERSIONS
        .iter()
        .position(|candidate| *candidate == version)
        .and_then(|index| u32::try_from(index).ok())
}

fn sort_version_rows(rows: &mut [VersionRow]) {
    rows.sort_by_key(|row| {
        (
            !row.installed,
            popular_rank(&row.id).unwrap_or(u32::MAX),
            row.era == McEra::Snapshot,
        )
    });
}

fn seed_versions(services: Option<&Services>) -> Vec<VersionRow> {
    let profiles = services
        .and_then(|services| services.store.list_profiles().ok())
        .unwrap_or_default();
    let installed = |version: &str| {
        services.is_some_and(|services| services.paths.version_jar(version).exists())
    };
    let pinned = |version: &str| {
        profiles
            .iter()
            .any(|profile| profile.pinned && profile.mc_version == version)
    };
    let mut rows = vec![
        version_row("1.21.4", "Dec 2024", installed("1.21.4"), pinned("1.21.4")),
        version_row("1.21.1", "Aug 2024", installed("1.21.1"), pinned("1.21.1")),
        version_row("1.20.6", "Apr 2024", installed("1.20.6"), pinned("1.20.6")),
        version_row("1.20.4", "Dec 2023", installed("1.20.4"), pinned("1.20.4")),
        version_row("1.19.4", "Mar 2023", installed("1.19.4"), pinned("1.19.4")),
        version_row("1.18.2", "Feb 2022", installed("1.18.2"), pinned("1.18.2")),
        version_row("1.16.5", "Jan 2021", installed("1.16.5"), pinned("1.16.5")),
        version_row("1.12.2", "Sep 2017", installed("1.12.2"), pinned("1.12.2")),
        version_row("1.8.9", "Dec 2015", installed("1.8.9"), pinned("1.8.9")),
        version_row("1.7.10", "Jun 2014", installed("1.7.10"), pinned("1.7.10")),
    ];
    sort_version_rows(&mut rows);
    rows
}

fn seed_widgets() -> Vec<HudWidgetDto> {
    use Anchor9::{BottomCenter, BottomRight, MiddleLeft, TopLeft, TopRight};
    vec![
        HudWidgetDto {
            id: "fps".to_owned(),
            label: "FPS Counter".to_owned(),
            category: "Performance".to_owned(),
            enabled: true,
            anchor: TopLeft,
            x: 12.0,
            y: 12.0,
            scale: 1.0,
            opacity: 0.56,
        },
        HudWidgetDto {
            id: "keystrokes".to_owned(),
            label: "Keystrokes".to_owned(),
            category: "Combat".to_owned(),
            enabled: true,
            anchor: TopRight,
            x: 12.0,
            y: 12.0,
            scale: 1.0,
            opacity: 0.56,
        },
        HudWidgetDto {
            id: "cps".to_owned(),
            label: "CPS Counter".to_owned(),
            category: "Combat".to_owned(),
            enabled: true,
            anchor: MiddleLeft,
            x: 12.0,
            y: 96.0,
            scale: 1.0,
            opacity: 0.56,
        },
        HudWidgetDto {
            id: "coords".to_owned(),
            label: "Coordinates".to_owned(),
            category: "Survival".to_owned(),
            enabled: false,
            anchor: BottomCenter,
            x: 0.0,
            y: 48.0,
            scale: 1.0,
            opacity: 0.56,
        },
        HudWidgetDto {
            id: "armor".to_owned(),
            label: "Armor Durability".to_owned(),
            category: "Survival".to_owned(),
            enabled: false,
            anchor: BottomRight,
            x: 12.0,
            y: 48.0,
            scale: 1.0,
            opacity: 0.56,
        },
        HudWidgetDto {
            id: "reach".to_owned(),
            label: "Reach Display".to_owned(),
            category: "Combat".to_owned(),
            enabled: false,
            anchor: MiddleLeft,
            x: 12.0,
            y: 32.0,
            scale: 1.0,
            opacity: 0.56,
        },
    ]
}

const AUTO_PROFILES_KEY: &str = "auto_profiles";

fn hud_preset_names() -> Vec<String> {
    ["Minimal PvP", "Survival Focus", "Tech Grid", "Clean"]
        .into_iter()
        .map(str::to_owned)
        .collect()
}

fn hud_preset_layout(name: &str) -> Vec<HudWidgetDto> {
    let mut widgets = seed_widgets();
    for widget in &mut widgets {
        widget.enabled = false;
        widget.scale = 1.0;
        widget.opacity = 0.62;
        widget.anchor = Anchor9::TopLeft;
        widget.x = 12.0;
        widget.y = 12.0;
    }
    let enable = |widgets: &mut Vec<HudWidgetDto>,
                  id: &str,
                  anchor: Anchor9,
                  x: f32,
                  y: f32,
                  opacity: f32| {
        if let Some(widget) = widgets.iter_mut().find(|widget| widget.id == id) {
            widget.enabled = true;
            widget.anchor = anchor;
            widget.x = x;
            widget.y = y;
            widget.opacity = opacity;
        }
    };
    match name {
        "Survival Focus" => {
            enable(&mut widgets, "fps", Anchor9::TopLeft, 12.0, 12.0, 0.62);
            enable(
                &mut widgets,
                "keystrokes",
                Anchor9::TopRight,
                12.0,
                12.0,
                0.62,
            );
        }
        "Tech Grid" => {
            enable(&mut widgets, "fps", Anchor9::TopLeft, 12.0, 12.0, 0.62);
            enable(&mut widgets, "cps", Anchor9::MiddleLeft, 12.0, 96.0, 0.62);
        }
        "Clean" => {
            enable(&mut widgets, "fps", Anchor9::TopLeft, 12.0, 12.0, 0.62);
        }
        _ => {
            enable(&mut widgets, "fps", Anchor9::TopLeft, 12.0, 12.0, 0.56);
            enable(
                &mut widgets,
                "keystrokes",
                Anchor9::TopRight,
                12.0,
                12.0,
                0.56,
            );
            enable(&mut widgets, "cps", Anchor9::MiddleLeft, 12.0, 96.0, 0.56);
        }
    }
    widgets
}

fn default_auto_profile_rules() -> Vec<AutoProfileRuleDto> {
    vec![
        AutoProfileRuleDto {
            id: "hypixel".to_owned(),
            trigger_kind: "server".to_owned(),
            trigger_value: "*.hypixel.net".to_owned(),
            preset_name: "Minimal PvP".to_owned(),
            enabled: true,
        },
        AutoProfileRuleDto {
            id: "legacy".to_owned(),
            trigger_kind: "version_max".to_owned(),
            trigger_value: "1.12.2".to_owned(),
            preset_name: "Tech Grid".to_owned(),
            enabled: true,
        },
        AutoProfileRuleDto {
            id: "default".to_owned(),
            trigger_kind: "default".to_owned(),
            trigger_value: String::new(),
            preset_name: "Survival Focus".to_owned(),
            enabled: false,
        },
    ]
}

fn auto_profiles_state(rules: Vec<AutoProfileRuleDto>) -> AutoProfilesStateDto {
    AutoProfilesStateDto {
        rules,
        presets: hud_preset_names(),
    }
}

fn load_auto_profile_rules(services: &Services) -> Vec<AutoProfileRuleDto> {
    let Some(encoded) = services.store.setting(AUTO_PROFILES_KEY).ok().flatten() else {
        return default_auto_profile_rules();
    };
    serde_json::from_str(&encoded).unwrap_or_else(|_| default_auto_profile_rules())
}

fn validate_auto_profile_rules(
    rules: &mut [AutoProfileRuleDto],
    presets: &[String],
) -> Result<(), String> {
    if rules.len() > 50 {
        return Err("at most 50 auto-profile rules are allowed".to_owned());
    }
    let loader_keys = [
        "vantage_core",
        "fabric",
        "ornithe",
        "neo_forge",
        "forge",
        "quilt",
        "vanilla",
    ];
    let mut ids = std::collections::HashSet::new();
    for rule in rules {
        rule.id = rule.id.trim().to_owned();
        rule.trigger_kind = rule.trigger_kind.trim().to_ascii_lowercase();
        rule.trigger_value = rule.trigger_value.trim().to_owned();
        rule.preset_name = rule.preset_name.trim().to_owned();
        if rule.id.is_empty() || rule.id.len() > 64 || !ids.insert(rule.id.clone()) {
            return Err("every auto-profile rule needs a unique id".to_owned());
        }
        if !presets.contains(&rule.preset_name) {
            return Err(format!("unknown HUD preset: {}", rule.preset_name));
        }
        match rule.trigger_kind.as_str() {
            "server" => {
                if rule.trigger_value.is_empty()
                    || rule.trigger_value.len() > 253
                    || rule.trigger_value.chars().any(|ch| {
                        ch.is_whitespace()
                            || ch.is_control()
                            || !(ch.is_ascii_alphanumeric()
                                || matches!(ch, '*' | '.' | '-' | '_' | ':' | '[' | ']'))
                    })
                {
                    return Err(format!("invalid server pattern: {}", rule.trigger_value));
                }
            }
            "version_max" => {
                if parse_version_parts(&rule.trigger_value).is_none() {
                    return Err(format!("invalid version limit: {}", rule.trigger_value));
                }
            }
            "loader" => {
                if !loader_keys.contains(&rule.trigger_value.as_str()) {
                    return Err(format!("unknown loader: {}", rule.trigger_value));
                }
            }
            "default" => {
                rule.trigger_value.clear();
            }
            other => return Err(format!("unknown trigger kind: {other}")),
        }
    }
    Ok(())
}

fn parse_version_parts(version: &str) -> Option<Vec<u32>> {
    let trimmed = version.trim();
    if trimmed.is_empty() {
        return None;
    }
    let core = trimmed.split(['-', ' ', '+']).next()?;
    let mut parts = Vec::new();
    for segment in core.split('.') {
        parts.push(segment.parse::<u32>().ok()?);
    }
    Some(parts)
}

fn version_le(left: &str, right: &str) -> bool {
    let (Some(left_parts), Some(right_parts)) =
        (parse_version_parts(left), parse_version_parts(right))
    else {
        return false;
    };
    let len = left_parts.len().max(right_parts.len());
    for index in 0..len {
        let a = left_parts.get(index).copied().unwrap_or(0);
        let b = right_parts.get(index).copied().unwrap_or(0);
        if a != b {
            return a < b;
        }
    }
    true
}

fn glob_match(pattern: &str, value: &str) -> bool {
    let pattern = pattern.to_ascii_lowercase();
    let value = value.to_ascii_lowercase();
    let segments: Vec<&str> = pattern.split('*').collect();
    if segments.len() == 1 {
        return pattern == value;
    }
    let Some(first) = segments.first() else {
        return true;
    };
    let Some(last) = segments.last() else {
        return true;
    };
    if !first.is_empty() && !value.starts_with(first) {
        return false;
    }
    if !last.is_empty() && !value.ends_with(last) {
        return false;
    }
    let mut cursor = first.len();
    let end_limit = value.len().saturating_sub(last.len());
    for segment in segments
        .iter()
        .skip(1)
        .take(segments.len().saturating_sub(2))
    {
        if segment.is_empty() {
            continue;
        }
        let Some(found) = value
            .get(cursor..end_limit)
            .and_then(|slice| slice.find(segment))
        else {
            return false;
        };
        cursor += found + segment.len();
        if cursor > end_limit {
            return false;
        }
    }
    true
}

fn loader_rule_key(loader: LoaderKind) -> &'static str {
    match loader {
        LoaderKind::VantageCore => "vantage_core",
        LoaderKind::Fabric => "fabric",
        LoaderKind::Ornithe => "ornithe",
        LoaderKind::NeoForge => "neo_forge",
        LoaderKind::Forge => "forge",
        LoaderKind::Quilt => "quilt",
        LoaderKind::Vanilla => "vanilla",
    }
}

fn evaluate_launch_rule(
    rules: &[AutoProfileRuleDto],
    mc_version: &str,
    loader: LoaderKind,
) -> Option<AutoProfileRuleDto> {
    rules
        .iter()
        .filter(|rule| rule.enabled)
        .find(|rule| match rule.trigger_kind.as_str() {
            "version_max" => version_le(mc_version, &rule.trigger_value),
            "loader" => loader_rule_key(loader) == rule.trigger_value,
            "default" => true,
            _ => false,
        })
        .cloned()
}

fn evaluate_server_rule(rules: &[AutoProfileRuleDto], host: &str) -> Option<AutoProfileRuleDto> {
    rules
        .iter()
        .filter(|rule| rule.enabled && rule.trigger_kind == "server")
        .find(|rule| glob_match(&rule.trigger_value, host))
        .cloned()
}

fn parse_connecting_host(line: &str) -> Option<String> {
    if line.contains("[CHAT]") {
        return None;
    }
    let index = line.find("Connecting to ")?;
    let rest = &line[index + "Connecting to ".len()..];
    let comma = rest.find(',')?;
    let host = rest[..comma].trim().to_ascii_lowercase();
    if host.is_empty()
        || host.len() > 253
        || host.chars().any(|ch| {
            !(ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_' | ':' | '[' | ']'))
        })
    {
        return None;
    }
    Some(host)
}

fn auto_profile_trigger_label(rule: &AutoProfileRuleDto, target: Option<&str>) -> String {
    match rule.trigger_kind.as_str() {
        "server" => format!("server {}", target.unwrap_or(&rule.trigger_value)),
        "version_max" => format!("Minecraft ≤ {}", rule.trigger_value),
        "loader" => format!("loader {}", rule.trigger_value),
        _ => "default rule".to_owned(),
    }
}

fn hud_layout_for(services: &Services) -> Vec<HudWidgetDto> {
    if let Ok(Some(encoded)) = services.store.hud_layout()
        && let Ok(layout) = serde_json::from_str(&encoded)
    {
        return layout;
    }
    seed_widgets()
}

fn persist_hud_layout(services: &Services, widgets: &[HudWidgetDto]) -> Result<(), UiError> {
    let encoded =
        serde_json::to_string(widgets).map_err(|err| HostError::Storage(err.to_string()))?;
    services
        .store
        .set_hud_layout(&encoded)
        .map_err(|err| HostError::Storage(err.to_string()))?;
    sync_hud_layout_file(services, widgets);
    if RUNNING.load(Ordering::SeqCst)
        && let Some(nonce) = HUD_NONCE.lock().ok().and_then(|guard| guard.clone())
        && let Ok(accepted) = vantage_ipc::send_layout(&nonce, &encoded)
    {
        let status = HudSyncStatus {
            protocol: vantage_ipc::PROTOCOL_VERSION,
            endpoint: "live HUD".to_owned(),
            transport: "named_pipe".to_owned(),
            authenticated: true,
            accepted_widgets: accepted,
            last_message_bytes: u32::try_from(encoded.len()).unwrap_or(u32::MAX),
        };
        if let Ok(mut guard) = HUD_SYNC_STATUS.lock() {
            *guard = Some(status);
        }
    }
    Ok(())
}

fn apply_auto_profile_preset(
    services: &Services,
    rule: &AutoProfileRuleDto,
    target: Option<&str>,
) -> Result<Option<AutoProfileEvent>, UiError> {
    let next = hud_preset_layout(&rule.preset_name);
    let current = hud_layout_for(services);
    if current == next {
        return Ok(None);
    }
    persist_hud_layout(services, &next)?;
    let trigger = auto_profile_trigger_label(rule, target);
    Ok(Some(AutoProfileEvent {
        rule_id: rule.id.clone(),
        trigger_kind: rule.trigger_kind.clone(),
        trigger_value: rule.trigger_value.clone(),
        preset_name: rule.preset_name.clone(),
        message: format!("Auto-profile applied: {} → {}", trigger, rule.preset_name),
    }))
}

fn handle_server_auto_profile(app: &tauri::AppHandle, host: &str) {
    let Some(services) = SERVICES.get() else {
        return;
    };
    let rules = load_auto_profile_rules(services);
    let Some(rule) = evaluate_server_rule(&rules, host) else {
        return;
    };
    if let Ok(Some(event)) = apply_auto_profile_preset(services, &rule, Some(host)) {
        let _ = app.emit("hud://auto-profile", event);
    }
}

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

fn profile_java_major(loader: LoaderKind, mc_version: &str, era: McEra) -> u8 {
    vantage_java::preferred_java_major(era, mc_version, loader)
}

fn summary_from(profile: &vantage_store::StoredProfile) -> ProfileSummary {
    let era = ease_era(&profile.mc_version);
    let major = profile_java_major(profile.loader, &profile.mc_version, era);
    let (mod_count, installed) = SERVICES.get().map_or((0, false), |services| {
        let instance = services.paths.instances_dir().join(&profile.id);
        let count = std::fs::read_dir(instance.join("mods")).map_or(0, |entries| {
            entries
                .filter_map(Result::ok)
                .filter(|entry| {
                    entry
                        .file_name()
                        .to_string_lossy()
                        .to_ascii_lowercase()
                        .ends_with(".jar")
                })
                .count()
        });
        let installed = instance
            .read_dir()
            .is_ok_and(|mut entries| entries.next().is_some());
        (u32::try_from(count).unwrap_or(u32::MAX), installed)
    });
    ProfileSummary {
        id: profile.id.clone(),
        name: profile.name.clone(),
        mc_version: profile.mc_version.clone(),
        era,
        loader: profile.loader,
        java_major: major,
        runtime: vantage_java::runtime_label_for_major(major).to_owned(),
        mod_count,
        ram_gb: profile.ram_gb,
        hud_preset: profile.hud_preset.clone(),
        renderer: profile.renderer,
        last_played: profile.last_played.clone(),
        last_played_at: timestamp_u32(profile.last_played_at),
        pinned: profile.pinned,
        ready_made: vantage_store::is_ready_made_profile(&profile.id),
        installed,
    }
}

fn app_data_dir() -> String {
    services().map_or_else(
        |_| "~/.vantage".to_owned(),
        |services| vantage_core::redact(&services.paths.root().display().to_string()),
    )
}

/// Locates the local frame-sampling agent shipped next to the app or built
/// into `src-tauri/resources` for development.
fn stats_agent_path() -> Option<std::path::PathBuf> {
    let packaged = APP.get().and_then(|app| {
        let dir = app.path().resource_dir().ok()?;
        [
            dir.join("resources").join("vantage-agent.jar"),
            dir.join("vantage-agent.jar"),
        ]
        .into_iter()
        .find(|path| path.is_file())
    });
    if let Some(path) = packaged {
        return Some(path);
    }
    let source = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("resources")
        .join("vantage-agent.jar");
    source.is_file().then_some(source)
}

/// Locates the local Vantage Config Fabric mod shipped with the app.
fn config_mod_path() -> Option<std::path::PathBuf> {
    let packaged = APP.get().and_then(|app| {
        let dir = app.path().resource_dir().ok()?;
        [
            dir.join("resources").join("vantage-config.jar"),
            dir.join("vantage-config.jar"),
        ]
        .into_iter()
        .find(|path| path.is_file())
    });
    if let Some(path) = packaged {
        return Some(path);
    }
    let source = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("resources")
        .join("vantage-config.jar");
    source.is_file().then_some(source)
}

/// Locates the native HUD renderer library shipped next to the app or built
/// into `src-tauri/resources` by `cargo xtask hud`.
fn hud_lib_path() -> Option<std::path::PathBuf> {
    let packaged = APP.get().and_then(|app| {
        let dir = app.path().resource_dir().ok()?;
        [
            dir.join("resources").join("vantage-hud-core.dll"),
            dir.join("vantage-hud-core.dll"),
        ]
        .into_iter()
        .find(|path| path.is_file())
    });
    if let Some(path) = packaged {
        return Some(path);
    }
    let source = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("resources")
        .join("vantage-hud-core.dll");
    source.is_file().then_some(source)
}

fn sync_hud_layout_file(services: &Services, widgets: &[HudWidgetDto]) {
    if let Ok(encoded) = serde_json::to_string(widgets) {
        let _ = std::fs::write(services.paths.root().join("hud-layout.json"), encoded);
    }
}

/// Locates the bundled Polydium/Sodium preset defaults directory.
fn preset_configs_dir() -> Option<std::path::PathBuf> {
    let packaged = APP.get().and_then(|app| {
        let dir = app.path().resource_dir().ok()?;
        [
            dir.join("resources").join("preset-configs"),
            dir.join("preset-configs"),
        ]
        .into_iter()
        .find(|path| path.is_dir())
    });
    if let Some(path) = packaged {
        return Some(path);
    }
    let source = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("resources")
        .join("preset-configs");
    source.is_dir().then_some(source)
}

fn install_preset_configs(game_dir: &std::path::Path) {
    if let Some(source) = preset_configs_dir() {
        let _ = preset_config::install_missing(&source, game_dir);
    }
}

fn apply_189_performance_files(
    services: &Services,
    profile: &vantage_store::StoredProfile,
) -> Result<usize, UiError> {
    let Some(source) = preset_configs_dir() else {
        return Ok(0);
    };
    let game_dir = services.paths.instances_dir().join(&profile.id);
    let include_argentum = profile.loader == LoaderKind::Ornithe
        || game_dir.join("config").join("argentum.json").is_file();
    preset_config::apply_189_performance(
        &source.join(preset_config::LEGACY_189_CONFIG_DIR),
        &game_dir,
        include_argentum,
    )
    .map_err(|err| HostError::Storage(err.to_string()).into())
}

const REDUCE_MOTION_SETTING: &str = "reduce_motion";

/// Returns the currently supported local preferences.
#[tauri::command]
fn app_settings() -> AppSettings {
    let reduce_motion = services()
        .ok()
        .and_then(|services| services.store.setting(REDUCE_MOTION_SETTING).ok().flatten())
        .is_some_and(|value| value == "true");
    AppSettings { reduce_motion }
}

/// Persists the Reduce Animations preference in SQLite.
#[tauri::command]
fn set_reduce_motion(enabled: bool) -> Result<(), UiError> {
    let services = services()?;
    services
        .store
        .set_setting(
            REDUCE_MOTION_SETTING,
            if enabled { "true" } else { "false" },
        )
        .map_err(|err| HostError::Storage(err.to_string()))?;
    Ok(())
}

/// Static build + environment metadata for the About and Settings screens.
#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        tauri_version: tauri::VERSION.to_owned(),
        os: std::env::consts::OS.to_owned(),
        arch: std::env::consts::ARCH.to_owned(),
        zero_telemetry: true,
        license: "MIT".to_owned(),
        keyring_service: vantage_auth::KEYRING_SERVICE.to_owned(),
        ipc_protocol: vantage_ipc::PROTOCOL_VERSION,
        cache_dir: vantage_downloader::CACHE_DIR.to_owned(),
        snapshot_retention: vantage_snapshots::DEFAULT_RETENTION,
        data_dir: app_data_dir(),
    }
}

/// Saved accounts. Tokens for Microsoft accounts live in the OS keyring only.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct DeviceCodeDto {
    pub user_code: String,
    pub verification_uri: String,
    pub message: String,
    pub interval: u32,
    pub expires_in: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AccountSkinDto {
    pub id: String,
    pub active: bool,
    pub variant: String,
    pub preview: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AccountCapeDto {
    pub id: String,
    pub alias: String,
    pub active: bool,
    pub preview: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AccountTexturesDto {
    pub skins: Vec<AccountSkinDto>,
    pub capes: Vec<AccountCapeDto>,
}

#[tauri::command]
async fn start_microsoft_login() -> Result<DeviceCodeDto, UiError> {
    let (info, device_code) = vantage_auth::request_device_code()
        .await
        .map_err(UiError::from)?;
    if let Ok(mut guard) = pending_login().lock() {
        *guard = Some(device_code);
    }
    Ok(DeviceCodeDto {
        user_code: info.user_code,
        verification_uri: info.verification_uri,
        message: info.message,
        interval: u32::try_from(info.interval).unwrap_or(5),
        expires_in: u32::try_from(info.expires_in).unwrap_or(900),
    })
}

#[tauri::command]
async fn poll_microsoft_login() -> Result<Option<AccountSummary>, UiError> {
    let code = pending_login()
        .lock()
        .ok()
        .and_then(|guard| guard.clone())
        .ok_or_else(|| HostError::InvalidInput("start Microsoft sign-in first".to_owned()))?;
    let result = vantage_auth::poll_device_code(&code).await;
    match result {
        Ok(None) => Ok(None),
        Ok(Some(signed_in)) => {
            if let Ok(mut guard) = pending_login().lock() {
                *guard = None;
            }
            let services = services()?;
            let account = vantage_store::StoredAccount {
                uuid: signed_in.uuid,
                name: signed_in.name,
                kind: "microsoft".to_owned(),
                active: true,
                skin_hue: 212,
            };
            services
                .store
                .upsert_account(&account)
                .map_err(|err| HostError::Storage(err.to_string()))?;
            Ok(Some(AccountSummary {
                uuid: account.uuid,
                name: account.name,
                kind: account.kind,
                active: account.active,
                skin_hue: account.skin_hue,
            }))
        }
        Err(err) => {
            if let Ok(mut guard) = pending_login().lock() {
                *guard = None;
            }
            Err(UiError::from(err))
        }
    }
}

#[tauri::command]
fn create_offline_account(
    uuid: String,
    name: String,
    skin_hue: u32,
) -> Result<AccountSummary, UiError> {
    let name = name.trim().to_owned();
    if uuid.is_empty() || uuid.len() > 64 || name.is_empty() || name.len() > 32 {
        return Err(HostError::InvalidInput("offline account".to_owned()).into());
    }
    let services = services()?;
    let account = vantage_store::StoredAccount {
        uuid,
        name,
        kind: "offline".to_owned(),
        active: true,
        skin_hue,
    };
    services
        .store
        .upsert_account(&account)
        .map_err(|err| HostError::Storage(err.to_string()))?;
    Ok(AccountSummary {
        uuid: account.uuid,
        name: account.name,
        kind: account.kind,
        active: account.active,
        skin_hue: account.skin_hue,
    })
}

#[tauri::command]
fn select_account(uuid: String) -> Result<(), UiError> {
    let services = services()?;
    services
        .store
        .set_active_account(&uuid)
        .map_err(|err| HostError::Storage(err.to_string()))?;
    Ok(())
}

#[tauri::command]
fn list_accounts() -> Vec<AccountSummary> {
    let Ok(services) = services() else {
        return Vec::new();
    };
    match services.store.list_accounts() {
        Ok(accounts) => accounts
            .into_iter()
            .map(|account| AccountSummary {
                uuid: account.uuid,
                name: account.name,
                kind: account.kind,
                active: account.active,
                skin_hue: account.skin_hue,
            })
            .collect(),
        Err(err) => {
            eprintln!("vantage: failed to list accounts: {err}");
            Vec::new()
        }
    }
}

const SKIN_CACHE_TTL_SECS: u64 = 6 * 60 * 60;

fn skin_cache_is_fresh(path: &std::path::Path) -> bool {
    std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|modified| modified.elapsed().ok())
        .is_some_and(|age| age.as_secs() < SKIN_CACHE_TTL_SECS)
}

fn read_skin_cache(path: &std::path::Path) -> Option<Vec<u8>> {
    let bytes = std::fs::read(path).ok()?;
    (!bytes.is_empty()).then_some(bytes)
}

fn write_skin_cache(path: &std::path::Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        if let Err(err) = std::fs::create_dir_all(parent) {
            eprintln!("vantage: could not create skin cache: {err}");
            return;
        }
    }
    if let Err(err) = std::fs::write(path, bytes) {
        eprintln!("vantage: could not write skin cache: {err}");
    }
}

fn account_skin_cache_path(services: &Services, account_uuid: &str) -> Option<std::path::PathBuf> {
    let id: String = account_uuid.chars().filter(|ch| *ch != '-').collect();
    if id.len() != 32 || !id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    Some(
        services
            .paths
            .root()
            .join("cache")
            .join("skins")
            .join(format!("{id}.png")),
    )
}

fn invalidate_skin_cache(services: &Services, account_uuid: &str) {
    if let Some(path) = account_skin_cache_path(services, account_uuid) {
        let _ = std::fs::remove_file(path);
    }
}

fn require_microsoft_account(services: &Services, account_uuid: &str) -> Result<(), UiError> {
    let accounts = services
        .store
        .list_accounts()
        .map_err(|err| HostError::Storage(err.to_string()))?;
    let Some(account) = accounts
        .into_iter()
        .find(|account| account.uuid == account_uuid)
    else {
        return Err(HostError::InvalidInput("unknown account".to_owned()).into());
    };
    if account.kind != "microsoft" {
        return Err(HostError::InvalidInput(
            "skin and cape changes require a Microsoft account".to_owned(),
        )
        .into());
    }
    Ok(())
}

/// Lists owned capes and skin state for a Microsoft account via Mojang's
/// profile API. Only called when the user opens the skin & capes dialog.
#[tauri::command]
async fn account_textures(uuid: String) -> Result<AccountTexturesDto, UiError> {
    let services = services()?;
    require_microsoft_account(services, &uuid)?;
    let textures = vantage_auth::account_textures(&uuid)
        .await
        .map_err(UiError::from)?;
    let mut capes = Vec::with_capacity(textures.capes.len());
    for cape in textures.capes {
        let preview = vantage_auth::fetch_texture_data_url(&cape.url).await.ok();
        capes.push(AccountCapeDto {
            id: cape.id,
            alias: cape.alias,
            active: cape.active,
            preview,
        });
    }
    let mut skins = Vec::with_capacity(textures.skins.len());
    for skin in textures.skins {
        let preview = vantage_auth::fetch_texture_data_url(&skin.url).await.ok();
        skins.push(AccountSkinDto {
            id: skin.id,
            active: skin.active,
            variant: skin.variant,
            preview,
        });
    }
    Ok(AccountTexturesDto { skins, capes })
}

/// Uploads a PNG skin and returns an immediate 8x8 face preview cropped from
/// the uploaded file. The cached face is cleared so the next open refetches it.
#[tauri::command]
async fn upload_account_skin(
    uuid: String,
    png: Vec<u8>,
    variant: String,
) -> Result<Option<String>, UiError> {
    let services = services()?;
    require_microsoft_account(services, &uuid)?;
    vantage_auth::upload_skin(&uuid, &png, &variant)
        .await
        .map_err(UiError::from)?;
    invalidate_skin_cache(services, &uuid);
    Ok(vantage_auth::skin_face_data_url_from_png(&png).ok())
}

/// Removes the active Minecraft skin for a Microsoft account.
#[tauri::command]
async fn reset_account_skin(uuid: String) -> Result<(), UiError> {
    let services = services()?;
    require_microsoft_account(services, &uuid)?;
    vantage_auth::reset_skin(&uuid)
        .await
        .map_err(UiError::from)?;
    invalidate_skin_cache(services, &uuid);
    Ok(())
}

/// Equips an owned cape, or removes the active cape when `cape_id` is null.
#[tauri::command]
async fn set_account_cape(uuid: String, cape_id: Option<String>) -> Result<(), UiError> {
    let services = services()?;
    require_microsoft_account(services, &uuid)?;
    vantage_auth::set_active_cape(&uuid, cape_id.as_deref())
        .await
        .map_err(UiError::from)
}

/// Returns the account's Minecraft face as a PNG data URL (Microsoft accounts
/// only). Results are cached locally for six hours; stale cache is used if
/// Mojang's session server is temporarily unreachable.
#[tauri::command]
async fn account_skin(uuid: String) -> Result<Option<String>, UiError> {
    let services = services()?;
    let accounts = services
        .store
        .list_accounts()
        .map_err(|err| HostError::Storage(err.to_string()))?;
    let Some(account) = accounts.into_iter().find(|account| account.uuid == uuid) else {
        return Ok(None);
    };
    if account.kind != "microsoft" {
        return Ok(None);
    }
    let id: String = account.uuid.chars().filter(|ch| *ch != '-').collect();
    if id.len() != 32 || !id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Ok(None);
    }

    let cache = services
        .paths
        .root()
        .join("cache")
        .join("skins")
        .join(format!("{id}.png"));
    if skin_cache_is_fresh(&cache) {
        if let Some(bytes) = read_skin_cache(&cache) {
            return Ok(Some(vantage_auth::skin_data_url(&bytes)));
        }
    }

    match vantage_auth::fetch_skin_face(&id).await {
        Ok(Some(face_png)) => {
            write_skin_cache(&cache, &face_png);
            Ok(Some(vantage_auth::skin_data_url(&face_png)))
        }
        Ok(None) => Ok(None),
        Err(err) => {
            if let Some(bytes) = read_skin_cache(&cache) {
                return Ok(Some(vantage_auth::skin_data_url(&bytes)));
            }
            Err(UiError::from(err))
        }
    }
}

#[tauri::command]
fn list_profiles() -> Vec<ProfileSummary> {
    let Ok(services) = services() else {
        return Vec::new();
    };
    match services.store.list_profiles() {
        Ok(profiles) => profiles.iter().map(summary_from).collect(),
        Err(err) => {
            eprintln!("vantage: failed to list profiles: {err}");
            Vec::new()
        }
    }
}

const VERSION_MANIFEST_CACHE: &str = "version_manifest_v2.json";

fn manifest_cache_path(services: &Services) -> std::path::PathBuf {
    services
        .paths
        .root()
        .join("cache")
        .join(VERSION_MANIFEST_CACHE)
}

fn read_cached_manifest(services: &Services) -> Option<vantage_versions::VersionManifest> {
    let bytes = std::fs::read(manifest_cache_path(services)).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn write_cached_manifest(
    services: &Services,
    manifest: &vantage_versions::VersionManifest,
) -> Result<(), UiError> {
    let path = manifest_cache_path(services);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|err| HostError::Storage(err.to_string()))?;
    }
    let encoded =
        serde_json::to_vec(manifest).map_err(|err| HostError::Storage(err.to_string()))?;
    let temp = path.with_extension("json.tmp");
    std::fs::write(&temp, &encoded).map_err(|err| HostError::Storage(err.to_string()))?;
    if path.exists() {
        let _ = std::fs::remove_file(&path);
    }
    std::fs::rename(&temp, &path).map_err(|err| HostError::Storage(err.to_string()))?;
    Ok(())
}

fn version_rows_from_manifest(
    services: &Services,
    manifest: &vantage_versions::VersionManifest,
) -> Vec<VersionRow> {
    let profiles = services.store.list_profiles().unwrap_or_default();
    let mut rows: Vec<VersionRow> = manifest
        .versions
        .iter()
        .filter(|version| version.kind == "release" || version.kind == "snapshot")
        .map(|version| {
            let installed = services.paths.version_jar(&version.id).exists();
            let pinned = profiles
                .iter()
                .any(|profile| profile.pinned && profile.mc_version == version.id);
            let released = version.released.get(..10).unwrap_or(&version.released);
            let mut row = version_row(&version.id, released, installed, pinned);
            if version.kind == "snapshot" {
                row.era = McEra::Snapshot;
                row.label = format!("{} · Snapshot", version.id);
            }
            row
        })
        .collect();
    // Installed first, then curated popular versions, then full releases before
    // snapshots. The manifest order is preserved inside each group.
    sort_version_rows(&mut rows);
    rows
}

/// Offline-first catalogue: reads the cached Piston manifest and falls back to
/// bundled popular versions. No network request is made on startup.
#[tauri::command]
fn list_versions() -> Vec<VersionRow> {
    let Ok(services) = services() else {
        return seed_versions(None);
    };
    if let Some(manifest) = read_cached_manifest(services) {
        return version_rows_from_manifest(services, &manifest);
    }
    seed_versions(Some(services))
}

/// Explicit user action: fetches Mojang's Piston Meta manifest and refreshes
/// the local catalogue cache.
#[tauri::command]
async fn refresh_versions() -> Result<Vec<VersionRow>, UiError> {
    let services = services()?;
    let manifest = match tokio::time::timeout(
        std::time::Duration::from_secs(8),
        vantage_versions::fetch_manifest(&services.downloader),
    )
    .await
    {
        Ok(Ok(manifest)) => manifest,
        Ok(Err(err)) => return Err(HostError::Catalogue(err.to_string()).into()),
        Err(_) => return Err(HostError::Catalogue("request timed out".to_owned()).into()),
    };
    write_cached_manifest(services, &manifest)?;
    Ok(version_rows_from_manifest(services, &manifest))
}

/// Downloads a Minecraft version, its libraries and all asset objects.
#[tauri::command]
async fn install_version(version: String) -> Result<u32, UiError> {
    let services = services()?;
    let app = app_handle()?;

    if let Ok(profiles) = services.store.list_profiles() {
        for profile in profiles {
            if profile.mc_version == version {
                let _ = capture_profile_snapshot(
                    services,
                    &profile,
                    &format!("Before install {version}"),
                );
            }
        }
    }

    let installed = vantage_launch::install(
        &services.downloader,
        &services.paths,
        &version,
        &move |progress: vantage_launch::Progress| {
            let _ = app.emit(
                "download://progress",
                DownloadProgress {
                    phase: progress.phase.to_owned(),
                    done: progress.done,
                    total: progress.total,
                    label: progress.label,
                },
            );
        },
    )
    .await
    .map_err(UiError::from)?;
    Ok(installed.files)
}

#[tauri::command]
fn recent_logs() -> Vec<GameLogLine> {
    game_log()
        .lock()
        .map(|guard| guard.clone())
        .unwrap_or_default()
}

fn snapshot_summary(record: &vantage_snapshots::Snapshot) -> SnapshotSummary {
    SnapshotSummary {
        id: u32::try_from(record.id).unwrap_or(u32::MAX),
        profile_id: record.profile_id.clone(),
        reason: record.reason.clone(),
        created_at: u32::try_from(record.created_at).unwrap_or(u32::MAX),
        size_bytes: u32::try_from(record.size_bytes).unwrap_or(u32::MAX),
    }
}

fn capture_profile_snapshot(
    services: &Services,
    profile: &vantage_store::StoredProfile,
    reason: &str,
) -> Result<SnapshotSummary, UiError> {
    let hud = services
        .store
        .hud_layout()
        .ok()
        .flatten()
        .and_then(|encoded| serde_json::from_str(&encoded).ok());
    let payload = vantage_snapshots::SnapshotPayload {
        profile: serde_json::to_value(summary_from(profile))
            .map_err(|err| HostError::Storage(err.to_string()))?,
        hud,
        instance: None,
    };
    let instance_dir = services.paths.instances_dir().join(&profile.id);
    services
        .snapshots
        .create_with_instance(&profile.id, reason, &payload, &instance_dir)
        .map(|record| snapshot_summary(&record))
        .map_err(|err| HostError::Storage(err.to_string()).into())
}

#[tauri::command]
fn create_snapshot(profile_id: String, reason: String) -> Result<SnapshotSummary, UiError> {
    let services = services()?;
    let profile = services
        .store
        .profile(&profile_id)
        .map_err(|err| HostError::Storage(err.to_string()))?;
    capture_profile_snapshot(services, &profile, &reason)
}

#[tauri::command]
fn list_snapshots(profile_id: String) -> Result<Vec<SnapshotSummary>, UiError> {
    let services = services()?;
    services
        .snapshots
        .list(&profile_id)
        .map(|records| records.iter().map(snapshot_summary).collect())
        .map_err(|err| HostError::Storage(err.to_string()).into())
}

#[tauri::command]
fn restore_snapshot(snapshot_id: u32) -> Result<SnapshotRestoreResult, UiError> {
    let services = services()?;
    let payload = services
        .snapshots
        .payload(i64::from(snapshot_id))
        .map_err(|err| HostError::Storage(err.to_string()))?;
    let summary: ProfileSummary = serde_json::from_value(payload.profile)
        .map_err(|err| HostError::Storage(err.to_string()))?;
    let stored = vantage_store::StoredProfile {
        id: summary.id.clone(),
        name: summary.name,
        mc_version: summary.mc_version,
        loader: summary.loader,
        ram_gb: summary.ram_gb,
        hud_preset: summary.hud_preset,
        renderer: summary.renderer,
        last_played: summary.last_played,
        last_played_at: i64::from(summary.last_played_at),
        pinned: summary.pinned,
    };
    services
        .store
        .replace_profile(&stored)
        .map_err(|err| HostError::Storage(err.to_string()))?;
    if let Some(hud) = payload.hud {
        let encoded =
            serde_json::to_string(&hud).map_err(|err| HostError::Storage(err.to_string()))?;
        let _ = services.store.set_hud_layout(&encoded);
    }
    let instance_dir = services.paths.instances_dir().join(&stored.id);
    let report = services
        .snapshots
        .restore_instance(i64::from(snapshot_id), &instance_dir)
        .map_err(|err| HostError::Storage(err.to_string()))?;
    let restored = services
        .store
        .profile(&stored.id)
        .map_err(|err| HostError::Storage(err.to_string()))?;
    Ok(SnapshotRestoreResult {
        profile: summary_from(&restored),
        files_written: report.files_written,
        mods_enabled: report.mods_enabled,
        mods_disabled: report.mods_disabled,
        extra_mods_disabled: report.extra_mods_disabled,
        missing_mods: report.missing_mods,
    })
}

#[tauri::command]
fn set_profile_ram(profile_id: String, ram_gb: u32) -> Result<(), UiError> {
    let services = services()?;
    services
        .store
        .set_ram_gb(&profile_id, ram_gb)
        .map_err(|err| HostError::Storage(err.to_string()))?;
    Ok(())
}

#[tauri::command]
fn set_profile_renderer(profile_id: String, renderer: RendererPreference) -> Result<(), UiError> {
    let services = services()?;
    if renderer != RendererPreference::Opengl {
        let profile = services
            .store
            .profile(&profile_id)
            .map_err(|err| HostError::Storage(err.to_string()))?;
        let mods_dir = mods_dir_for(services, &profile);
        let preset_locks_renderer = vantage_mods::preset_status(&mods_dir)
            .ok()
            .flatten()
            .is_some_and(|preset| {
                preset.active && vantage_mods::preset_manages_rendering(&preset.preset)
            });
        if preset_locks_renderer {
            return Err(HostError::InvalidInput(
                "Disable the performance preset before changing the renderer".to_owned(),
            )
            .into());
        }
    }
    services
        .store
        .set_renderer(&profile_id, renderer)
        .map_err(|err| HostError::Storage(err.to_string()))?;
    Ok(())
}

/// Next heap size Crash Doctor applies; `None` when the repair cap is reached.
fn next_ram_gb(current: u32) -> Option<u32> {
    if current >= 16 {
        None
    } else if current < 6 {
        Some(6)
    } else {
        Some((current + 2).min(16))
    }
}

fn is_plain_file_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 255
        && !name.contains(['/', '\\', '\0'])
        && name != "."
        && name != ".."
}

async fn resolve_missing_dependencies_for(
    services: &Services,
    profile: &vantage_store::StoredProfile,
    reason: &str,
) -> Result<(SnapshotSummary, vantage_mods::DependencyResolution), UiError> {
    let mods_dir = mods_dir_for(services, profile);
    let scan = vantage_mods::scan_mods(&mods_dir);
    if !scan.issues.iter().any(|issue| {
        matches!(
            issue.kind,
            vantage_mods::ModIssueKind::MissingDependency
                | vantage_mods::ModIssueKind::VersionMismatch
        )
    }) {
        return Err(HostError::InvalidInput(
            "no missing or incompatible mod dependencies were detected in mods/".to_owned(),
        )
        .into());
    }
    let snapshot = capture_profile_snapshot(services, profile, reason)?;
    let resolution = vantage_mods::resolve_dependency_issues(
        &services.downloader,
        &mods_dir,
        &profile.mc_version,
        profile.loader,
    )
    .await
    .map_err(UiError::from)?;
    Ok((snapshot, resolution))
}

fn installed_dependency_list(resolution: &vantage_mods::DependencyResolution) -> Vec<String> {
    resolution
        .installed
        .iter()
        .map(|item| format!("{} {} ({})", item.id, item.version, item.filename))
        .collect()
}

fn dependency_resolution_message(
    prefix: &str,
    snapshot_id: u32,
    resolution: &vantage_mods::DependencyResolution,
) -> String {
    let installed = installed_dependency_list(resolution);
    let mut message = if installed.is_empty() {
        format!("{prefix} · no new dependency jars were installed · snapshot #{snapshot_id} saved")
    } else {
        format!(
            "{prefix}: {} · snapshot #{snapshot_id} saved",
            installed.join(", ")
        )
    };
    if !resolution.remaining_issues.is_empty() {
        let _ = write!(
            message,
            " · {} unresolved mod issue(s) remain in Preflight",
            resolution.remaining_issues.len()
        );
    }
    message
}

/// Explicit user action: downloads missing required mod dependencies from
/// Modrinth after snapshotting the profile.
#[tauri::command]
async fn resolve_mod_dependencies(profile_id: String) -> Result<DependencyResolveResult, UiError> {
    if RUNNING.load(Ordering::SeqCst) {
        return Err(HostError::AlreadyRunning.into());
    }
    let services = services()?;
    let profile = services
        .store
        .profile(&profile_id)
        .map_err(|err| HostError::Storage(err.to_string()))?;
    let (snapshot, resolution) =
        resolve_missing_dependencies_for(services, &profile, "Before dependency resolution")
            .await?;
    Ok(DependencyResolveResult {
        installed: installed_dependency_list(&resolution),
        remaining_issues: resolution
            .remaining_issues
            .iter()
            .map(|issue| issue.message.clone())
            .collect(),
        message: dependency_resolution_message(
            "Resolved missing dependencies",
            snapshot.id,
            &resolution,
        ),
    })
}

/// Applies a Crash Doctor repair to the crashed profile, snapshotting first.
#[tauri::command]
async fn apply_crash_fix(
    profile_id: String,
    signature_id: String,
    mod_file: Option<String>,
) -> Result<CrashFixResult, UiError> {
    if RUNNING.load(Ordering::SeqCst) {
        return Err(HostError::AlreadyRunning.into());
    }
    let services = services()?;
    if signature_id == "missing-dependency" {
        let profile = services
            .store
            .profile(&profile_id)
            .map_err(|err| HostError::Storage(err.to_string()))?;
        let (snapshot, resolution) = resolve_missing_dependencies_for(
            services,
            &profile,
            "Before Crash Doctor dependency resolve",
        )
        .await?;
        return Ok(CrashFixResult {
            message: dependency_resolution_message(
                "Resolved missing mods",
                snapshot.id,
                &resolution,
            ),
            snapshot,
        });
    }
    apply_crash_fix_inner(services, &profile_id, &signature_id, mod_file)
}

/// Last measured session for a profile (local agent only).
#[tauri::command]
fn last_session_stats(profile_id: String) -> Result<Option<SessionStatsSummary>, UiError> {
    let services = services()?;
    services
        .store
        .latest_session_stats(&profile_id)
        .map(|stats| stats.map(session_summary))
        .map_err(|err| HostError::Storage(err.to_string()).into())
}

/// Lifetime frame-sampled playtime totals and recent session history.
#[tauri::command]
fn playtime_stats() -> Result<PlaytimeStatsDto, UiError> {
    let services = services()?;
    playtime_stats_inner(services, unix_now())
}

fn normalize_benchmark_label(label: &str) -> Result<String, UiError> {
    let trimmed = label.trim();
    if trimmed.is_empty() || trimmed.len() > 80 || trimmed.chars().any(char::is_control) {
        return Err(HostError::InvalidInput("benchmark label".to_owned()).into());
    }
    Ok(trimmed.to_owned())
}

fn benchmark_run_dto(run: vantage_store::BenchmarkRun, profile_name: &str) -> BenchmarkRunDto {
    BenchmarkRunDto {
        id: u32::try_from(run.id).unwrap_or(u32::MAX),
        profile_id: run.profile_id,
        profile_name: profile_name.to_owned(),
        label: run.label,
        scene_id: run.scene_id,
        scene_name: run.scene_name,
        finished_at: timestamp_u32(run.finished_at),
        mc_version: run.mc_version,
        loader: run.loader,
        renderer: run.renderer,
        java_major: run.java_major,
        mod_count: run.mod_count,
        snapshot_id: run.snapshot_id.and_then(|id| u32::try_from(id).ok()),
        seconds: run.seconds,
        frames: run.frames,
        avg_fps: run.avg_fps,
        p1_low_fps: run.p1_low_fps,
        peak_fps: run.peak_fps,
        p95_frame_ms: run.p95_frame_ms,
        p99_frame_ms: run.p99_frame_ms,
        slow_frame_pct: run.slow_frame_pct,
        exit_code: run.exit_code,
    }
}

/// Localized Performance Lab history plus any benchmark currently being recorded.
#[tauri::command]
fn benchmark_state() -> Result<BenchmarkStateDto, UiError> {
    let services = services()?;
    let stored_profiles = services
        .store
        .list_profiles()
        .map_err(|err| HostError::Storage(err.to_string()))?;
    let names: std::collections::BTreeMap<String, String> = stored_profiles
        .into_iter()
        .map(|profile| (profile.id, profile.name))
        .collect();
    let profile_name = |profile_id: &str| {
        names
            .get(profile_id)
            .cloned()
            .unwrap_or_else(|| profile_id.to_owned())
    };
    let runs = services
        .store
        .list_benchmark_runs()
        .map_err(|err| HostError::Storage(err.to_string()))?
        .into_iter()
        .map(|run| {
            let name = profile_name(&run.profile_id);
            benchmark_run_dto(run, &name)
        })
        .collect();
    let pending = PENDING_BENCHMARK
        .lock()
        .ok()
        .and_then(|guard| guard.clone())
        .map(|pending| PendingBenchmarkDto {
            profile_name: profile_name(&pending.profile_id),
            profile_id: pending.profile_id,
            label: pending.label,
            scene_id: pending.scene_id,
            scene_name: pending.scene_name,
            snapshot_id: pending.snapshot_id,
            mc_version: pending.mc_version,
            loader: pending.loader,
            renderer: pending.renderer,
            java_major: pending.java_major,
            mod_count: pending.mod_count,
        });
    let scenes = vantage_launch::BENCHMARK_SCENES
        .iter()
        .map(|scene| BenchmarkSceneDto {
            id: scene.id.to_owned(),
            name: scene.name.to_owned(),
            tagline: scene.tagline.to_owned(),
            detail: scene.detail.to_owned(),
            world_version: scene.world_version.to_owned(),
        })
        .collect();
    Ok(BenchmarkStateDto {
        runs,
        pending,
        scenes,
        warmup_seconds: vantage_launch::BENCHMARK_WARMUP_SECONDS,
        window_seconds: vantage_launch::BENCHMARK_WINDOW_SECONDS,
    })
}

/// Scans local singleplayer world stats on explicit user action.
#[tauri::command]
fn scan_local_worlds() -> Result<LocalWorldScanDto, UiError> {
    let services = services()?;
    let official = vantage_playtime::official_launcher_saves();
    scan_local_worlds_inner(services, official)
}

fn playtime_stats_inner(services: &Services, now_unix: i64) -> Result<PlaytimeStatsDto, UiError> {
    let stored_profiles = services
        .store
        .list_profiles()
        .map_err(|err| HostError::Storage(err.to_string()))?;
    let sessions = services
        .store
        .list_session_stats()
        .map_err(|err| HostError::Storage(err.to_string()))?;
    let server_summary = services
        .store
        .server_playtime_summary()
        .map_err(|err| HostError::Storage(err.to_string()))?;
    let profiles_by_id: std::collections::BTreeMap<String, vantage_store::StoredProfile> =
        stored_profiles
            .into_iter()
            .map(|profile| (profile.id.clone(), profile))
            .collect();
    let samples: Vec<vantage_playtime::SessionSample> = sessions
        .into_iter()
        .map(|stats| vantage_playtime::SessionSample {
            profile_id: stats.profile_id,
            finished_at: stats.finished_at,
            seconds: stats.seconds,
            frames: stats.frames,
            avg_fps: stats.avg_fps,
        })
        .collect();
    let summary = vantage_playtime::summarize(&samples, now_unix);

    let profile_name = |profile_id: &str| {
        profiles_by_id
            .get(profile_id)
            .map_or_else(|| profile_id.to_owned(), |profile| profile.name.clone())
    };

    let profiles = summary
        .profiles
        .iter()
        .map(|profile| {
            let stored = profiles_by_id.get(&profile.profile_id);
            PlaytimeProfileDto {
                profile_id: profile.profile_id.clone(),
                name: stored
                    .map_or_else(|| profile.profile_id.clone(), |stored| stored.name.clone()),
                mc_version: stored.map_or_else(String::new, |stored| stored.mc_version.clone()),
                seconds: profile.seconds,
                frames: u32::try_from(profile.frames).unwrap_or(u32::MAX),
                session_count: profile.session_count,
                last_session_at: timestamp_u32(profile.last_session_at),
            }
        })
        .collect();

    let recent_sessions = summary
        .recent_sessions
        .iter()
        .map(|session| PlaytimeSessionDto {
            profile_id: session.profile_id.clone(),
            profile_name: profile_name(&session.profile_id),
            finished_at: timestamp_u32(session.finished_at),
            seconds: session.seconds,
            frames: session.frames,
            avg_fps: session.avg_fps,
        })
        .collect();

    let activity = summary
        .activity
        .iter()
        .map(|day| DailyPlaytimeDto {
            day: day.day.clone(),
            seconds: day.seconds,
        })
        .collect();

    let server_total_seconds = server_summary.iter().map(|server| server.seconds).sum();
    let server_count = u32::try_from(server_summary.len()).unwrap_or(u32::MAX);
    let servers = server_summary
        .into_iter()
        .map(|server| ServerPlaytimeDto {
            server_host: server.server_host,
            seconds: server.seconds,
            session_count: server.session_count,
            last_played_at: timestamp_u32(server.last_played_at),
        })
        .collect();

    Ok(PlaytimeStatsDto {
        total_seconds: summary.total_seconds,
        total_frames: u32::try_from(summary.total_frames).unwrap_or(u32::MAX),
        session_count: summary.session_count,
        profile_count: summary.profile_count,
        average_session_seconds: summary.average_session_seconds,
        longest_session_seconds: summary.longest_session_seconds,
        most_played_profile_name: summary.most_played_profile_id.as_deref().map(profile_name),
        most_played_profile_id: summary.most_played_profile_id.clone(),
        first_session_at: summary.first_session_at.map(timestamp_u32),
        last_session_at: summary.last_session_at.map(timestamp_u32),
        profiles,
        recent_sessions,
        activity,
        server_total_seconds,
        server_count,
        servers,
    })
}

fn scan_local_worlds_inner(
    services: &Services,
    official_saves: Option<std::path::PathBuf>,
) -> Result<LocalWorldScanDto, UiError> {
    let profiles = services
        .store
        .list_profiles()
        .map_err(|err| HostError::Storage(err.to_string()))?;
    let accounts = services
        .store
        .list_accounts()
        .map_err(|err| HostError::Storage(err.to_string()))?;
    let instances = services.paths.instances_dir();
    let mut roots = Vec::new();
    for profile in &profiles {
        let saves_dir = instances.join(&profile.id).join("saves");
        if saves_dir.is_dir() {
            roots.push(vantage_playtime::WorldRoot {
                label: profile.name.clone(),
                saves_dir,
            });
        }
    }
    if let Some(saves_dir) = official_saves
        && saves_dir.is_dir()
    {
        roots.push(vantage_playtime::WorldRoot {
            label: "Official launcher".to_owned(),
            saves_dir,
        });
    }
    let known: Vec<String> = accounts.into_iter().map(|account| account.uuid).collect();
    let scan = vantage_playtime::scan_local_worlds(&roots, &known);
    Ok(LocalWorldScanDto {
        roots_scanned: scan.roots_scanned,
        worlds_scanned: scan.worlds_scanned,
        stats_files_scanned: scan.stats_files_scanned,
        total_seconds: scan.total_seconds,
        worlds: scan
            .worlds
            .into_iter()
            .map(|world| LocalWorldPlaytimeDto {
                name: world.name,
                source: world.source,
                seconds: world.seconds,
            })
            .collect(),
    })
}

#[allow(clippy::too_many_lines)]
fn apply_crash_fix_inner(
    services: &Services,
    profile_id: &str,
    signature_id: &str,
    mod_file: Option<String>,
) -> Result<CrashFixResult, UiError> {
    let profile = services
        .store
        .profile(profile_id)
        .map_err(|err| HostError::Storage(err.to_string()))?;

    match signature_id {
        "oom-heap" => {
            let next = next_ram_gb(profile.ram_gb).ok_or_else(|| {
                HostError::InvalidInput(
                    "RAM is already at the 16 GB Crash Doctor cap; free memory another way"
                        .to_owned(),
                )
            })?;
            let snapshot =
                capture_profile_snapshot(services, &profile, "Before Crash Doctor RAM fix")?;
            services
                .store
                .set_ram_gb(&profile.id, next)
                .map_err(|err| HostError::Storage(err.to_string()))?;
            Ok(CrashFixResult {
                message: format!(
                    "Allocated RAM raised from {} GB to {} GB · snapshot #{} saved",
                    profile.ram_gb, next, snapshot.id
                ),
                snapshot,
            })
        }
        "mixin-conflict" => {
            let file = mod_file.ok_or_else(|| {
                HostError::InvalidInput("choose the mod to disable first".to_owned())
            })?;
            let mods_dir = mods_dir_for(services, &profile);
            let managed = vantage_mods::preset_status(&mods_dir)
                .ok()
                .flatten()
                .is_some_and(|preset| preset.mods.iter().any(|item| item.filename == file));
            if !is_plain_file_name(&file) || managed || !mods_dir.join(&file).is_file() {
                return Err(
                    HostError::InvalidInput("unknown or managed mod file".to_owned()).into(),
                );
            }
            let disabled_dir = mods_dir.with_file_name("mods-disabled");
            std::fs::create_dir_all(&disabled_dir)
                .map_err(|err| HostError::Storage(err.to_string()))?;
            let snapshot =
                capture_profile_snapshot(services, &profile, "Before Crash Doctor mod disable")?;
            std::fs::rename(mods_dir.join(&file), disabled_dir.join(&file))
                .map_err(|err| HostError::Storage(err.to_string()))?;
            Ok(CrashFixResult {
                message: format!(
                    "Disabled {file} · moved to mods-disabled · snapshot #{} saved",
                    snapshot.id
                ),
                snapshot,
            })
        }
        "opengl-unsupported" => {
            if profile.renderer == RendererPreference::Vulkan {
                return Err(HostError::InvalidInput(
                    "this profile is already set to Vulkan; install a vendor GPU driver or try OpenGL again"
                        .to_owned(),
                )
                .into());
            }
            if !vantage_mods::vulkan_supported(&profile.mc_version, profile.loader) {
                return Err(HostError::InvalidInput(
                    "VulkanMod supports Fabric/Quilt 1.18.2+ only; install a vendor GPU driver instead"
                        .to_owned(),
                )
                .into());
            }
            if !vantage_mods::vulkan_runtime_available() {
                return Err(HostError::InvalidInput(
                    "no Vulkan loader was found on this system; install a vendor GPU driver instead"
                        .to_owned(),
                )
                .into());
            }
            let mods_dir = mods_dir_for(services, &profile);
            if vantage_mods::preset_status(&mods_dir)
                .ok()
                .flatten()
                .is_some_and(|preset| {
                    preset.active && vantage_mods::preset_manages_rendering(&preset.preset)
                })
            {
                return Err(HostError::InvalidInput(
                    "a managed performance preset owns this profile's renderer; set the preset to None first"
                        .to_owned(),
                )
                .into());
            }
            let snapshot =
                capture_profile_snapshot(services, &profile, "Before Crash Doctor Vulkan switch")?;
            services
                .store
                .set_renderer(&profile.id, RendererPreference::Vulkan)
                .map_err(|err| HostError::Storage(err.to_string()))?;
            Ok(CrashFixResult {
                message: format!(
                    "Switched renderer to Vulkan · VulkanMod installs on next launch · snapshot #{} saved",
                    snapshot.id
                ),
                snapshot,
            })
        }
        _ => Err(HostError::InvalidInput(
            "Crash Doctor has no automatic repair for this signature yet".to_owned(),
        )
        .into()),
    }
}

/// Reports whether `VulkanMod` can run for this version and what `Auto` resolves to.
#[tauri::command]
fn renderer_status(
    mc_version: String,
    loader: LoaderKind,
    preference: RendererPreference,
) -> RendererStatus {
    let supported = vantage_mods::vulkan_supported(&mc_version, loader);
    let runtime = vantage_mods::vulkan_runtime_available();
    let resolved = vantage_mods::resolve_renderer(preference, &mc_version, loader);
    let note = if !supported {
        "OpenGL only — VulkanMod needs 1.18.2+ on Fabric.".to_owned()
    } else if !runtime {
        "No Vulkan loader found on this system; OpenGL will be used.".to_owned()
    } else {
        match preference {
            RendererPreference::Auto => {
                "VulkanMod installs and verifies automatically on launch.".to_owned()
            }
            RendererPreference::Vulkan => {
                "VulkanMod is downloaded and SHA-1 verified on launch.".to_owned()
            }
            RendererPreference::Opengl => {
                "OpenGL forced; Vantage keeps VulkanMod out of mods.".to_owned()
            }
        }
    };
    RendererStatus {
        preference,
        resolved,
        vulkan_supported: supported,
        vulkan_runtime: runtime,
        note,
    }
}

fn mods_dir_for(services: &Services, profile: &vantage_store::StoredProfile) -> std::path::PathBuf {
    services
        .paths
        .instances_dir()
        .join(&profile.id)
        .join("mods")
}

fn preset_status_dto(status: vantage_mods::PresetStatus) -> PerformancePresetStatus {
    PerformancePresetStatus {
        preset: status.preset,
        active: status.active,
        mods: status
            .mods
            .into_iter()
            .map(|item| PerformancePresetMod {
                slug: item.slug,
                version: item.version,
                filename: item.filename,
                sha1: item.sha1,
            })
            .collect(),
    }
}

#[tauri::command]
fn performance_preset_status(
    profile_id: String,
) -> Result<Option<PerformancePresetStatus>, UiError> {
    let services = services()?;
    let profile = services
        .store
        .profile(&profile_id)
        .map_err(|err| HostError::Storage(err.to_string()))?;
    vantage_mods::preset_status(&mods_dir_for(services, &profile))
        .map(|status| status.map(preset_status_dto))
        .map_err(UiError::from)
}

#[tauri::command]
async fn install_performance_preset(
    profile_id: String,
) -> Result<PerformancePresetStatus, UiError> {
    let services = services()?;
    let profile = services
        .store
        .profile(&profile_id)
        .map_err(|err| HostError::Storage(err.to_string()))?;
    let _ = capture_profile_snapshot(services, &profile, "Before performance preset");
    let mods = mods_dir_for(services, &profile);
    let manifest =
        vantage_mods::ensure_performance(&services.downloader, &mods, &profile.mc_version)
            .await
            .map_err(UiError::from)?;
    services
        .store
        .set_renderer(&profile.id, RendererPreference::Opengl)
        .map_err(|err| HostError::Storage(err.to_string()))?;
    Ok(PerformancePresetStatus {
        preset: manifest.preset,
        active: true,
        mods: manifest
            .mods
            .into_iter()
            .map(|item| PerformancePresetMod {
                slug: item.slug,
                version: item.version,
                filename: item.filename,
                sha1: item.sha1,
            })
            .collect(),
    })
}

#[tauri::command]
async fn install_performance_vulkan_preset(
    profile_id: String,
) -> Result<PerformancePresetStatus, UiError> {
    let services = services()?;
    let profile = services
        .store
        .profile(&profile_id)
        .map_err(|err| HostError::Storage(err.to_string()))?;
    let _ = capture_profile_snapshot(services, &profile, "Before Vulkan performance preset");
    let mods = mods_dir_for(services, &profile);
    let config_mod = config_mod_path();
    let manifest = vantage_mods::ensure_performance_vulkan(
        &services.downloader,
        &mods,
        &profile.mc_version,
        config_mod.as_deref(),
    )
    .await
    .map_err(UiError::from)?;
    install_preset_configs(&services.paths.instances_dir().join(&profile.id));
    services
        .store
        .set_renderer(&profile.id, RendererPreference::Opengl)
        .map_err(|err| HostError::Storage(err.to_string()))?;
    Ok(PerformancePresetStatus {
        preset: manifest.preset,
        active: true,
        mods: manifest
            .mods
            .into_iter()
            .map(|item| PerformancePresetMod {
                slug: item.slug,
                version: item.version,
                filename: item.filename,
                sha1: item.sha1,
            })
            .collect(),
    })
}

#[tauri::command]
fn create_ornithe_profile() -> Result<ProfileSummary, UiError> {
    let services = services()?;
    if let Ok(existing) = services.store.profile("ornithe-189") {
        return Ok(summary_from(&existing));
    }
    let profile = vantage_store::StoredProfile {
        id: "ornithe-189".to_owned(),
        name: "Hypixel 1.8.9 · Argentum".to_owned(),
        mc_version: "1.8.9".to_owned(),
        loader: LoaderKind::Ornithe,
        ram_gb: 3,
        hud_preset: "Minimal PvP".to_owned(),
        renderer: RendererPreference::Auto,
        last_played: "Never".to_owned(),
        last_played_at: 0,
        pinned: true,
    };
    services
        .store
        .insert_profile(&profile)
        .map_err(|err| HostError::Storage(err.to_string()))?;
    Ok(summary_from(&profile))
}

#[tauri::command]
async fn install_argentum_preset(profile_id: String) -> Result<PerformancePresetStatus, UiError> {
    let services = services()?;
    let profile = services
        .store
        .profile(&profile_id)
        .map_err(|err| HostError::Storage(err.to_string()))?;
    let _ = capture_profile_snapshot(services, &profile, "Before Argentum preset");
    let mods = mods_dir_for(services, &profile);
    let manifest = vantage_mods::ensure_argentum(&services.downloader, &mods, &profile.mc_version)
        .await
        .map_err(UiError::from)?;
    services
        .store
        .set_renderer(&profile.id, RendererPreference::Opengl)
        .map_err(|err| HostError::Storage(err.to_string()))?;
    let _ = apply_189_performance_files(services, &profile)?;
    Ok(PerformancePresetStatus {
        preset: manifest.preset,
        active: true,
        mods: manifest
            .mods
            .into_iter()
            .map(|item| PerformancePresetMod {
                slug: item.slug,
                version: item.version,
                filename: item.filename,
                sha1: item.sha1,
            })
            .collect(),
    })
}

#[tauri::command]
fn apply_189_performance(profile_id: String) -> Result<u32, UiError> {
    let services = services()?;
    let profile = services
        .store
        .profile(&profile_id)
        .map_err(|err| HostError::Storage(err.to_string()))?;
    if profile.mc_version != "1.8.9" {
        return Err(HostError::InvalidInput("profile is not Minecraft 1.8.9".to_owned()).into());
    }
    let _ = capture_profile_snapshot(services, &profile, "Before 1.8.9 performance settings");
    let changed = apply_189_performance_files(services, &profile)?;
    Ok(u32::try_from(changed).unwrap_or(u32::MAX))
}

#[tauri::command]
fn export_bundle(profile_id: String) -> Result<BundleExport, UiError> {
    let services = services()?;
    let profile = services
        .store
        .profile(&profile_id)
        .map_err(|err| HostError::Storage(err.to_string()))?;
    let hud = services
        .store
        .hud_layout()
        .ok()
        .flatten()
        .and_then(|encoded| serde_json::from_str(&encoded).ok());
    let mods_dir = mods_dir_for(services, &profile);
    let preset = vantage_mods::preset_status(&mods_dir).ok().flatten();
    let managed: std::collections::BTreeSet<String> =
        preset
            .as_ref()
            .map_or_else(std::collections::BTreeSet::new, |status| {
                status
                    .mods
                    .iter()
                    .map(|item| item.filename.clone())
                    .collect()
            });
    let mut mods: Vec<vantage_bundles::BundleMod> =
        preset.as_ref().map_or_else(Vec::new, |status| {
            status
                .mods
                .iter()
                .map(|item| vantage_bundles::BundleMod {
                    slug: item.slug.clone(),
                    version: item.version.clone(),
                    filename: item.filename.clone(),
                    sha1: item.sha1.clone(),
                })
                .collect()
        });
    for item in vantage_mods::exportable_user_mods(&mods_dir, &managed).map_err(UiError::from)? {
        mods.push(vantage_bundles::BundleMod {
            slug: item.slug,
            version: item.version,
            filename: item.filename,
            sha1: item.sha1,
        });
    }
    let bundle = vantage_bundles::Bundle {
        schema: vantage_bundles::BUNDLE_SCHEMA,
        name: profile.name,
        mc_version: profile.mc_version,
        loader: profile.loader,
        renderer: profile.renderer,
        ram_gb: profile.ram_gb,
        hud_preset: profile.hud_preset,
        hud,
        preset: preset.as_ref().map(|status| status.preset.clone()),
        mods,
    };
    let (code, json) = vantage_bundles::export(&bundle).map_err(UiError::from)?;
    Ok(BundleExport { code, json })
}

#[tauri::command]
fn import_bundle(json: String) -> Result<ProfileSummary, UiError> {
    let services = services()?;
    let bundle = vantage_bundles::import(&json).map_err(UiError::from)?;

    if let Ok(profiles) = services.store.list_profiles() {
        for profile in profiles {
            let _ = capture_profile_snapshot(services, &profile, "Before bundle import");
        }
    }

    let code = vantage_bundles::code_for(&json).to_ascii_lowercase();
    let base = format!("bundle-{code}");
    let mut id = base.clone();
    let mut suffix = 2;
    while services.store.profile(&id).is_ok() {
        id = format!("{base}-{suffix}");
        suffix += 1;
    }

    let vantage_bundles::Bundle {
        name,
        mc_version,
        loader,
        renderer,
        ram_gb,
        hud_preset,
        hud,
        preset,
        mods,
        ..
    } = bundle;
    if !mods.is_empty() {
        let owned: Vec<vantage_mods::PresetMod> = mods
            .into_iter()
            .map(|item| vantage_mods::PresetMod {
                slug: item.slug,
                version: item.version,
                filename: item.filename,
                sha1: item.sha1,
            })
            .collect();
        vantage_mods::write_owned(
            &services.paths.instances_dir().join(&id).join("mods"),
            preset.as_deref(),
            &owned,
        )
        .map_err(UiError::from)?;
    }
    if let Some(hud) = hud {
        let encoded =
            serde_json::to_string(&hud).map_err(|err| HostError::Storage(err.to_string()))?;
        let _ = services.store.set_hud_layout(&encoded);
    }

    let profile = vantage_store::StoredProfile {
        id,
        name,
        mc_version,
        loader,
        ram_gb,
        hud_preset,
        renderer,
        last_played: "Never".to_owned(),
        last_played_at: 0,
        pinned: true,
    };
    services
        .store
        .insert_profile(&profile)
        .map_err(|err| HostError::Storage(err.to_string()))?;
    Ok(summary_from(&profile))
}

#[tauri::command]
fn create_profile(
    mc_version: String,
    loader: LoaderKind,
    name: String,
) -> Result<ProfileSummary, UiError> {
    let services = services()?;
    let name = name.trim().to_owned();
    if name.is_empty() || name.len() > 80 {
        return Err(HostError::InvalidInput("profile name".to_owned()).into());
    }
    if !matches!(
        loader,
        LoaderKind::Vanilla
            | LoaderKind::VantageCore
            | LoaderKind::Fabric
            | LoaderKind::Ornithe
            | LoaderKind::Forge
            | LoaderKind::NeoForge
    ) {
        return Err(HostError::InvalidInput(format!("loader {loader:?}")).into());
    }
    if loader == LoaderKind::NeoForge && !vantage_loaders::neoforge_supported(&mc_version) {
        return Err(
            HostError::InvalidInput("NeoForge needs Minecraft 1.20.2 or newer".to_owned()).into(),
        );
    }
    if mc_version.is_empty()
        || mc_version.len() > 32
        || !mc_version
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
    {
        return Err(HostError::InvalidInput("Minecraft version".to_owned()).into());
    }

    let key = match loader {
        LoaderKind::Fabric => "fabric",
        LoaderKind::Ornithe => "ornithe",
        LoaderKind::Forge => "forge",
        LoaderKind::NeoForge => "neo-forge",
        LoaderKind::VantageCore => "vantage-core",
        _ => "vanilla",
    };
    let base = format!("{key}-{}", mc_version.replace(['.', '-', '_'], ""));
    let mut id = base.clone();
    let mut suffix = 2;
    while services.store.profile(&id).is_ok() {
        id = format!("{base}-{suffix}");
        suffix += 1;
    }
    let era = ease_era(&mc_version);
    let profile = vantage_store::StoredProfile {
        id,
        name,
        mc_version,
        loader,
        ram_gb: if era == McEra::LegacyPvp { 2 } else { 4 },
        hud_preset: if era == McEra::LegacyPvp {
            "Minimal PvP".to_owned()
        } else {
            "Clean".to_owned()
        },
        renderer: RendererPreference::Auto,
        last_played: "Never".to_owned(),
        last_played_at: 0,
        pinned: true,
    };
    services
        .store
        .insert_profile(&profile)
        .map_err(|err| HostError::Storage(err.to_string()))?;
    Ok(summary_from(&profile))
}

fn profile_for_edit(
    services: &Services,
    profile_id: &str,
) -> Result<vantage_store::StoredProfile, UiError> {
    match services.store.profile(profile_id) {
        Ok(profile) => Ok(profile),
        Err(vantage_store::Error::ProfileNotFound(_)) => {
            Err(HostError::UnknownProfile(profile_id.to_owned()).into())
        }
        Err(err) => Err(HostError::Storage(err.to_string()).into()),
    }
}

fn remove_profile_files(
    services: &Services,
    profile: &vantage_store::StoredProfile,
) -> Result<(), UiError> {
    if !is_plain_file_name(&profile.id) {
        return Err(HostError::InvalidInput("profile id".to_owned()).into());
    }
    let instance_dir = services.paths.instances_dir().join(&profile.id);
    if instance_dir.exists() {
        std::fs::remove_dir_all(&instance_dir)
            .map_err(|err| HostError::Storage(format!("could not remove instance files: {err}")))?;
    }
    services
        .snapshots
        .delete_for_profile(&profile.id)
        .map_err(|err| HostError::Storage(err.to_string()))?;
    Ok(())
}

fn delete_profile_inner(services: &Services, profile_id: &str) -> Result<(), UiError> {
    let profile = profile_for_edit(services, profile_id)?;
    if vantage_store::is_ready_made_profile(&profile.id) {
        return Err(HostError::ReadyMadeProfile.into());
    }
    let profiles = services
        .store
        .list_profiles()
        .map_err(|err| HostError::Storage(err.to_string()))?;
    if profiles.len() <= 1 {
        return Err(HostError::LastProfile.into());
    }
    remove_profile_files(services, &profile)?;
    services
        .store
        .delete_profile(&profile.id)
        .map_err(|err| match err {
            vantage_store::Error::LastProfile => UiError::from(HostError::LastProfile),
            vantage_store::Error::ReadyMadeProfile => UiError::from(HostError::ReadyMadeProfile),
            other => UiError::from(HostError::Storage(other.to_string())),
        })?;
    Ok(())
}

fn uninstall_profile_inner(services: &Services, profile_id: &str) -> Result<(), UiError> {
    let profile = profile_for_edit(services, profile_id)?;
    remove_profile_files(services, &profile)?;
    services
        .store
        .touch_profile(&profile.id, "Never")
        .map_err(|err| HostError::Storage(err.to_string()))?;
    Ok(())
}

/// Deletes a profile after removing its instance files, snapshots and session
/// stats. Blocked while a Minecraft session is running, for the last profile,
/// and for protected ready-made Vantage profiles (use `uninstall_profile`).
#[tauri::command]
fn delete_profile(profile_id: String) -> Result<(), UiError> {
    if RUNNING.load(Ordering::SeqCst) {
        return Err(HostError::AlreadyRunning.into());
    }
    let services = services()?;
    delete_profile_inner(services, &profile_id)
}

/// Removes a profile's instance files and snapshots while keeping the profile
/// row and tracked playtime so it can be launched and reinstalled later.
#[tauri::command]
fn uninstall_profile(profile_id: String) -> Result<(), UiError> {
    if RUNNING.load(Ordering::SeqCst) {
        return Err(HostError::AlreadyRunning.into());
    }
    let services = services()?;
    uninstall_profile_inner(services, &profile_id)
}

#[tauri::command]
fn list_mods(profile_id: String) -> Result<Vec<InstanceMod>, UiError> {
    let services = services()?;
    let profile = services
        .store
        .profile(&profile_id)
        .map_err(|err| HostError::Storage(err.to_string()))?;
    let instance = services.paths.instances_dir().join(&profile.id);
    let managed: std::collections::BTreeSet<String> =
        vantage_mods::preset_status(&instance.join("mods"))
            .ok()
            .flatten()
            .map_or_else(std::collections::BTreeSet::new, |preset| {
                preset.mods.into_iter().map(|item| item.filename).collect()
            });
    let mut mods = read_mod_dir(&instance.join("mods"), true, &managed);
    mods.extend(read_mod_dir(
        &instance.join("mods-disabled"),
        false,
        &managed,
    ));
    mods.sort_by(|left, right| {
        right
            .enabled
            .cmp(&left.enabled)
            .then_with(|| left.filename.cmp(&right.filename))
    });
    Ok(mods)
}

fn set_mod_enabled_inner(
    services: &Services,
    profile_id: &str,
    filename: &str,
    enabled: bool,
) -> Result<(), UiError> {
    let profile = services
        .store
        .profile(profile_id)
        .map_err(|err| HostError::Storage(err.to_string()))?;
    if !is_plain_file_name(filename) || !filename.to_ascii_lowercase().ends_with(".jar") {
        return Err(HostError::InvalidInput("mod filename".to_owned()).into());
    }
    let mods_dir = mods_dir_for(services, &profile);
    let managed = vantage_mods::preset_status(&mods_dir)
        .ok()
        .flatten()
        .is_some_and(|preset| preset.mods.iter().any(|item| item.filename == filename));
    if managed {
        return Err(HostError::InvalidInput(
            "this mod is managed by a Vantage preset; change or remove the preset instead"
                .to_owned(),
        )
        .into());
    }
    let enabled_path = mods_dir.join(filename);
    let disabled_dir = mods_dir.with_file_name("mods-disabled");
    let disabled_path = disabled_dir.join(filename);
    let (source, dest) = if enabled {
        (disabled_path, enabled_path)
    } else {
        (enabled_path, disabled_path)
    };
    if !source.is_file() {
        let state = if enabled { "disabled" } else { "enabled" };
        return Err(HostError::InvalidInput(format!("mod is not {state}")).into());
    }
    if dest.exists() {
        return Err(HostError::InvalidInput(
            "another mod with that filename already exists in the destination folder".to_owned(),
        )
        .into());
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|err| HostError::Storage(err.to_string()))?;
    }
    std::fs::rename(&source, &dest).map_err(|err| HostError::Storage(err.to_string()))?;
    Ok(())
}

/// Moves an unmanaged mod jar between `mods/` and `mods-disabled/`.
#[tauri::command]
fn set_mod_enabled(profile_id: String, filename: String, enabled: bool) -> Result<(), UiError> {
    if RUNNING.load(Ordering::SeqCst) {
        return Err(HostError::AlreadyRunning.into());
    }
    let services = services()?;
    set_mod_enabled_inner(services, &profile_id, &filename, enabled)
}

fn read_mod_dir(
    path: &std::path::Path,
    enabled: bool,
    managed: &std::collections::BTreeSet<String>,
) -> Vec<InstanceMod> {
    std::fs::read_dir(path).map_or_else(
        |_| Vec::new(),
        |entries| {
            entries
                .filter_map(Result::ok)
                .filter_map(|entry| {
                    let filename = entry.file_name().to_string_lossy().to_string();
                    if !filename.to_ascii_lowercase().ends_with(".jar") {
                        return None;
                    }
                    Some(InstanceMod {
                        managed: managed.contains(&filename),
                        filename,
                        enabled,
                    })
                })
                .collect()
        },
    )
}

#[tauri::command]
fn open_snapshots_folder() -> Result<(), UiError> {
    let services = services()?;
    open_folder(services.paths.root()).map_err(|source| HostError::Spawn(source.to_string()).into())
}

fn open_folder(path: &std::path::Path) -> std::io::Result<()> {
    #[cfg(windows)]
    let mut command = {
        let mut command = Command::new("explorer.exe");
        command.arg(path);
        command
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = Command::new("open");
        command.arg(path);
        command
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = {
        let mut command = Command::new("xdg-open");
        command.arg(path);
        command
    };
    command.spawn().map(|_| ())
}

#[tauri::command]
fn verify_java(major: u8) -> bool {
    SERVICES.get().is_some_and(|services| {
        vantage_java::is_installed(&services.paths.java_dir(), u32::from(major))
    })
}

#[tauri::command]
fn remove_performance_preset(profile_id: String) -> Result<(), UiError> {
    let services = services()?;
    let profile = services
        .store
        .profile(&profile_id)
        .map_err(|err| HostError::Storage(err.to_string()))?;
    let _ = capture_profile_snapshot(services, &profile, "Before performance preset removal");
    vantage_mods::remove_preset(&mods_dir_for(services, &profile)).map_err(UiError::from)?;
    services
        .store
        .set_renderer(&profile.id, RendererPreference::Auto)
        .map_err(|err| HostError::Storage(err.to_string()))?;
    Ok(())
}

/// Preflight Guard: validates JRE era, memory and mod load before launch.
fn preview_profile(id: String) -> vantage_store::StoredProfile {
    vantage_store::StoredProfile {
        id,
        name: "Preview".to_owned(),
        mc_version: "1.8.9".to_owned(),
        loader: LoaderKind::VantageCore,
        ram_gb: 2,
        hud_preset: "Minimal PvP".to_owned(),
        renderer: RendererPreference::Auto,
        last_played: "Never".to_owned(),
        last_played_at: 0,
        pinned: true,
    }
}

#[tauri::command]
fn preflight(profile_id: String) -> PreflightReport {
    let Ok(services) = services() else {
        return preflight_for(&preview_profile(profile_id), None, 0);
    };
    let Ok(profile) = services.store.profile(&profile_id) else {
        return preflight_for(&preview_profile(profile_id), None, 0);
    };
    let summary = summary_from(&profile);
    let mods_dir = mods_dir_for(services, &profile);
    preflight_for(&profile, Some(&mods_dir), summary.mod_count)
}

/// Preflight for a version/loader being previewed before a profile exists.
#[tauri::command]
fn preflight_draft(
    mc_version: String,
    ram_gb: u32,
    mod_count: u32,
    loader: LoaderKind,
) -> PreflightReport {
    let profile = vantage_store::StoredProfile {
        id: "draft".to_owned(),
        name: "Draft".to_owned(),
        mc_version,
        loader,
        ram_gb,
        hud_preset: "Clean".to_owned(),
        renderer: RendererPreference::Auto,
        last_played: "Never".to_owned(),
        last_played_at: 0,
        pinned: true,
    };
    preflight_for(&profile, None, mod_count)
}

const CONFLICT_FAMILIES: [(&str, &[&str]); 14] = [
    ("Sodium", &["sodium"]),
    ("Lithium", &["lithium"]),
    ("FerriteCore", &["ferritecore"]),
    ("Krypton", &["krypton"]),
    ("Fabric API", &["fabric-api"]),
    ("C2ME", &["c2me"]),
    ("ModernFix", &["modernfix"]),
    ("Polydium", &["polydium"]),
    ("VulkanMod", &["vulkanmod"]),
    ("OptiFine", &["optifine"]),
    ("Embeddium", &["embeddium"]),
    ("Rubidium", &["rubidium"]),
    ("Iris", &["iris"]),
    ("OneConfig", &["oneconfig"]),
];

fn enabled_jars(mods_dir: &std::path::Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(mods_dir) else {
        return Vec::new();
    };
    let mut jars: Vec<String> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name.to_ascii_lowercase().ends_with(".jar"))
        .collect();
    jars.sort();
    jars
}

fn preflight_mod_check(
    loader: LoaderKind,
    mod_count: u32,
    jars: &[String],
    scan: Option<&vantage_mods::ModScan>,
) -> (CheckState, String) {
    let mut issues: Vec<String> = Vec::new();
    if matches!(loader, LoaderKind::Vanilla | LoaderKind::VantageCore) && !jars.is_empty() {
        issues.push(format!(
            "{} jars in mods/ will not load on {} — pick a mod loader.",
            jars.len(),
            loader_label(loader)
        ));
    }
    let lowered: Vec<(String, String)> = jars
        .iter()
        .map(|name| (name.clone(), name.to_ascii_lowercase()))
        .collect();
    for (label, needles) in CONFLICT_FAMILIES {
        let matches: Vec<&str> = lowered
            .iter()
            .filter(|(_, lower)| {
                needles.iter().any(|needle| lower.contains(needle))
                    && !is_companion_mod(label, lower)
            })
            .map(|(name, _)| name.as_str())
            .collect();
        if matches.len() > 1 {
            issues.push(format!(
                "{label}: {} versions installed ({})",
                matches.len(),
                matches.join(", ")
            ));
        }
    }
    let has_optifine = lowered.iter().any(|(_, lower)| lower.contains("optifine"));
    let has_replacement = lowered.iter().any(|(_, lower)| {
        ["sodium", "embeddium", "rubidium"]
            .iter()
            .any(|token| lower.contains(token))
    });
    if has_optifine && has_replacement {
        issues.push(
            "OptiFine conflicts with Sodium/Embeddium/Rubidium — keep only one renderer mod."
                .to_owned(),
        );
    }
    let has_vulkanmod = lowered.iter().any(|(_, lower)| lower.contains("vulkanmod"));
    let has_polydium = lowered.iter().any(|(_, lower)| lower.contains("polydium"));
    if has_vulkanmod && has_polydium {
        issues
            .push("VulkanMod conflicts with Polydium — keep only one Vulkan renderer.".to_owned());
    }
    if let Some(scan) = scan {
        for issue in scan.issues.iter().take(6) {
            if !issues.contains(&issue.message) {
                issues.push(issue.message.clone());
            }
        }
        if scan.issues.len() > 6 {
            issues.push(format!(
                "and {} more mod metadata issues",
                scan.issues.len() - 6
            ));
        }
    }
    if !issues.is_empty() {
        (CheckState::Error, issues.join(" · "))
    } else if mod_count > 150 {
        (
            CheckState::Warn,
            format!("{mod_count} mods — expect a 20–40s startup and check for duplicate mixins."),
        )
    } else if mod_count == 0 {
        (
            CheckState::Ok,
            "No enabled mods — nothing to resolve.".to_owned(),
        )
    } else {
        (
            CheckState::Ok,
            format!("{mod_count} enabled mods in mods/ · no duplicate families found."),
        )
    }
}

fn is_companion_mod(label: &str, lower: &str) -> bool {
    match label {
        "Sodium" => {
            lower.contains("sodium-extra")
                || lower.contains("sodiumoptions")
                || lower.contains("sodiumdynamic")
        }
        "Iris" => lower.contains("iridium"),
        _ => false,
    }
}

fn preflight_loader_check(
    loader: LoaderKind,
    mc_version: &str,
    era: McEra,
    mod_count: u32,
) -> (CheckState, String) {
    if loader == LoaderKind::Quilt {
        (
            CheckState::Error,
            "Quilt is not supported yet — choose Fabric instead.".to_owned(),
        )
    } else if loader == LoaderKind::NeoForge && era != McEra::Modern {
        (
            CheckState::Error,
            "NeoForge installers are modern-only (1.20.2+).".to_owned(),
        )
    } else if loader == LoaderKind::NeoForge && !vantage_loaders::neoforge_supported(mc_version) {
        (
            CheckState::Error,
            "NeoForge needs Minecraft 1.20.2 or newer.".to_owned(),
        )
    } else if matches!(era, McEra::LegacyPvp) && mod_count > 60 {
        (
            CheckState::Warn,
            format!("{mod_count} legacy mods — verify Forge build and mixin order before launch."),
        )
    } else {
        (
            CheckState::Ok,
            format!("{} era loader matrix matched.", era_label(era)),
        )
    }
}

fn preflight_for(
    profile: &vantage_store::StoredProfile,
    mods_dir: Option<&std::path::Path>,
    mod_count: u32,
) -> PreflightReport {
    let mc_version = profile.mc_version.clone();
    let ram_gb = profile.ram_gb;
    let loader = profile.loader;
    let era = ease_era(&mc_version);
    let major = profile_java_major(loader, &mc_version, era);
    let runtime = vantage_java::runtime_label_for_major(major).to_owned();

    let mut checks = Vec::new();

    checks.push(PreflightCheck {
        id: "runtime".to_owned(),
        label: "Java runtime".to_owned(),
        state: CheckState::Ok,
        detail: format!("{runtime} provisioned automatically for {mc_version}."),
    });

    let (ram_state, ram_detail) = if ram_gb == 0 {
        (
            CheckState::Error,
            "Allocate at least 1 GB before launching.".to_owned(),
        )
    } else if ram_gb == 1 {
        (
            CheckState::Warn,
            "Under 2 GB will stutter on any render distance above 8.".to_owned(),
        )
    } else if mod_count > 100 && ram_gb < 4 {
        (
            CheckState::Warn,
            format!("{mod_count} mods with only {ram_gb} GB — 4 GB or more is recommended."),
        )
    } else if ram_gb <= 8 {
        (
            CheckState::Ok,
            format!("{ram_gb} GB is within the recommended range."),
        )
    } else {
        (
            CheckState::Warn,
            format!("{ram_gb} GB is more than most packs need and can lengthen GC pauses."),
        )
    };
    checks.push(PreflightCheck {
        id: "memory".to_owned(),
        label: "Allocated memory".to_owned(),
        state: ram_state,
        detail: ram_detail,
    });

    let jars = mods_dir.map_or_else(Vec::new, enabled_jars);
    let scan = mods_dir.map(vantage_mods::scan_mods);
    let (mod_state, mod_detail) = preflight_mod_check(loader, mod_count, &jars, scan.as_ref());
    checks.push(PreflightCheck {
        id: "mods".to_owned(),
        label: "Mod resolution".to_owned(),
        state: mod_state,
        detail: mod_detail,
    });

    let (loader_state, loader_detail) = preflight_loader_check(loader, &mc_version, era, mod_count);
    checks.push(PreflightCheck {
        id: "loader".to_owned(),
        label: "Loader compatibility".to_owned(),
        state: loader_state,
        detail: loader_detail,
    });

    let jvm_detail = if major >= 25 {
        "Java 25 G1GC, compact object headers and Vector API tuning enabled.".to_owned()
    } else {
        "Era runtime defaults; Java 25 tuning applies to modern Fabric and Ornithe.".to_owned()
    };
    checks.push(PreflightCheck {
        id: "jvm".to_owned(),
        label: "JVM flags".to_owned(),
        state: CheckState::Ok,
        detail: jvm_detail,
    });

    let ok = checks.iter().filter(|c| c.state == CheckState::Ok).count();
    let total = checks.len().max(1);
    let score = u8::try_from((ok * 100) / total).unwrap_or(100);
    let can_launch = !checks.iter().any(|c| c.state == CheckState::Error);

    PreflightReport {
        mc_version,
        era,
        java_major: major,
        runtime,
        checks,
        can_launch,
        score,
    }
}

fn loader_label(loader: LoaderKind) -> &'static str {
    match loader {
        LoaderKind::VantageCore => "Vantage Core",
        LoaderKind::Fabric => "Fabric",
        LoaderKind::Ornithe => "Ornithe",
        LoaderKind::NeoForge => "NeoForge",
        LoaderKind::Forge => "Forge",
        LoaderKind::Quilt => "Quilt",
        LoaderKind::Vanilla => "Vanilla",
    }
}

/// The shipped Crash Doctor ruleset, rendered in Console.
#[tauri::command]
fn crash_signatures() -> Vec<CrashSignatureDto> {
    vantage_diagnostics::common_signatures()
        .iter()
        .map(signature_dto)
        .collect()
}

/// Matches a pasted log against the Crash Doctor ruleset.
#[tauri::command]
fn analyze_log(text: String) -> Option<CrashSignatureDto> {
    vantage_diagnostics::detect(&text).map(signature_dto)
}

/// One-click safe log export: strips usernames and home paths.
#[tauri::command]
fn redact_log(text: String) -> String {
    vantage_core::redact(&text)
}

fn offline_hud_status() -> HudSyncStatus {
    HudSyncStatus {
        protocol: vantage_ipc::PROTOCOL_VERSION,
        endpoint: "offline".to_owned(),
        transport: "none".to_owned(),
        authenticated: false,
        accepted_widgets: 0,
        last_message_bytes: 0,
    }
}

/// Persisted contextual auto-profile rules and available HUD preset names.
#[tauri::command]
fn auto_profiles() -> Result<AutoProfilesStateDto, UiError> {
    let services = services()?;
    Ok(auto_profiles_state(load_auto_profile_rules(services)))
}

/// Applies one of the built-in HUD presets immediately and returns its layout.
#[tauri::command]
fn apply_hud_preset(preset_name: String) -> Result<Vec<HudWidgetDto>, UiError> {
    let services = services()?;
    if !hud_preset_names().contains(&preset_name) {
        return Err(HostError::InvalidInput(format!("unknown HUD preset: {preset_name}")).into());
    }
    let layout = hud_preset_layout(&preset_name);
    persist_hud_layout(services, &layout)?;
    Ok(layout)
}

/// Validates and persists auto-profile rules locally.
#[tauri::command]
fn save_auto_profiles(mut rules: Vec<AutoProfileRuleDto>) -> Result<AutoProfilesStateDto, UiError> {
    let services = services()?;
    let presets = hud_preset_names();
    validate_auto_profile_rules(&mut rules, &presets)
        .map_err(|message| UiError::from(HostError::InvalidInput(message)))?;
    let encoded =
        serde_json::to_string(&rules).map_err(|err| HostError::Storage(err.to_string()))?;
    services
        .store
        .set_setting(AUTO_PROFILES_KEY, &encoded)
        .map_err(|err| HostError::Storage(err.to_string()))?;
    Ok(auto_profiles_state(rules))
}

/// Status of the in-game HUD bridge, reflecting the latest live pipe sync or
/// local file fallback.
#[tauri::command]
fn hud_sync_status() -> HudSyncStatus {
    HUD_SYNC_STATUS
        .lock()
        .ok()
        .and_then(|guard| guard.clone())
        .unwrap_or_else(offline_hud_status)
}

/// HUD layout shared by the launcher and the in-game renderer (persisted in SQLite).
#[tauri::command]
fn hud_layout() -> Vec<HudWidgetDto> {
    services().map_or_else(|_| seed_widgets(), hud_layout_for)
}

/// Persists a HUD layout locally and sends it to the running game over the
/// authenticated per-launch named pipe when available.
#[tauri::command]
fn sync_hud_layout(widgets: Vec<HudWidgetDto>) -> HudSyncStatus {
    let mut stored_bytes = 0;
    let mut encoded_layout = None;
    if let Ok(services) = services()
        && let Ok(encoded) = serde_json::to_string(&widgets)
    {
        let _ = services.store.set_hud_layout(&encoded);
        sync_hud_layout_file(services, &widgets);
        stored_bytes = u32::try_from(encoded.len()).unwrap_or(u32::MAX);
        encoded_layout = Some(encoded);
    }
    let mut status = HudSyncStatus {
        protocol: vantage_ipc::PROTOCOL_VERSION,
        endpoint: "saved locally".to_owned(),
        transport: "file".to_owned(),
        authenticated: false,
        accepted_widgets: u32::try_from(widgets.len()).unwrap_or(u32::MAX),
        last_message_bytes: stored_bytes,
    };
    if RUNNING.load(Ordering::SeqCst)
        && let Some(encoded) = encoded_layout.as_deref()
        && let Some(nonce) = HUD_NONCE.lock().ok().and_then(|guard| guard.clone())
        && let Ok(accepted) = vantage_ipc::send_layout(&nonce, encoded)
    {
        status = HudSyncStatus {
            protocol: vantage_ipc::PROTOCOL_VERSION,
            endpoint: "live HUD".to_owned(),
            transport: "named_pipe".to_owned(),
            authenticated: true,
            accepted_widgets: accepted,
            last_message_bytes: stored_bytes,
        };
    }
    if let Ok(mut guard) = HUD_SYNC_STATUS.lock() {
        *guard = Some(status.clone());
    }
    status
}

/// Launches a profile for real: install, provision Java, spawn, stream logs.
#[tauri::command]
async fn launch_profile(profile_id: String) -> Result<ProfileSummary, UiError> {
    if RUNNING.swap(true, Ordering::SeqCst) {
        return Err(HostError::AlreadyRunning.into());
    }
    let result = launch_inner(profile_id).await;
    if result.is_err() {
        RUNNING.store(false, Ordering::SeqCst);
    }
    result
}

fn benchmark_worlds_dir() -> Option<std::path::PathBuf> {
    if let Some(app) = APP.get()
        && let Ok(dir) = app.path().resource_dir()
    {
        for candidate in [
            dir.join("resources").join("benchmark-worlds"),
            dir.join("benchmark-worlds"),
        ] {
            if candidate.is_dir() {
                return Some(candidate);
            }
        }
    }
    let source = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("resources")
        .join("benchmark-worlds");
    source.is_dir().then_some(source)
}

/// Captures a rollback snapshot, optionally installs a fresh official benchmark
/// world, marks the next launch as a benchmark trial, and launches normally.
#[tauri::command]
async fn launch_benchmark(
    profile_id: String,
    label: String,
    scene_id: Option<String>,
) -> Result<ProfileSummary, UiError> {
    let label = normalize_benchmark_label(&label)?;
    if RUNNING.load(Ordering::SeqCst) {
        return Err(HostError::AlreadyRunning.into());
    }
    let services = services()?;
    let profile = profile_for_edit(services, &profile_id)?;
    let scene = match scene_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(id) => {
            let scene = vantage_launch::benchmark_scene(id)
                .ok_or_else(|| HostError::InvalidInput("unknown benchmark scene".to_owned()))?;
            if profile.mc_version != scene.world_version {
                return Err(HostError::InvalidInput(format!(
                    "official benchmark world requires Minecraft {} (profile is {})",
                    scene.world_version, profile.mc_version
                ))
                .into());
            }
            Some(scene)
        }
        None => None,
    };
    if let Some(scene) = scene {
        let worlds_dir = benchmark_worlds_dir().ok_or_else(|| {
            HostError::Storage("official benchmark world resources are missing".to_owned())
        })?;
        let game_dir = services.paths.instances_dir().join(&profile.id);
        vantage_launch::install_benchmark_world(&worlds_dir, &game_dir, scene.id)
            .map_err(UiError::from)?;
    }
    let snapshot =
        capture_profile_snapshot(services, &profile, &format!("Before benchmark: {label}"))?;
    let era = ease_era(&profile.mc_version);
    let pending = PendingBenchmark {
        profile_id: profile.id.clone(),
        label,
        scene_id: scene.map(|scene| scene.id.to_owned()),
        scene_name: scene.map(|scene| scene.name.to_owned()),
        snapshot_id: Some(snapshot.id),
        mc_version: profile.mc_version.clone(),
        loader: profile.loader,
        renderer: profile.renderer,
        java_major: profile_java_major(profile.loader, &profile.mc_version, era),
        mod_count: summary_from(&profile).mod_count,
    };
    if let Ok(mut guard) = PENDING_BENCHMARK.lock() {
        *guard = Some(pending);
    }
    let result = launch_profile(profile_id).await;
    if result.is_err() {
        clear_pending_benchmark_for(&profile.id);
    }
    result
}

fn clear_pending_benchmark_for(profile_id: &str) {
    if let Ok(mut guard) = PENDING_BENCHMARK.lock()
        && guard
            .as_ref()
            .is_some_and(|pending| pending.profile_id == profile_id)
    {
        *guard = None;
    }
}

fn update_pending_benchmark_context(
    profile: &vantage_store::StoredProfile,
    renderer: RendererPreference,
    mod_count: u32,
) {
    if let Ok(mut guard) = PENDING_BENCHMARK.lock()
        && let Some(pending) = guard.as_mut()
        && pending.profile_id == profile.id
    {
        pending.renderer = renderer;
        pending.mod_count = mod_count;
        pending.mc_version.clone_from(&profile.mc_version);
        pending.loader = profile.loader;
        pending.java_major = profile_java_major(
            profile.loader,
            &profile.mc_version,
            ease_era(&profile.mc_version),
        );
    }
}

/// Resolves an active stored account into launch arguments (refreshing MSA tokens when needed).
async fn account_for_launch(
    account: &vantage_store::StoredAccount,
) -> Result<vantage_launch::Account, UiError> {
    let (access_token, user_type) = if account.kind == "microsoft" {
        match vantage_auth::minecraft_access_token(&account.uuid).await {
            Ok(token) => (token, "msa".to_owned()),
            Err(err) => return Err(UiError::from(err)),
        }
    } else {
        ("0".to_owned(), "legacy".to_owned())
    };
    Ok(vantage_launch::Account {
        name: account.name.clone(),
        uuid: account.uuid.clone(),
        access_token,
        user_type,
    })
}

async fn ensure_ready_made_performance(
    services: &Services,
    profile: &mut vantage_store::StoredProfile,
    mods_dir: &std::path::Path,
) -> Result<(), UiError> {
    if profile.id != vantage_store::READY_MADE_SMP_ID
        || !vantage_mods::performance_vulkan_supported(&profile.mc_version, profile.loader)
    {
        return Ok(());
    }
    let current = vantage_mods::preset_status(mods_dir).ok().flatten();
    let needs_install = !current.as_ref().is_some_and(|status| {
        status.active
            && status.preset == "performance-vulkan"
            && !vantage_mods::performance_vulkan_needs_refresh(status)
    });
    if needs_install {
        let _ = capture_profile_snapshot(services, profile, "Before Polydium preset");
        let config_mod = config_mod_path();
        vantage_mods::ensure_performance_vulkan(
            &services.downloader,
            mods_dir,
            &profile.mc_version,
            config_mod.as_deref(),
        )
        .await
        .map_err(UiError::from)?;
        install_preset_configs(&services.paths.instances_dir().join(&profile.id));
    }
    if needs_install || profile.renderer != RendererPreference::Opengl {
        services
            .store
            .set_renderer(&profile.id, RendererPreference::Opengl)
            .map_err(|err| HostError::Storage(err.to_string()))?;
        profile.renderer = RendererPreference::Opengl;
    }
    Ok(())
}

#[allow(clippy::too_many_lines)]
async fn launch_inner(profile_id: String) -> Result<ProfileSummary, UiError> {
    let services = services()?;
    let app = app_handle()?;
    let mut profile = services
        .store
        .profile(&profile_id)
        .map_err(|err| HostError::Storage(err.to_string()))?;

    let mods_dir = mods_dir_for(services, &profile);
    ensure_ready_made_performance(services, &mut profile, &mods_dir).await?;
    if profile.renderer == RendererPreference::Auto
        && vantage_mods::preset_status(&mods_dir)
            .ok()
            .flatten()
            .is_some_and(|preset| vantage_mods::preset_manages_rendering(&preset.preset))
    {
        let _ = services
            .store
            .set_renderer(&profile.id, RendererPreference::Opengl);
        profile.renderer = RendererPreference::Opengl;
    }

    if !matches!(
        profile.loader,
        LoaderKind::Vanilla
            | LoaderKind::VantageCore
            | LoaderKind::Fabric
            | LoaderKind::Ornithe
            | LoaderKind::Forge
            | LoaderKind::NeoForge
    ) {
        return Err(HostError::LoaderNotInstalled(format!("{:?}", profile.loader)).into());
    }

    let account = services
        .store
        .active_account()
        .map_err(|err| HostError::Storage(err.to_string()))?
        .unwrap_or_else(|| vantage_store::StoredAccount {
            uuid: "00000000-0000-0000-0000-000000000001".to_owned(),
            name: "Player".to_owned(),
            kind: "offline".to_owned(),
            active: true,
            skin_hue: 212,
        });

    let launch_account = account_for_launch(&account).await?;

    let rules = load_auto_profile_rules(services);
    if let Some(rule) = evaluate_launch_rule(&rules, &profile.mc_version, profile.loader)
        && let Ok(Some(event)) = apply_auto_profile_preset(services, &rule, None)
    {
        let _ = app.emit("hud://auto-profile", event);
    }

    let progress_app = app.clone();
    // Agent ASM is relocated into dev.vantage.agent.asm, so it can load beside
    // Fabric/Forge/NeoForge/Ornithe loaders and supplies stats + the HUD bridge.
    let stats_agent = stats_agent_path();
    let config_mod = config_mod_path();
    let hud_lib = stats_agent.is_some().then(hud_lib_path).flatten();
    sync_hud_layout_file(services, &hud_layout());
    let hud_layout_path = services.paths.root().join("hud-layout.json");
    let hud_nonce = vantage_ipc::generate_nonce();
    if let Ok(mut guard) = HUD_NONCE.lock() {
        *guard = Some(hud_nonce.clone());
    }
    let benchmark_active = PENDING_BENCHMARK.lock().is_ok_and(|guard| {
        guard
            .as_ref()
            .is_some_and(|pending| pending.profile_id == profile.id)
    });
    let (benchmark_camera, quick_play_world) = PENDING_BENCHMARK
        .lock()
        .ok()
        .and_then(|guard| {
            guard
                .as_ref()
                .filter(|pending| pending.profile_id == profile.id)
                .map(|pending| {
                    (
                        pending.scene_id.clone(),
                        pending
                            .scene_id
                            .as_ref()
                            .map(|_| vantage_launch::BENCHMARK_WORLD_FOLDER),
                    )
                })
        })
        .unwrap_or((None, None));
    let prepared = vantage_launch::prepare(
        &services.downloader,
        &services.paths,
        &vantage_launch::LaunchRequest {
            instance_id: &profile.id,
            version_id: &profile.mc_version,
            ram_gb: profile.ram_gb,
            loader: profile.loader,
            renderer: profile.renderer,
            account: &launch_account,
            launcher_version: env!("CARGO_PKG_VERSION"),
            stats_agent: stats_agent.as_deref(),
            config_mod: config_mod.as_deref(),
            hud_lib: hud_lib.as_deref(),
            hud_layout: Some(hud_layout_path.as_path()),
            hud_nonce: Some(hud_nonce.as_str()),
            quick_play_world,
            benchmark: benchmark_active,
            benchmark_camera: benchmark_camera.as_deref(),
        },
        &move |progress: vantage_launch::Progress| {
            let _ = progress_app.emit(
                "download://progress",
                DownloadProgress {
                    phase: progress.phase.to_owned(),
                    done: progress.done,
                    total: progress.total,
                    label: progress.label,
                },
            );
        },
    )
    .await
    .map_err(UiError::from)?;

    if vantage_mods::preset_status(&mods_dir)
        .ok()
        .flatten()
        .is_some_and(|status| status.active && status.preset == "performance-vulkan")
    {
        let game_dir = services.paths.instances_dir().join(&profile.id);
        let _ = vantage_mods::cleanup_legacy_oneconfig(&game_dir);
        install_preset_configs(&game_dir);
    }

    update_pending_benchmark_context(
        &profile,
        prepared.renderer.renderer,
        summary_from(&profile).mod_count,
    );
    spawn_game(&app, &profile, prepared)?;
    let _ = services.store.touch_profile(&profile.id, "just now");
    Ok(summary_from(&profile))
}

/// Reads the agent's JSON summary after a graceful exit and stores it locally.
fn record_session_stats(services: &Services, profile_id: &str, exit_code: i32) {
    let path = services
        .paths
        .instances_dir()
        .join(profile_id)
        .join(".vantage")
        .join("session.json");
    let temp = path.with_extension("json.tmp");
    let bytes = std::fs::read(&path).or_else(|_| std::fs::read(&temp));
    let Ok(bytes) = bytes else {
        return;
    };
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(&temp);
    let Ok(stats) = serde_json::from_slice::<AgentStats>(&bytes) else {
        return;
    };
    if stats.frames < 2
        || !stats.seconds.is_finite()
        || stats.seconds < 1.0
        || !stats.avg_fps.is_finite()
        || !stats.p1_low_fps.is_finite()
        || !stats.peak_fps.is_finite()
    {
        return;
    }
    let finished_at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX)
        });
    let _ = services
        .store
        .insert_session_stats(&vantage_store::SessionStats {
            profile_id: profile_id.to_owned(),
            finished_at,
            seconds: stats.seconds,
            frames: stats.frames,
            avg_fps: stats.avg_fps,
            p1_low_fps: stats.p1_low_fps,
            peak_fps: stats.peak_fps,
            exit_code,
        });
    let pending = PENDING_BENCHMARK.lock().ok().and_then(|mut guard| {
        if guard
            .as_ref()
            .is_some_and(|pending| pending.profile_id == profile_id)
        {
            guard.take()
        } else {
            None
        }
    });
    if let Some(pending) = pending
        && stats.benchmark_complete != Some(false)
    {
        record_benchmark_run(services, &pending, &stats, finished_at, exit_code);
    }
    for server in &stats.servers {
        let Some(host) = sanitize_server_host(&server.host) else {
            continue;
        };
        let _ =
            services
                .store
                .insert_server_playtime(profile_id, finished_at, &host, server.seconds);
    }
}

fn record_benchmark_run(
    services: &Services,
    pending: &PendingBenchmark,
    stats: &AgentStats,
    finished_at: i64,
    exit_code: i32,
) {
    let run = vantage_store::BenchmarkRun {
        id: 0,
        profile_id: pending.profile_id.clone(),
        label: pending.label.clone(),
        scene_id: pending.scene_id.clone(),
        scene_name: pending.scene_name.clone(),
        finished_at,
        mc_version: pending.mc_version.clone(),
        loader: pending.loader,
        renderer: pending.renderer,
        java_major: pending.java_major,
        mod_count: pending.mod_count,
        snapshot_id: pending.snapshot_id.map(i64::from),
        seconds: stats.seconds,
        frames: stats.frames,
        avg_fps: stats.avg_fps,
        p1_low_fps: stats.p1_low_fps,
        peak_fps: stats.peak_fps,
        p95_frame_ms: stats.p95_frame_ms,
        p99_frame_ms: stats.p99_frame_ms,
        slow_frame_pct: stats.slow_frame_pct,
        exit_code,
    };
    let _ = services.store.insert_benchmark_run(&run);
}

fn sanitize_server_host(host: &str) -> Option<String> {
    let trimmed = host.trim();
    if trimmed.is_empty()
        || trimmed.len() > 253
        || trimmed
            .chars()
            .any(|ch| ch.is_whitespace() || ch.is_control())
    {
        return None;
    }
    Some(trimmed.to_ascii_lowercase())
}

#[allow(clippy::too_many_lines)]
fn spawn_game(
    app: &tauri::AppHandle,
    profile: &vantage_store::StoredProfile,
    prepared: vantage_launch::PreparedLaunch,
) -> Result<(), UiError> {
    gpu_pref::ensure_high_performance(&prepared.spec.java);
    let mut command = Command::new(&prepared.spec.java);
    command
        .args(&prepared.spec.args)
        .current_dir(&prepared.spec.cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // OpenAL Soft honours ALSOFT_DRIVERS. A stale `null` value from the
    // environment makes Minecraft log "OpenAL initialized on device No Output"
    // and start completely silent, so never pass that value to the game.
    if std::env::var("ALSOFT_DRIVERS").is_ok_and(|value| value.trim().eq_ignore_ascii_case("null"))
    {
        command.env_remove("ALSOFT_DRIVERS");
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: never flash a java console next to the launcher.
        command.creation_flags(0x0800_0000);
    }

    let mut child = command
        .spawn()
        .map_err(|source| HostError::Spawn(source.to_string()))?;

    if let Ok(mut guard) = game_log().lock() {
        guard.clear();
    }

    let renderer_line = format!("[Vantage] Renderer: {}", prepared.renderer.detail);
    if let Ok(mut guard) = game_log().lock() {
        guard.push(GameLogLine {
            level: "vantage".to_owned(),
            line: renderer_line.clone(),
        });
    }
    let _ = app.emit(
        "game://log",
        GameLogLine {
            level: "vantage".to_owned(),
            line: renderer_line,
        },
    );

    let log = Arc::new(Mutex::new(String::new()));
    let mut readers = Vec::new();
    if let Some(stdout) = child.stdout.take() {
        readers.push(spawn_log_reader(
            stdout,
            app.clone(),
            Arc::clone(&log),
            true,
        ));
    }
    if let Some(stderr) = child.stderr.take() {
        readers.push(spawn_log_reader(
            stderr,
            app.clone(),
            Arc::clone(&log),
            false,
        ));
    }

    let _ = app.emit(
        "game://state",
        GameStateEvent {
            state: "running".to_owned(),
            profile_id: profile.id.clone(),
            code: 0,
            message: format!("Minecraft {} is running", profile.mc_version),
        },
    );

    let wait_app = app.clone();
    let wait_profile = profile.id.clone();
    thread::spawn(move || {
        let status = child.wait();
        for reader in readers {
            let _ = reader.join();
        }
        let code = status.ok().and_then(|status| status.code()).unwrap_or(-1);
        let text = log.lock().map(|guard| guard.clone()).unwrap_or_default();
        let signature = vantage_diagnostics::detect(&text).map(signature_dto);
        let message = if code == 0 {
            "Minecraft closed".to_owned()
        } else if signature.is_some() {
            "Crash detected — see Crash Doctor".to_owned()
        } else {
            format!("Minecraft exited with code {code}")
        };
        // Persist the agent summary before notifying the UI so the Stats
        // screen reload triggered by `exited` already includes this session.
        if let Some(services) = SERVICES.get() {
            record_session_stats(services, &wait_profile, code);
            clear_pending_benchmark_for(&wait_profile);
            let _ = services.store.touch_profile(&wait_profile, "just now");
        }
        RUNNING.store(false, Ordering::SeqCst);
        if let Ok(mut guard) = HUD_NONCE.lock() {
            *guard = None;
        }
        if let Ok(mut guard) = HUD_SYNC_STATUS.lock() {
            *guard = Some(offline_hud_status());
        }
        let _ = wait_app.emit(
            "game://state",
            GameStateEvent {
                state: "exited".to_owned(),
                profile_id: wait_profile.clone(),
                code,
                message,
            },
        );
        let _ = wait_app.emit(
            "game://diagnosis",
            GameDiagnosisEvent {
                profile_id: wait_profile.clone(),
                exit_code: code,
                signature,
            },
        );
    });

    Ok(())
}

fn spawn_log_reader<R: Read + Send + 'static>(
    reader: R,
    app: tauri::AppHandle,
    log: Arc<Mutex<String>>,
    watch_server: bool,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        for raw_line in BufReader::new(reader).lines().map_while(Result::ok) {
            if watch_server && let Some(host) = parse_connecting_host(&raw_line) {
                handle_server_auto_profile(&app, &host);
            }
            // Scrub credentials, usernames and home paths before the line enters
            // in-memory logs, Crash Doctor input or the UI event stream.
            let line = vantage_core::redact(&raw_line);
            if let Ok(mut guard) = log.lock() {
                guard.push_str(&line);
                guard.push('\n');
            }
            let level = classify_log_line(&line).to_owned();
            if let Ok(mut guard) = game_log().lock() {
                if guard.len() >= 2000 {
                    guard.remove(0);
                }
                guard.push(GameLogLine {
                    level: level.clone(),
                    line: line.clone(),
                });
            }
            let _ = app.emit("game://log", GameLogLine { level, line });
        }
    })
}

fn classify_log_line(line: &str) -> &'static str {
    if line.starts_with("[Vantage]") {
        return "vantage";
    }
    let lower = line.to_ascii_lowercase();
    // 1.8.9–1.12.2 try to start the removed Twitch integration at launch and log
    // this at ERROR level; it is harmless, so show it as plain info.
    if lower.contains("couldn't initialize twitch stream") {
        return "info";
    }
    // Fabric Loader error reports print suggested fixes; surface them with their
    // own neutral-positive level instead of letting them read as plain errors.
    if lower.contains("potential solution") || lower.contains("may resolve your problem") {
        return "fix";
    }
    let suggestion = lower.trim_start_matches(|c: char| {
        c.is_whitespace()
            || matches!(
                c,
                '-' | '•' | '|' | '\u{2502}' | '\u{251c}' | '\u{2514}' | '\u{2510}'
            )
    });
    if ["install ", "remove ", "disable ", "update ", "replace "]
        .iter()
        .any(|prefix| suggestion.starts_with(prefix))
    {
        return "fix";
    }
    if lower.contains("error") || lower.contains("exception") || lower.contains("severe") {
        "error"
    } else if lower.contains("warn") {
        "warn"
    } else {
        "info"
    }
}

// ---------------------------------------------------------------------------
// Specta registry + Tauri bootstrap
// ---------------------------------------------------------------------------

/// Builds the single source of truth for typed IPC.
///
/// Every command and event must be registered here; `pnpm bindings:gen`
/// regenerates `src/lib/bindings.generated.ts` from this list.
#[must_use]
pub fn specta_builder() -> tauri_specta::Builder<tauri::Wry> {
    tauri_specta::Builder::<tauri::Wry>::new()
        .commands(tauri_specta::collect_commands![
            app_info,
            app_settings,
            set_reduce_motion,
            list_accounts,
            account_skin,
            account_textures,
            upload_account_skin,
            reset_account_skin,
            set_account_cape,
            start_microsoft_login,
            poll_microsoft_login,
            create_offline_account,
            select_account,
            list_profiles,
            list_versions,
            refresh_versions,
            install_version,
            recent_logs,
            create_snapshot,
            list_snapshots,
            restore_snapshot,
            set_profile_ram,
            set_profile_renderer,
            apply_crash_fix,
            last_session_stats,
            playtime_stats,
            benchmark_state,
            launch_benchmark,
            scan_local_worlds,
            renderer_status,
            performance_preset_status,
            install_performance_preset,
            install_performance_vulkan_preset,
            remove_performance_preset,
            create_ornithe_profile,
            install_argentum_preset,
            apply_189_performance,
            export_bundle,
            import_bundle,
            create_profile,
            delete_profile,
            uninstall_profile,
            list_mods,
            set_mod_enabled,
            open_snapshots_folder,
            verify_java,
            preflight,
            preflight_draft,
            resolve_mod_dependencies,
            crash_signatures,
            analyze_log,
            redact_log,
            hud_sync_status,
            hud_layout,
            sync_hud_layout,
            auto_profiles,
            save_auto_profiles,
            apply_hud_preset,
            launch_profile,
        ])
        .events(tauri_specta::collect_events![
            DownloadProgress,
            GameLogLine,
            GameStateEvent,
            GameDiagnosisEvent,
            AutoProfileEvent
        ])
        .error_handling(tauri_specta::ErrorHandlingMode::Throw)
}

/// Writes the TypeScript bindings. Used by `cargo xtask bindings`.
///
/// # Errors
///
/// Returns the language exporter's error string when the target path cannot be
/// written or the registered types are invalid.
pub fn export_bindings(path: &str) -> Result<(), String> {
    specta_builder()
        .export(specta_typescript::Typescript::default(), path)
        .map_err(|err| err.to_string())
}

pub fn run() {
    if !rtss::guard_before_webview() {
        return;
    }

    let builder = specta_builder();

    tauri::Builder::default()
        .invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app)?;
            let _ = APP.set(app.handle().clone());

            let paths = vantage_launch::Paths::new(vantage_launch::Paths::default_root());
            let store = vantage_store::Store::open_default()?;
            let snapshots = vantage_snapshots::SnapshotStore::open_default()?;
            let downloader = vantage_downloader::Downloader::new(paths.cache_dir())?;
            let _ = SERVICES.set(Services {
                store,
                snapshots,
                paths,
                downloader,
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .unwrap_or_else(|err| {
            eprintln!("fatal: failed to start Vantage Client: {err}");
            std::process::exit(1);
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "run explicitly via `cargo xtask bindings`"]
    fn export_ts_bindings() {
        if let Err(err) = export_bindings("../src/lib/bindings.generated.ts") {
            panic!("failed to export TypeScript bindings: {err}");
        }
    }

    #[test]
    fn twitch_init_line_is_classified_as_info() {
        assert_eq!(
            classify_log_line(
                "[15:05:05] [Client thread/ERROR]: Couldn't initialize twitch stream"
            ),
            "info"
        );
        assert_eq!(
            classify_log_line("[15:05:05] [Client thread/ERROR]: Real failure"),
            "error"
        );
    }

    #[test]
    fn fabric_solution_lines_are_classified_as_fix() {
        assert_eq!(
            classify_log_line(
                "A potential solution has been determined, this may resolve your problem:"
            ),
            "fix"
        );
        assert_eq!(
            classify_log_line(" - Install cloth-config version 16.0.0 or later."),
            "fix"
        );
        assert_eq!(
            classify_log_line("\t - Install cloth-config, version 16.0.0 or later."),
            "fix"
        );
        assert_eq!(
            classify_log_line("More details: Mod 'More Culling' requires cloth-config"),
            "info"
        );
    }

    fn test_profile_with(
        id: &str,
        mc_version: &str,
        loader: LoaderKind,
        ram_gb: u32,
    ) -> vantage_store::StoredProfile {
        let mut profile = test_profile(id, ram_gb);
        profile.mc_version = mc_version.to_owned();
        profile.loader = loader;
        profile
    }

    #[test]
    fn manifest_cache_round_trips_locally() {
        let root =
            std::env::temp_dir().join(format!("vantage-manifest-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let services = test_services(&root);
        let manifest = vantage_versions::VersionManifest {
            versions: vec![vantage_versions::ManifestVersion {
                id: "1.8.9".to_owned(),
                kind: "release".to_owned(),
                url: "https://example.invalid/1.8.9.json".to_owned(),
                released: "2015-12-03T10:00:00+00:00".to_owned(),
            }],
        };
        ok_or_panic(write_cached_manifest(&services, &manifest));
        let cached = read_cached_manifest(&services)
            .unwrap_or_else(|| panic!("cached manifest should parse"));
        assert_eq!(cached.versions.len(), 1);
        assert_eq!(cached.versions[0].id, "1.8.9");
        let rows = version_rows_from_manifest(&services, &cached);
        assert!(
            rows.iter()
                .any(|row| row.id == "1.8.9" && row.released == "2015-12-03")
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn preflight_matches_era_rules() {
        let legacy = preflight_for(
            &test_profile_with("p", "1.8.9", LoaderKind::VantageCore, 2),
            None,
            0,
        );
        assert_eq!(legacy.java_major, 8);
        assert!(legacy.can_launch);

        let legacy_forge = preflight_for(
            &test_profile_with("p", "1.12.2", LoaderKind::Forge, 4),
            None,
            0,
        );
        assert_eq!(legacy_forge.java_major, 8);
        assert!(legacy_forge.can_launch);
        let legacy_forge_loader = legacy_forge
            .checks
            .iter()
            .find(|check| check.id == "loader")
            .unwrap_or_else(|| panic!("loader check"));
        assert_eq!(legacy_forge_loader.state, CheckState::Ok);

        let ornithe = preflight_for(
            &test_profile_with("p", "1.8.9", LoaderKind::Ornithe, 2),
            None,
            0,
        );
        assert_eq!(ornithe.java_major, 25);

        let modern = preflight_for(
            &test_profile_with("p", "1.21.4", LoaderKind::Fabric, 6),
            None,
            0,
        );
        assert_eq!(modern.java_major, 21);

        let modern_25 = preflight_for(
            &test_profile_with("p", "1.21.11", LoaderKind::Fabric, 6),
            None,
            0,
        );
        assert_eq!(modern_25.java_major, 25);
        assert_eq!(modern_25.runtime, "Temurin 25");

        let no_ram = preflight_for(
            &test_profile_with("p", "1.21.4", LoaderKind::Fabric, 0),
            None,
            0,
        );
        assert!(!no_ram.can_launch);

        let quilt = preflight_for(
            &test_profile_with("p", "1.21.4", LoaderKind::Quilt, 4),
            None,
            0,
        );
        assert!(!quilt.can_launch);
    }

    #[test]
    fn preflight_surfaces_mod_metadata_issues() {
        let scan = vantage_mods::ModScan {
            mods: Vec::new(),
            issues: vec![vantage_mods::ModIssue {
                kind: vantage_mods::ModIssueKind::MissingDependency,
                dependent: "sodium-extra.jar".to_owned(),
                other: "cloth-config".to_owned(),
                requirement: None,
                message: "Sodium Extra (sodium-extra) requires cloth-config (not installed)"
                    .to_owned(),
            }],
        };
        let (state, detail) = preflight_mod_check(
            LoaderKind::Fabric,
            1,
            &["sodium-extra.jar".to_owned()],
            Some(&scan),
        );
        assert_eq!(state, CheckState::Error);
        assert!(detail.contains("Sodium Extra"));
        assert!(detail.contains("cloth-config"));
    }

    #[test]
    fn preflight_flags_mod_conflicts() {
        let root =
            std::env::temp_dir().join(format!("vantage-preflight-mods-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        ok_or_panic(std::fs::create_dir_all(&root));
        ok_or_panic(std::fs::write(root.join("sodium-fabric-0.6.13.jar"), b"a"));
        ok_or_panic(std::fs::write(root.join("sodium-fabric-0.5.11.jar"), b"b"));
        ok_or_panic(std::fs::write(root.join("optifine-1.8.9.jar"), b"c"));
        ok_or_panic(std::fs::write(root.join("VulkanMod_1.21.4.jar"), b"d"));
        ok_or_panic(std::fs::write(root.join("polydium-1.4.43.jar"), b"e"));
        let profile = test_profile_with("p", "1.21.4", LoaderKind::Fabric, 4);
        let report = preflight_for(&profile, Some(&root), 5);
        let mods = report
            .checks
            .iter()
            .find(|check| check.id == "mods")
            .unwrap_or_else(|| panic!("mods check"));
        assert_eq!(mods.state, CheckState::Error);
        assert!(mods.detail.contains("Sodium"));
        assert!(mods.detail.contains("OptiFine"));
        assert!(mods.detail.contains("VulkanMod conflicts with Polydium"));
        assert!(!report.can_launch);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn share_codes_round_trip() {
        assert!(vantage_bundles::is_valid_share_code("vnt 84k2"));
        assert_eq!(
            vantage_bundles::normalize_share_code("vnt-84k2"),
            "VNT-84K2"
        );
        assert!(!vantage_bundles::is_valid_share_code("hi"));
    }

    #[test]
    fn crash_doctor_detects_heap_oom() {
        let found = analyze_log("java.lang.OutOfMemoryError: Java heap space".to_owned());
        assert_eq!(found.map(|s| s.id), Some("oom-heap".to_owned()));
    }

    #[test]
    fn crash_doctor_ram_repair_steps_up_but_caps() {
        assert_eq!(next_ram_gb(2), Some(6));
        assert_eq!(next_ram_gb(6), Some(8));
        assert_eq!(next_ram_gb(15), Some(16));
        assert_eq!(next_ram_gb(16), None);
    }

    #[test]
    fn crash_doctor_rejects_path_like_mod_names() {
        assert!(is_plain_file_name("sodium-fabric-0.6.13.jar"));
        assert!(!is_plain_file_name(".."));
        assert!(!is_plain_file_name("../escape.jar"));
        assert!(!is_plain_file_name("mods\\escape.jar"));
        assert!(!is_plain_file_name(""));
    }

    fn ok_or_panic<T, E: std::fmt::Debug>(result: Result<T, E>) -> T {
        result.unwrap_or_else(|err| panic!("{err:?}"))
    }

    fn test_services(root: &std::path::Path) -> Services {
        Services {
            store: ok_or_panic(vantage_store::Store::open(&root.join("vantage.db"))),
            snapshots: ok_or_panic(vantage_snapshots::SnapshotStore::open(
                &root.join("snapshots.db"),
            )),
            paths: vantage_launch::Paths::new(root.join("data")),
            downloader: ok_or_panic(vantage_downloader::Downloader::new(root.join("cache"))),
        }
    }

    fn test_profile(id: &str, ram_gb: u32) -> vantage_store::StoredProfile {
        vantage_store::StoredProfile {
            id: id.to_owned(),
            name: "Test profile".to_owned(),
            mc_version: "1.21.4".to_owned(),
            loader: LoaderKind::Fabric,
            ram_gb,
            hud_preset: "Clean".to_owned(),
            renderer: RendererPreference::Auto,
            last_played: "Never".to_owned(),
            last_played_at: 0,
            pinned: true,
        }
    }

    #[test]
    fn crash_fix_raises_ram_and_snapshots() {
        let root = std::env::temp_dir().join(format!("vantage-crash-ram-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let services = test_services(&root);
        ok_or_panic(services.store.insert_profile(&test_profile("p1", 3)));

        let result = ok_or_panic(apply_crash_fix_inner(&services, "p1", "oom-heap", None));
        assert_eq!(ok_or_panic(services.store.profile("p1")).ram_gb, 6);
        assert_eq!(ok_or_panic(services.snapshots.list("p1")).len(), 1);
        assert!(result.message.contains("6 GB"));
        assert!(apply_crash_fix_inner(&services, "p1", "class-version", None).is_err());

        drop(services);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn crash_fix_disables_a_mod_and_snapshots() {
        let root = std::env::temp_dir().join(format!("vantage-crash-mod-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let services = test_services(&root);
        ok_or_panic(services.store.insert_profile(&test_profile("p1", 4)));
        let instance = services.paths.instances_dir().join("p1");
        let mods = instance.join("mods");
        ok_or_panic(std::fs::create_dir_all(&mods));
        ok_or_panic(std::fs::write(mods.join("conflict.jar"), b"jar"));

        let result = ok_or_panic(apply_crash_fix_inner(
            &services,
            "p1",
            "mixin-conflict",
            Some("conflict.jar".to_owned()),
        ));
        assert!(!mods.join("conflict.jar").exists());
        assert!(instance.join("mods-disabled").join("conflict.jar").exists());
        assert_eq!(ok_or_panic(services.snapshots.list("p1")).len(), 1);
        assert!(result.message.contains("conflict.jar"));

        drop(services);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn crash_fix_switches_opengl_failure_to_vulkan_when_available() {
        let root =
            std::env::temp_dir().join(format!("vantage-crash-vulkan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let services = test_services(&root);
        ok_or_panic(services.store.insert_profile(&test_profile("p1", 4)));
        let result = apply_crash_fix_inner(&services, "p1", "opengl-unsupported", None);
        if vantage_mods::vulkan_supported("1.21.4", LoaderKind::Fabric)
            && vantage_mods::vulkan_runtime_available()
        {
            let result = ok_or_panic(result);
            assert_eq!(
                ok_or_panic(services.store.profile("p1")).renderer,
                RendererPreference::Vulkan
            );
            assert_eq!(ok_or_panic(services.snapshots.list("p1")).len(), 1);
            assert!(result.message.contains("Vulkan"));
            assert!(apply_crash_fix_inner(&services, "p1", "opengl-unsupported", None).is_err());
        } else {
            assert!(result.is_err());
        }
        drop(services);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn mod_toggle_moves_unmanaged_jars_only() {
        let root = std::env::temp_dir().join(format!("vantage-mod-toggle-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let services = test_services(&root);
        ok_or_panic(services.store.insert_profile(&test_profile("p1", 4)));
        let instance = services.paths.instances_dir().join("p1");
        let mods = instance.join("mods");
        ok_or_panic(std::fs::create_dir_all(&mods));
        ok_or_panic(std::fs::write(mods.join("custom.jar"), b"jar"));
        ok_or_panic(std::fs::write(mods.join("managed.jar"), b"jar"));
        ok_or_panic(vantage_mods::write_owned(
            &mods,
            Some("performance"),
            &[vantage_mods::PresetMod {
                slug: "managed".to_owned(),
                version: "1".to_owned(),
                filename: "managed.jar".to_owned(),
                sha1: "a".repeat(40),
            }],
        ));

        assert!(set_mod_enabled_inner(&services, "p1", "managed.jar", false).is_err());
        assert!(set_mod_enabled_inner(&services, "p1", "../custom.jar", false).is_err());
        ok_or_panic(set_mod_enabled_inner(&services, "p1", "custom.jar", false));
        assert!(!mods.join("custom.jar").exists());
        assert!(instance.join("mods-disabled").join("custom.jar").exists());
        assert!(set_mod_enabled_inner(&services, "p1", "custom.jar", false).is_err());
        ok_or_panic(set_mod_enabled_inner(&services, "p1", "custom.jar", true));
        assert!(mods.join("custom.jar").exists());
        assert!(!instance.join("mods-disabled").join("custom.jar").exists());

        drop(services);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn auto_profile_rules_match_servers_and_versions() {
        assert!(glob_match("*.hypixel.net", "mc.hypixel.net"));
        assert!(glob_match("*.hypixel.net", "MC.HYPIXEL.NET"));
        assert!(glob_match("play.example.net", "play.example.net"));
        assert!(!glob_match("*.hypixel.net", "hypixel.net"));
        assert!(version_le("1.8.9", "1.12.2"));
        assert!(version_le("1.12.2", "1.12.2"));
        assert!(!version_le("1.20.4", "1.12.2"));

        let mut rules = default_auto_profile_rules();
        let presets = hud_preset_names();
        ok_or_panic(validate_auto_profile_rules(&mut rules, &presets));
        assert_eq!(
            evaluate_launch_rule(&rules, "1.8.9", LoaderKind::VantageCore)
                .map(|rule| rule.preset_name),
            Some("Tech Grid".to_owned())
        );
        assert_eq!(
            evaluate_launch_rule(&rules, "1.21.4", LoaderKind::Fabric).map(|rule| rule.id),
            None
        );
        rules[2].enabled = true;
        assert_eq!(
            evaluate_launch_rule(&rules, "1.21.4", LoaderKind::Fabric).map(|rule| rule.preset_name),
            Some("Survival Focus".to_owned())
        );
        assert_eq!(
            evaluate_server_rule(&rules, "mc.hypixel.net").map(|rule| rule.preset_name),
            Some("Minimal PvP".to_owned())
        );
        assert_eq!(
            parse_connecting_host(
                "[12:00:00] [Render thread/INFO]: Connecting to MC.Hypixel.NET, 25565"
            ),
            Some("mc.hypixel.net".to_owned())
        );
        assert_eq!(
            parse_connecting_host("[12:00:00] [Render thread/INFO]: [CHAT] Connecting to x, 1"),
            None
        );
        let mut invalid = rules.clone();
        invalid[0].preset_name = "Missing preset".to_owned();
        assert!(validate_auto_profile_rules(&mut invalid, &presets).is_err());
    }

    #[test]
    fn auto_profile_apply_updates_layout_once() {
        let root =
            std::env::temp_dir().join(format!("vantage-auto-profile-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let services = test_services(&root);
        ok_or_panic(std::fs::create_dir_all(services.paths.root()));
        let rules = default_auto_profile_rules();
        let rule = rules
            .iter()
            .find(|rule| rule.preset_name == "Minimal PvP")
            .unwrap_or_else(|| panic!("minimal rule"));
        let event = ok_or_panic(apply_auto_profile_preset(
            &services,
            rule,
            Some("mc.hypixel.net"),
        ))
        .unwrap_or_else(|| panic!("first apply should change layout"));
        assert!(event.message.contains("mc.hypixel.net"));
        assert!(event.message.contains("Minimal PvP"));
        let encoded =
            ok_or_panic(services.store.hud_layout()).unwrap_or_else(|| panic!("persisted layout"));
        let layout: Vec<HudWidgetDto> =
            serde_json::from_str(&encoded).unwrap_or_else(|err| panic!("layout json: {err}"));
        assert!(
            layout
                .iter()
                .any(|widget| widget.id == "fps" && widget.enabled)
        );
        assert!(
            layout
                .iter()
                .any(|widget| widget.id == "keystrokes" && widget.enabled)
        );
        assert!(
            layout
                .iter()
                .any(|widget| widget.id == "cps" && widget.enabled)
        );
        assert!(
            ok_or_panic(apply_auto_profile_preset(
                &services,
                rule,
                Some("mc.hypixel.net")
            ))
            .is_none()
        );
        assert!(root.join("data").join("hud-layout.json").is_file());
        drop(services);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn records_agent_session_stats_only_once() {
        let root = std::env::temp_dir().join(format!("vantage-agent-stats-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let services = test_services(&root);
        let dir = services.paths.instances_dir().join("p1").join(".vantage");
        ok_or_panic(std::fs::create_dir_all(&dir));
        let record = dir.join("session.json");
        ok_or_panic(std::fs::write(
            &record,
            br#"{"frames":120000,"seconds":600.5,"avgFps":199.83,"p1LowFps":142.10,"peakFps":420,"servers":[{"host":"MC.Hypixel.NET","seconds":412.5},{"host":"bad host","seconds":30.0}]}"#,
        ));

        record_session_stats(&services, "p1", 0);
        assert!(!record.exists());
        let latest = ok_or_panic(services.store.latest_session_stats("p1"))
            .unwrap_or_else(|| panic!("session stats missing"));
        assert_eq!(latest.frames, 120_000);
        assert!((latest.avg_fps - 199.83).abs() < f64::EPSILON);
        assert_eq!(latest.exit_code, 0);
        let servers = ok_or_panic(services.store.server_playtime_summary());
        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].server_host, "mc.hypixel.net");
        assert!((servers[0].seconds - 412.5).abs() < f64::EPSILON);

        // A second exit without a fresh report must not duplicate the row.
        record_session_stats(&services, "p1", 0);
        assert_eq!(
            ok_or_panic(services.store.latest_session_stats("p1")).map(|stats| stats.frames),
            Some(120_000)
        );
        assert_eq!(
            ok_or_panic(services.store.server_playtime_summary())
                .first()
                .map(|server| server.session_count),
            Some(1)
        );
        assert_eq!(
            sanitize_server_host("  Example.COM "),
            Some("example.com".to_owned())
        );

        drop(services);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn benchmark_labels_and_recorded_runs_are_validated() {
        assert!(normalize_benchmark_label("  Sodium OpenGL  ").is_ok());
        assert_eq!(
            normalize_benchmark_label("  Sodium OpenGL  ").unwrap_or_default(),
            "Sodium OpenGL"
        );
        assert!(normalize_benchmark_label("").is_err());
        assert!(normalize_benchmark_label("line\nbreak").is_err());

        let root = std::env::temp_dir().join(format!("vantage-benchmark-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let services = test_services(&root);
        let pending = PendingBenchmark {
            profile_id: "smp-1214".to_owned(),
            label: "Polydium Vulkan".to_owned(),
            scene_id: Some("village".to_owned()),
            scene_name: Some("Plains Village".to_owned()),
            snapshot_id: Some(7),
            mc_version: "1.21.11".to_owned(),
            loader: LoaderKind::Fabric,
            renderer: RendererPreference::Opengl,
            java_major: 25,
            mod_count: 14,
        };
        let stats = AgentStats {
            frames: 21_600,
            seconds: 90.0,
            avg_fps: 240.0,
            p1_low_fps: 150.0,
            peak_fps: 380.0,
            p95_frame_ms: Some(9.4),
            p99_frame_ms: Some(12.8),
            slow_frame_pct: Some(0.7),
            benchmark_complete: Some(true),
            servers: Vec::new(),
        };
        record_benchmark_run(&services, &pending, &stats, 1_700_000_000, 0);
        let runs = ok_or_panic(services.store.list_benchmark_runs());
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].label, "Polydium Vulkan");
        assert_eq!(runs[0].scene_id.as_deref(), Some("village"));
        assert_eq!(runs[0].scene_name.as_deref(), Some("Plains Village"));
        assert_eq!(runs[0].snapshot_id, Some(7));
        assert_eq!(runs[0].loader, LoaderKind::Fabric);
        assert_eq!(runs[0].java_major, 25);
        assert_eq!(runs[0].mod_count, 14);
        assert_eq!(runs[0].p95_frame_ms, Some(9.4));
        assert_eq!(runs[0].p99_frame_ms, Some(12.8));
        assert_eq!(runs[0].slow_frame_pct, Some(0.7));
        let dto = benchmark_run_dto(runs[0].clone(), "Performance 1.21.11 Fabric");
        assert_eq!(dto.profile_name, "Performance 1.21.11 Fabric");
        assert_eq!(dto.snapshot_id, Some(7));

        drop(services);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn playtime_stats_aggregates_all_sessions_and_profiles() {
        let root =
            std::env::temp_dir().join(format!("vantage-playtime-stats-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let services = test_services(&root);
        let now = 1_700_000_100_i64;
        for (profile_id, finished_at, seconds) in [
            ("hypixel-189", now - 300, 600.0),
            ("hypixel-189", now - 900, 1200.0),
            ("smp-1214", now - 100, 3600.0),
        ] {
            ok_or_panic(
                services
                    .store
                    .insert_session_stats(&vantage_store::SessionStats {
                        profile_id: profile_id.to_owned(),
                        finished_at,
                        seconds,
                        frames: 120_000,
                        avg_fps: 180.0,
                        p1_low_fps: 90.0,
                        peak_fps: 400.0,
                        exit_code: 0,
                    }),
            );
        }
        for (profile_id, finished_at, host, seconds) in [
            ("hypixel-189", now - 300, "mc.hypixel.net", 300.0),
            ("hypixel-189", now - 900, "mc.hypixel.net", 200.0),
            ("smp-1214", now - 100, "play.example.net", 100.0),
        ] {
            ok_or_panic(services.store.insert_server_playtime(
                profile_id,
                finished_at,
                host,
                seconds,
            ));
        }
        let stats = ok_or_panic(playtime_stats_inner(&services, now));
        assert!((stats.total_seconds - 5400.0).abs() < f64::EPSILON);
        assert_eq!(stats.session_count, 3);
        assert_eq!(stats.profile_count, 2);
        assert!((stats.average_session_seconds - 1800.0).abs() < f64::EPSILON);
        assert!((stats.longest_session_seconds - 3600.0).abs() < f64::EPSILON);
        assert_eq!(stats.most_played_profile_id.as_deref(), Some("smp-1214"));
        assert!(
            stats
                .most_played_profile_name
                .as_deref()
                .is_some_and(|name| name.contains("Performance"))
        );
        assert_eq!(stats.profiles[0].profile_id, "smp-1214");
        assert_eq!(stats.profiles[0].mc_version, "1.21.11");
        assert_eq!(stats.recent_sessions[0].profile_id, "smp-1214");
        assert_eq!(stats.activity.len(), 30);
        assert_eq!(stats.first_session_at, Some(timestamp_u32(now - 900)));
        assert_eq!(stats.last_session_at, Some(timestamp_u32(now - 100)));
        assert!((stats.server_total_seconds - 600.0).abs() < f64::EPSILON);
        assert_eq!(stats.server_count, 2);
        assert_eq!(stats.servers[0].server_host, "mc.hypixel.net");
        assert_eq!(stats.servers[0].session_count, 2);
        assert!((stats.servers[0].seconds - 500.0).abs() < f64::EPSILON);
        assert_eq!(stats.servers[0].last_played_at, timestamp_u32(now - 300));

        drop(services);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn local_world_scan_uses_vantage_instances_and_official_saves() {
        let root = std::env::temp_dir().join(format!("vantage-world-scan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let services = test_services(&root);
        let account = ok_or_panic(services.store.list_accounts())
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("seeded account"));
        let instance_world_stats = services
            .paths
            .instances_dir()
            .join("hypixel-189")
            .join("saves")
            .join("Solo")
            .join("stats");
        ok_or_panic(std::fs::create_dir_all(&instance_world_stats));
        ok_or_panic(std::fs::write(
            instance_world_stats.join(format!("{}.json", account.uuid)),
            br#"{"stats":{"minecraft:custom":{"minecraft:play_time":4800}}}"#,
        ));
        let official_saves = root.join("official-saves");
        let official_stats = official_saves.join("Old World").join("stats");
        ok_or_panic(std::fs::create_dir_all(&official_stats));
        ok_or_panic(std::fs::write(
            official_stats.join(format!("{}.json", account.uuid)),
            br#"{"stat.playOneMinute":1200}"#,
        ));
        let scan = ok_or_panic(scan_local_worlds_inner(&services, Some(official_saves)));
        assert_eq!(scan.roots_scanned, 2);
        assert_eq!(scan.worlds_scanned, 2);
        assert_eq!(scan.stats_files_scanned, 2);
        assert!((scan.total_seconds - 300.0).abs() < f64::EPSILON);
        assert_eq!(scan.worlds[0].name, "Solo");
        assert!((scan.worlds[0].seconds - 240.0).abs() < f64::EPSILON);
        assert_eq!(scan.worlds[1].source, "Official launcher");

        drop(services);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn delete_profile_removes_instance_files_snapshots_and_stats() {
        let root =
            std::env::temp_dir().join(format!("vantage-delete-profile-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let services = test_services(&root);
        let profile = test_profile("p1", 4);
        ok_or_panic(services.store.insert_profile(&profile));
        let instance = services.paths.instances_dir().join("p1");
        ok_or_panic(std::fs::create_dir_all(instance.join("mods")));
        ok_or_panic(std::fs::write(instance.join("mods").join("a.jar"), b"JAR"));
        let payload = vantage_snapshots::SnapshotPayload {
            profile: serde_json::json!({ "id": "p1" }),
            hud: Some(serde_json::json!([])),
            instance: None,
        };
        ok_or_panic(services.snapshots.create_with_instance(
            "p1",
            "Manual snapshot",
            &payload,
            &instance,
        ));

        ok_or_panic(delete_profile_inner(&services, "p1"));
        assert!(services.store.profile("p1").is_err());
        assert!(!instance.exists());
        assert_eq!(ok_or_panic(services.snapshots.list("p1")).len(), 0);

        let remaining = ok_or_panic(services.store.list_profiles());
        assert_eq!(remaining.len(), 3);
        assert!(remaining.iter().all(|item| item.id != "p1"));
        assert!(delete_profile_inner(&services, &remaining[0].id).is_err());
        assert_eq!(ok_or_panic(services.store.list_profiles()).len(), 3);

        drop(services);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn ready_made_profile_cannot_be_deleted_but_can_be_uninstalled() {
        let root =
            std::env::temp_dir().join(format!("vantage-uninstall-profile-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let services = test_services(&root);
        let instance = services.paths.instances_dir().join("hypixel-189");
        ok_or_panic(std::fs::create_dir_all(instance.join("mods")));
        ok_or_panic(std::fs::write(instance.join("mods").join("a.jar"), b"JAR"));
        ok_or_panic(services.snapshots.create_with_instance(
            "hypixel-189",
            "Manual snapshot",
            &vantage_snapshots::SnapshotPayload {
                profile: serde_json::json!({ "id": "hypixel-189" }),
                hud: None,
                instance: None,
            },
            &instance,
        ));
        ok_or_panic(
            services
                .store
                .insert_session_stats(&vantage_store::SessionStats {
                    profile_id: "hypixel-189".to_owned(),
                    finished_at: 1_700_000_000,
                    seconds: 60.0,
                    frames: 1200,
                    avg_fps: 120.0,
                    p1_low_fps: 80.0,
                    peak_fps: 200.0,
                    exit_code: 0,
                }),
        );

        assert!(delete_profile_inner(&services, "hypixel-189").is_err());
        assert!(services.store.profile("hypixel-189").is_ok());
        assert!(instance.exists());

        ok_or_panic(uninstall_profile_inner(&services, "hypixel-189"));
        let kept = ok_or_panic(services.store.profile("hypixel-189"));
        assert_eq!(kept.last_played, "Never");
        assert!(!instance.exists());
        assert_eq!(ok_or_panic(services.snapshots.list("hypixel-189")).len(), 0);
        // Playtime history survives uninstall so the profile keeps its tracked total.
        assert_eq!(
            ok_or_panic(services.store.latest_session_stats("hypixel-189"))
                .map(|stats| stats.seconds),
            Some(60.0)
        );

        drop(services);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn snapshots_capture_instance_configs_and_mods() {
        let root =
            std::env::temp_dir().join(format!("vantage-snap-instance-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let services = test_services(&root);
        let profile = test_profile("p1", 4);
        ok_or_panic(services.store.insert_profile(&profile));
        let instance = services.paths.instances_dir().join("p1");
        ok_or_panic(std::fs::create_dir_all(instance.join("config")));
        ok_or_panic(std::fs::create_dir_all(instance.join("mods")));
        ok_or_panic(std::fs::write(instance.join("options.txt"), "fov:90\n"));
        ok_or_panic(std::fs::write(
            instance.join("config").join("sodium.json"),
            "{}",
        ));
        ok_or_panic(std::fs::write(
            instance.join("mods").join("a.jar"),
            b"jar-a",
        ));

        let summary = ok_or_panic(capture_profile_snapshot(&services, &profile, "Manual"));
        let payload = ok_or_panic(services.snapshots.payload(i64::from(summary.id)));
        let instance_snapshot = payload
            .instance
            .unwrap_or_else(|| panic!("instance payload"));
        assert_eq!(instance_snapshot.files.len(), 2);
        assert_eq!(instance_snapshot.mods.len(), 1);
        assert!(summary.size_bytes > 5);

        drop(services);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn redaction_strips_home_paths() {
        let home = std::env::var("USERPROFILE")
            .or_else(|_| std::env::var("HOME"))
            .unwrap_or_default();
        if home.len() >= 3 {
            let redacted = redact_log(format!("log at {home}\\logs\\latest.log"));
            assert!(!redacted.contains(&home));
        }
    }
}
