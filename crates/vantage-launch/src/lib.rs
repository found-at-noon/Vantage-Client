#![allow(clippy::missing_errors_doc, clippy::must_use_candidate)]

use std::path::{Path, PathBuf};

use serde::Deserialize;
use thiserror::Error;
use vantage_core::{LoaderKind, McEra, RendererPreference, UiError};
use vantage_downloader::Downloader;
use vantage_versions::{LaunchContext, LaunchSpec, VersionJson};

mod benchmark_world;
pub use benchmark_world::{
    BENCHMARK_SCENES, BENCHMARK_WORLD_FOLDER, BenchmarkScene, benchmark_scene,
    benchmark_world_supported, install_benchmark_world,
};

/// Fixed benchmark timing: warm-up before recording, then the measured window.
pub const BENCHMARK_WARMUP_SECONDS: u32 = 10;
pub const BENCHMARK_WINDOW_SECONDS: u32 = 90;

#[derive(Debug, Error)]
pub enum Error {
    #[error(transparent)]
    Versions(#[from] vantage_versions::Error),
    #[error(transparent)]
    Download(#[from] vantage_downloader::Error),
    #[error(transparent)]
    Java(#[from] vantage_java::Error),
    #[error(transparent)]
    Loaders(#[from] vantage_loaders::Error),
    #[error(transparent)]
    Mods(#[from] vantage_mods::Error),
    #[error("loader {0} is not supported yet")]
    UnsupportedLoader(String),
    #[error("stats agent is missing at {0}")]
    StatsAgent(String),
    #[error("HUD renderer library is missing at {0}")]
    HudLibrary(String),
    #[error("benchmark world error: {0}")]
    BenchmarkWorld(String),
    #[error("VulkanMod does not support Minecraft {0} on this loader")]
    VulkanUnsupported(String),
    #[error("no Vulkan loader was found on this system")]
    VulkanUnavailable,
    #[error("I/O error at {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("zip error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("invalid JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("version {0} has no asset index")]
    MissingAssets(String),
}

impl From<Error> for UiError {
    fn from(err: Error) -> Self {
        Self {
            code: "LAUNCH_ERROR".to_owned(),
            message: vantage_core::redact(&err.to_string()),
            remediation: Some("Open Console for details and retry the install.".to_owned()),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Paths {
    root: PathBuf,
}

impl Paths {
    #[must_use]
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    /// `%APPDATA%\Vantage` (or platform equivalent), shared with `vantage-store`.
    #[must_use]
    pub fn default_root() -> PathBuf {
        directories::BaseDirs::new().map_or_else(
            || PathBuf::from(".vantage"),
            |dirs| dirs.data_dir().join("Vantage"),
        )
    }

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    #[must_use]
    pub fn cache_dir(&self) -> PathBuf {
        self.root.join("cache").join("objects")
    }

    #[must_use]
    pub fn versions_dir(&self) -> PathBuf {
        self.root.join("versions")
    }

    #[must_use]
    pub fn libraries_dir(&self) -> PathBuf {
        self.root.join("libraries")
    }

    #[must_use]
    pub fn assets_dir(&self) -> PathBuf {
        self.root.join("assets")
    }

    #[must_use]
    pub fn objects_dir(&self) -> PathBuf {
        self.assets_dir().join("objects")
    }

    #[must_use]
    pub fn indexes_dir(&self) -> PathBuf {
        self.assets_dir().join("indexes")
    }

    #[must_use]
    pub fn java_dir(&self) -> PathBuf {
        self.root.join("java")
    }

    #[must_use]
    pub fn instances_dir(&self) -> PathBuf {
        self.root.join("instances")
    }

    #[must_use]
    pub fn version_jar(&self, version: &str) -> PathBuf {
        self.versions_dir()
            .join(version)
            .join(format!("{version}.jar"))
    }

    #[must_use]
    pub fn natives_dir(&self, version: &str) -> PathBuf {
        self.versions_dir().join(version).join("natives")
    }
}

#[derive(Debug, Clone)]
pub struct Progress {
    pub phase: &'static str,
    pub done: u32,
    pub total: u32,
    pub label: String,
}

pub struct InstalledVersion {
    pub version: VersionJson,
    pub files: u32,
}

#[derive(Debug, Clone)]
pub struct Account {
    pub name: String,
    pub uuid: String,
    pub access_token: String,
    pub user_type: String,
}

pub struct PreparedLaunch {
    pub spec: LaunchSpec,
    pub version: VersionJson,
    pub renderer: RendererChoice,
}

/// The renderer that will actually run after `Auto` resolution and mod setup.
#[derive(Debug, Clone)]
pub struct RendererChoice {
    pub renderer: RendererPreference,
    pub detail: String,
}

#[derive(Deserialize)]
struct AssetIndex {
    #[serde(default)]
    objects: std::collections::BTreeMap<String, AssetObject>,
}

#[derive(Deserialize)]
struct AssetObject {
    hash: String,
}

/// Resolves and downloads everything a Minecraft version needs to launch.
pub async fn install<P>(
    downloader: &Downloader,
    paths: &Paths,
    version_id: &str,
    on_progress: &P,
) -> Result<InstalledVersion, Error>
where
    P: Fn(Progress) + Sync,
{
    let manifest = vantage_versions::fetch_manifest(downloader).await?;
    let entry = vantage_versions::find_version(&manifest, version_id)?;
    let version = vantage_versions::fetch_version(downloader, &entry.url).await?;

    let client = version.client()?;
    let libraries = version.libraries();
    let os = vantage_versions::current_os();
    let artifact_count = libraries
        .iter()
        .map(|library| {
            let mut count = usize::from(library.downloads.artifact.is_some());
            if let Some(classifier) = library
                .natives
                .as_ref()
                .and_then(|natives| natives.get(os))
                .and_then(|key| {
                    library
                        .downloads
                        .classifiers
                        .as_ref()
                        .and_then(|classifiers| classifiers.get(key))
                })
            {
                let _ = classifier;
                count += 1;
            }
            count
        })
        .sum::<usize>()
        .max(1);
    let mut total = u32::try_from(1 + artifact_count + 1).unwrap_or(u32::MAX);
    let mut done: u32 = 0;
    let mut files: u32 = 0;

    on_progress(Progress {
        phase: "manifest",
        done,
        total,
        label: version_id.to_owned(),
    });

    downloader
        .fetch_sha1(&client.url, &client.sha1, &paths.version_jar(version_id))
        .await?;
    done += 1;
    files += 1;
    on_progress(Progress {
        phase: "client",
        done,
        total,
        label: format!("{version_id}.jar"),
    });

    for library in &libraries {
        if let Some(artifact) = &library.downloads.artifact {
            let dest = paths
                .libraries_dir()
                .join(vantage_versions::artifact_path(library, artifact));
            downloader
                .fetch_sha1(&artifact.url, &artifact.sha1, &dest)
                .await?;
            files += 1;
        }
        if let Some(classifier) = library
            .natives
            .as_ref()
            .and_then(|natives| natives.get(os))
            .and_then(|key| {
                library
                    .downloads
                    .classifiers
                    .as_ref()
                    .and_then(|classifiers| classifiers.get(key))
            })
        {
            let dest = paths
                .libraries_dir()
                .join(vantage_versions::artifact_path(library, classifier));
            downloader
                .fetch_sha1(&classifier.url, &classifier.sha1, &dest)
                .await?;
            files += 1;
        }
        done += 1;
        on_progress(Progress {
            phase: "libraries",
            done,
            total,
            label: library.name.clone(),
        });
    }

    let objects =
        download_assets(downloader, paths, &version, &mut done, total, on_progress).await?;
    total = total.saturating_add(objects);
    files += objects;

    on_progress(Progress {
        phase: "ready",
        done: total,
        total,
        label: format!("{version_id} installed"),
    });

    Ok(InstalledVersion { version, files })
}

async fn download_assets<P>(
    downloader: &Downloader,
    paths: &Paths,
    version: &VersionJson,
    done: &mut u32,
    base_total: u32,
    on_progress: &P,
) -> Result<u32, Error>
where
    P: Fn(Progress) + Sync,
{
    let Some(index_ref) = &version.asset_index else {
        return Ok(0);
    };

    let index_path = paths.indexes_dir().join(format!("{}.json", index_ref.id));
    downloader
        .fetch_sha1(&index_ref.url, &index_ref.sha1, &index_path)
        .await?;
    *done += 1;
    on_progress(Progress {
        phase: "assets",
        done: *done,
        total: base_total,
        label: format!("index {}", index_ref.id),
    });

    let raw = std::fs::read_to_string(&index_path).map_err(|source| Error::Io {
        path: index_path.display().to_string(),
        source,
    })?;
    let index: AssetIndex = serde_json::from_str(&raw)?;
    let total = base_total.saturating_add(u32::try_from(index.objects.len()).unwrap_or(0));

    let mut files = 0;
    for (name, object) in &index.objects {
        let shard = object.hash.get(0..2).unwrap_or("00");
        let dest = paths.objects_dir().join(shard).join(&object.hash);
        downloader
            .fetch_sha1(
                &format!(
                    "https://resources.download.minecraft.net/{shard}/{}",
                    object.hash
                ),
                &object.hash,
                &dest,
            )
            .await?;
        *done += 1;
        files += 1;
        on_progress(Progress {
            phase: "assets",
            done: *done,
            total,
            label: name.clone(),
        });
    }
    Ok(files)
}

async fn download_libraries<P>(
    downloader: &Downloader,
    paths: &Paths,
    version: &VersionJson,
    on_progress: &P,
) -> Result<(), Error>
where
    P: Fn(Progress) + Sync,
{
    let libraries = version.libraries();
    let total = u32::try_from(libraries.len()).unwrap_or(u32::MAX);
    for (index, library) in libraries.iter().enumerate() {
        if let Some(artifact) = library.resolved_artifact() {
            let dest = paths
                .libraries_dir()
                .join(vantage_versions::artifact_path(library, &artifact));
            downloader
                .fetch_sha1(&artifact.url, &artifact.sha1, &dest)
                .await?;
        } else if let Some((path, url)) = library.maven_artifact() {
            // Fabric's loader entry has no inline sha1; Maven publishes a sidecar.
            let checksum = downloader.bytes(&format!("{url}.sha1")).await?;
            let sha1 = String::from_utf8_lossy(&checksum).trim().to_owned();
            let dest = paths.libraries_dir().join(path);
            downloader.fetch_sha1(&url, &sha1, &dest).await?;
        }
        let done = u32::try_from(index + 1).unwrap_or(u32::MAX);
        on_progress(Progress {
            phase: "loader",
            done,
            total,
            label: library.name.clone(),
        });
    }
    Ok(())
}

pub struct LaunchRequest<'a> {
    pub instance_id: &'a str,
    pub version_id: &'a str,
    pub ram_gb: u32,
    pub loader: LoaderKind,
    pub renderer: RendererPreference,
    pub account: &'a Account,
    pub launcher_version: &'a str,
    /// Optional local FPS agent; when absent, no session stats are recorded.
    pub stats_agent: Option<&'a Path>,
    /// Local Vantage Config JAR used by the Polydium Vulkan preset.
    pub config_mod: Option<&'a Path>,
    /// Optional native HUD renderer library, layout JSON path and per-launch
    /// IPC authentication nonce.
    pub hud_lib: Option<&'a Path>,
    pub hud_layout: Option<&'a Path>,
    pub hud_nonce: Option<&'a str>,
    /// Optional official benchmark world folder for `--quickPlaySingleplayer`.
    pub quick_play_world: Option<&'a str>,
    /// Enables the agent's timed warm-up/recording/auto-exit benchmark mode.
    pub benchmark: bool,
    /// Official scene id for the agent's cinematic benchmark camera path.
    pub benchmark_camera: Option<&'a str>,
}

const JAVA_8_TUNING: &[&str] = &[
    "-XX:+UnlockExperimentalVMOptions",
    "-XX:+UseG1GC",
    "-XX:+ParallelRefProcEnabled",
    "-XX:MaxGCPauseMillis=50",
    "-XX:+ExplicitGCInvokesConcurrent",
    "-XX:G1NewSizePercent=30",
    "-XX:G1MaxNewSizePercent=40",
    "-XX:G1ReservePercent=20",
    "-XX:G1HeapWastePercent=5",
    "-XX:G1MixedGCCountTarget=4",
    "-XX:InitiatingHeapOccupancyPercent=15",
    "-XX:G1MixedGCLiveThresholdPercent=90",
    "-XX:G1RSetUpdatingPauseTimePercent=5",
    "-XX:SurvivorRatio=32",
    "-XX:MaxTenuringThreshold=1",
    "-XX:+PerfDisableSharedMem",
    "-XX:+AlwaysPreTouch",
    "-XX:+UseStringDeduplication",
    "-XX:ReservedCodeCacheSize=512M",
];

const JAVA_25_TUNING: &[&str] = &[
    "-XX:+UnlockExperimentalVMOptions",
    "-XX:+UseG1GC",
    "-XX:+ParallelRefProcEnabled",
    "-XX:MaxGCPauseMillis=50",
    "-XX:+ExplicitGCInvokesConcurrent",
    "-XX:+UseCompactObjectHeaders",
    "-XX:G1NewSizePercent=30",
    "-XX:G1MaxNewSizePercent=40",
    "-XX:G1ReservePercent=20",
    "-XX:G1HeapWastePercent=5",
    "-XX:G1MixedGCCountTarget=4",
    "-XX:InitiatingHeapOccupancyPercent=15",
    "-XX:G1MixedGCLiveThresholdPercent=90",
    "-XX:G1RSetUpdatingPauseTimePercent=5",
    "-XX:SurvivorRatio=32",
    "-XX:MaxTenuringThreshold=1",
    "-XX:+PerfDisableSharedMem",
    "-XX:+AlwaysPreTouch",
    "-XX:+UseStringDeduplication",
    "-XX:ReservedCodeCacheSize=512M",
    "--add-modules=jdk.incubator.vector",
];

fn initial_heap_mb(ram_gb: u32) -> u32 {
    ram_gb.max(1).saturating_mul(1024).clamp(512, 2048)
}

fn apply_java_tuning(args: &mut Vec<String>, major: u32, ram_gb: u32) {
    let flags = match major {
        8 => JAVA_8_TUNING,
        25.. => JAVA_25_TUNING,
        _ => return,
    };
    let mut tuned = Vec::with_capacity(flags.len() + 1 + args.len());
    if !args.iter().any(|arg| arg.starts_with("-Xms")) {
        tuned.push(format!("-Xms{}M", initial_heap_mb(ram_gb)));
    }
    for flag in flags {
        if !args.iter().any(|arg| arg == flag) {
            tuned.push((*flag).to_owned());
        }
    }
    tuned.append(args);
    *args = tuned;
}

/// Resolves the requested loader into a launchable version profile.
async fn resolve_loader_version<P>(
    downloader: &Downloader,
    paths: &Paths,
    parent: &VersionJson,
    version_id: &str,
    loader: LoaderKind,
    on_progress: &P,
) -> Result<VersionJson, Error>
where
    P: Fn(Progress) + Sync,
{
    let merged = match loader {
        LoaderKind::Fabric => {
            vantage_loaders::fabric_version(downloader, parent, version_id, None).await?
        }
        LoaderKind::Ornithe => {
            vantage_loaders::ornithe_version(downloader, parent, version_id, None).await?
        }
        LoaderKind::Forge | LoaderKind::NeoForge => {
            // Legacy Forge installers target Java 8; use the era-matched runner
            // instead of forcing Java 21 onto old installer toolchains.
            let era = vantage_versions::classify_era(version_id);
            let installer_major = match era {
                McEra::LegacyPvp => 8,
                McEra::Classic => 17,
                McEra::Modern | McEra::Snapshot => 21,
            };
            let installer_java =
                vantage_java::ensure(downloader, &paths.java_dir(), installer_major).await?;
            let installed = if matches!(loader, LoaderKind::NeoForge) {
                vantage_loaders::install_neoforge(
                    downloader,
                    paths.root(),
                    &paths.versions_dir(),
                    version_id,
                    &installer_java,
                )
                .await?
            } else {
                vantage_loaders::install_forge(
                    downloader,
                    paths.root(),
                    &paths.versions_dir(),
                    version_id,
                    &installer_java,
                )
                .await?
            };
            let profile = vantage_loaders::read_local_version(&paths.versions_dir(), &installed)?;
            vantage_versions::merge(parent, &profile)
        }
        LoaderKind::Vanilla | LoaderKind::VantageCore => return Ok(parent.clone()),
        LoaderKind::Quilt => {
            return Err(Error::UnsupportedLoader(format!("{loader:?}")));
        }
    };
    download_libraries(downloader, paths, &merged, on_progress).await?;
    Ok(merged)
}

/// Removes the Windows verbatim `\\?\` prefix that `std::path::absolute`
/// produces. The JVM rejects verbatim paths in `-javaagent:` arguments
/// ("Unexpected error (103) returned by `AddToSystemClassLoaderSearch`").
fn normalize_launch_path(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{rest}"));
    }
    if let Some(rest) = text.strip_prefix(r"\\?\") {
        return PathBuf::from(rest);
    }
    path
}

/// Resolves the optional HUD library and layout path to absolute paths.
fn resolve_hud_paths(
    request: &LaunchRequest<'_>,
) -> Result<(Option<PathBuf>, Option<PathBuf>), Error> {
    let lib = if let Some(lib) = request.hud_lib {
        if !lib.is_file() {
            return Err(Error::HudLibrary(lib.display().to_string()));
        }
        Some(std::path::absolute(lib).map_err(|source| Error::Io {
            path: lib.display().to_string(),
            source,
        })?)
    } else {
        None
    };
    let layout = request
        .hud_layout
        .map(std::path::absolute)
        .transpose()
        .map_err(|source| Error::Io {
            path: "hud layout".to_owned(),
            source,
        })?;
    Ok((lib, layout))
}

/// Whether the vanilla client jar must be appended to the launch classpath.
///
/// Legacy Forge (for example 1.12.2 or 1.8.9) launches through `LaunchWrapper`
/// and expects the parent vanilla jar on the classpath. Modern Forge profiles
/// ship a patched `:client` jar instead, and `NeoForge`'s bootstrap locates its
/// game jars through its own module path.
fn needs_vanilla_version_jar(loader: LoaderKind, version: &VersionJson) -> bool {
    match loader {
        LoaderKind::NeoForge => false,
        LoaderKind::Forge => !version.libraries.iter().any(|library| {
            let mut parts = library.name.split(':');
            let classifier = parts.nth(3);
            classifier == Some("client")
        }),
        _ => true,
    }
}

/// Ensures benchmark launches skip Minecraft's first-run narrator onboarding
/// and do not get artificially capped by `VSync`, the 120 FPS fresh-profile
/// default, AFK throttling or focus-loss pausing.
fn ensure_benchmark_options(game_dir: &Path) -> Result<(), Error> {
    const OVERRIDES: [(&str, &str); 5] = [
        ("onboardAccessibility", "false"),
        ("enableVsync", "false"),
        ("maxFps", "260"),
        ("inactivityFpsLimit", "\"minimized\""),
        ("pauseOnLostFocus", "false"),
    ];
    let path = game_dir.join("options.txt");
    let existing = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(source) if source.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(source) => {
            return Err(Error::Io {
                path: path.display().to_string(),
                source,
            });
        }
    };
    let eol = if existing.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut lines: Vec<String> = existing.lines().map(str::to_owned).collect();
    let mut seen = std::collections::BTreeSet::new();
    let mut changed = false;
    for line in &mut lines {
        if let Some((key, _)) = line.split_once(':') {
            let trimmed = key.trim();
            if let Some((_, value)) = OVERRIDES.iter().find(|(name, _)| *name == trimmed) {
                seen.insert(trimmed.to_owned());
                let target = format!("{trimmed}:{value}");
                if line.trim() != target {
                    *line = target;
                    changed = true;
                }
            }
        }
    }
    for (key, value) in OVERRIDES {
        if !seen.contains(key) {
            lines.push(format!("{key}:{value}"));
            changed = true;
        }
    }
    if !changed {
        return Ok(());
    }
    let had_trailing_newline = existing.is_empty() || existing.ends_with('\n');
    let mut output = lines.join(eol);
    if had_trailing_newline {
        output.push_str(eol);
    }
    std::fs::write(&path, output).map_err(|source| Error::Io {
        path: path.display().to_string(),
        source,
    })
}

/// Ensures the instance's stats directory exists and drops stale reports.
fn prepare_stats_file(game_dir: &Path, enabled: bool) -> Result<Option<PathBuf>, Error> {
    if !enabled {
        return Ok(None);
    }
    let file = game_dir.join(".vantage").join("session.json");
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).map_err(|source| Error::Io {
            path: parent.display().to_string(),
            source,
        })?;
    }
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_file(file.with_extension("json.tmp"));
    Ok(Some(file))
}

/// Downloads the version, provisions Java, extracts natives and builds argv.
#[allow(clippy::too_many_lines)]
pub async fn prepare<P>(
    downloader: &Downloader,
    paths: &Paths,
    request: &LaunchRequest<'_>,
    on_progress: &P,
) -> Result<PreparedLaunch, Error>
where
    P: Fn(Progress) + Sync,
{
    let installed = install(downloader, paths, request.version_id, on_progress).await?;
    let parent = installed.version;
    let version_id = request.version_id;

    let version = resolve_loader_version(
        downloader,
        paths,
        &parent,
        version_id,
        request.loader,
        on_progress,
    )
    .await?;
    let era = vantage_versions::classify_era(version_id);
    let preferred = u32::from(vantage_java::preferred_java_major(
        era,
        version_id,
        request.loader,
    ));
    let major = version
        .java_version
        .as_ref()
        .map_or(preferred, |java| java.major_version.max(preferred));

    on_progress(Progress {
        phase: "java",
        done: 0,
        total: 1,
        label: format!("Temurin {major}"),
    });
    let java = vantage_java::ensure(downloader, &paths.java_dir(), major).await?;

    let natives = paths.natives_dir(version_id);
    extract_natives(&version, &paths.libraries_dir(), &natives)?;

    let game_dir = paths.instances_dir().join(request.instance_id);
    std::fs::create_dir_all(&game_dir).map_err(|source| Error::Io {
        path: game_dir.display().to_string(),
        source,
    })?;
    if request.benchmark {
        ensure_benchmark_options(&game_dir)?;
    }
    std::fs::create_dir_all(paths.assets_dir()).map_err(|source| Error::Io {
        path: paths.assets_dir().display().to_string(),
        source,
    })?;

    let renderer = apply_renderer(
        downloader,
        &game_dir,
        version_id,
        request.loader,
        request.renderer,
        request.config_mod,
        on_progress,
    )
    .await?;

    let stats_agent = if let Some(agent) = request.stats_agent {
        if !agent.is_file() {
            return Err(Error::StatsAgent(agent.display().to_string()));
        }
        let absolute = std::path::absolute(agent).map_err(|source| Error::Io {
            path: agent.display().to_string(),
            source,
        })?;
        Some(normalize_launch_path(absolute))
    } else {
        None
    };
    let stats_file = prepare_stats_file(&game_dir, stats_agent.is_some())?;
    let (hud_lib, hud_layout) = resolve_hud_paths(request)?;

    let version_jar =
        needs_vanilla_version_jar(request.loader, &version).then(|| paths.version_jar(version_id));
    let ctx = LaunchContext {
        java: &java,
        game_dir: &game_dir,
        libraries_dir: &paths.libraries_dir(),
        assets_dir: &paths.assets_dir(),
        natives_dir: &natives,
        version_jar: version_jar.as_deref(),
        stats_agent: stats_agent.as_deref(),
        stats_file: stats_file.as_deref(),
        hud_lib: hud_lib.as_deref(),
        hud_layout: hud_layout.as_deref(),
        hud_nonce: request.hud_nonce,
        access_token: &request.account.access_token,
        user_type: &request.account.user_type,
        player_name: &request.account.name,
        player_uuid: &request.account.uuid,
        ram_gb: request.ram_gb,
        launcher_version: request.launcher_version,
    };
    let mut spec = vantage_versions::build_launch(&version, &ctx);
    apply_version_property(&mut spec.args, version_id);
    apply_benchmark_args(&mut spec.args, request.benchmark, request.benchmark_camera);
    apply_quick_play_args(&mut spec.args, request.loader, request.quick_play_world);
    apply_java_tuning(&mut spec.args, major, request.ram_gb);
    if renderer.renderer == RendererPreference::Vulkan {
        // VulkanMod 0.5.x overflows LWJGL's 64 KiB scratch stack while
        // enumerating device extensions on newer drivers.
        spec.args
            .insert(0, "-Dorg.lwjgl.system.stackSize=256".to_owned());
    }

    on_progress(Progress {
        phase: "launch",
        done: 1,
        total: 1,
        label: format!("{version_id} · {era:?}"),
    });

    Ok(PreparedLaunch {
        spec,
        version,
        renderer,
    })
}

fn apply_version_property(args: &mut Vec<String>, version_id: &str) {
    args.insert(0, format!("-Dvantage.game.version={version_id}"));
}

fn apply_quick_play_args(args: &mut Vec<String>, loader: LoaderKind, world: Option<&str>) {
    if let Some(world) = world {
        args.push("--quickPlaySingleplayer".to_owned());
        args.push(world.to_owned());
        if loader == LoaderKind::Forge {
            // Forge starts its game event bus only when the loading overlay
            // completes. Quick-play starts the integrated server first, so
            // Forge's AddReloadListenerEvent is dropped and its loot modifier
            // manager never initializes. The agent starts the bus at Forge
            // initialization instead (see SwapTransformer).
            args.insert(0, "-Dvantage.forge.earlyBus=true".to_owned());
        }
    }
}

fn apply_benchmark_args(args: &mut Vec<String>, enabled: bool, camera_scene: Option<&str>) {
    if !enabled {
        return;
    }
    if let Some(scene) = camera_scene {
        args.insert(0, format!("-Dvantage.benchmark.camera={scene}"));
    }
    args.insert(0, "-Dvantage.benchmark.hideHud=true".to_owned());
    args.insert(0, "-Dvantage.benchmark.autoExit=true".to_owned());
    args.insert(
        0,
        format!("-Dvantage.benchmark.warmup={BENCHMARK_WARMUP_SECONDS}"),
    );
    args.insert(
        0,
        format!("-Dvantage.benchmark.seconds={BENCHMARK_WINDOW_SECONDS}"),
    );
}

fn preset_display(
    preset: &str,
    version_id: &str,
    loader: LoaderKind,
) -> (&'static str, &'static str, bool) {
    match preset {
        "performance" => (
            "performance preset",
            "Performance mods",
            vantage_mods::performance_supported(version_id, loader),
        ),
        "performance-vulkan" => (
            "Vulkan performance preset",
            "Vulkan performance mods",
            vantage_mods::performance_vulkan_supported(version_id, loader),
        ),
        "argentum" => (
            "Argentum preset",
            "Argentum",
            vantage_mods::argentum_supported(version_id, loader),
        ),
        _ => ("managed preset", "Preset mods", true),
    }
}

/// Applies the profile renderer preference to the instance's `mods` folder.
///
/// `Auto` uses `VulkanMod` when the version/loader support it and a Vulkan loader
/// exists, otherwise OpenGL. An explicit Vulkan choice is an error when it
/// cannot be honoured; an `Auto` fallback never blocks the launch.
#[allow(clippy::too_many_lines)]
async fn apply_renderer<P>(
    downloader: &Downloader,
    game_dir: &Path,
    version_id: &str,
    loader: LoaderKind,
    preference: RendererPreference,
    config_mod: Option<&Path>,
    on_progress: &P,
) -> Result<RendererChoice, Error>
where
    P: Fn(Progress) + Sync,
{
    let mods_dir = game_dir.join("mods");
    let supported = vantage_mods::vulkan_supported(version_id, loader);
    let runtime = vantage_mods::vulkan_runtime_available();
    let preset = vantage_mods::preset_status(&mods_dir)?;
    let managed_preset = preset
        .as_ref()
        .is_some_and(|preset| vantage_mods::preset_manages_rendering(&preset.preset));

    // Managed presets own rendering (Sodium/Polydium/Argentum). Auto must not
    // fall back to VulkanMod and disable them, even if the preset jars were
    // already moved aside by an earlier launch.
    if preference == RendererPreference::Opengl
        || (preference == RendererPreference::Auto && (managed_preset || !(supported && runtime)))
    {
        let _ = vantage_mods::disable(&mods_dir)?;
        let mut detail = if !supported {
            "OpenGL · VulkanMod does not support this version".to_owned()
        } else if !runtime {
            "OpenGL · no Vulkan loader on this system".to_owned()
        } else {
            "OpenGL".to_owned()
        };

        if let Some(preset) = preset {
            let (label, phase_label, compatible) =
                preset_display(&preset.preset, version_id, loader);
            let stale = vantage_mods::performance_vulkan_needs_refresh(&preset);
            if !compatible {
                let _ = vantage_mods::remove_preset(&mods_dir);
                detail = format!("OpenGL · incompatible {label} removed");
            } else if preset.active && !stale {
                detail = format!("OpenGL · {label} ({} mods)", preset.mods.len());
            } else {
                on_progress(Progress {
                    phase: "renderer",
                    done: 0,
                    total: 1,
                    label: phase_label.to_owned(),
                });
                let result = if stale {
                    vantage_mods::ensure_performance_vulkan(
                        downloader, &mods_dir, version_id, config_mod,
                    )
                    .await
                } else {
                    vantage_mods::ensure_owned(
                        downloader, &mods_dir, version_id, loader, config_mod,
                    )
                    .await
                };
                match result {
                    Ok(manifest) => {
                        detail = format!("OpenGL · {label} ({} mods)", manifest.mods.len());
                    }
                    Err(error) if preference == RendererPreference::Opengl || managed_preset => {
                        return Err(error.into());
                    }
                    Err(error) => {
                        let _ = vantage_mods::disable_preset(&mods_dir);
                        detail = format!("OpenGL · {label} unavailable ({error})");
                    }
                }
            }
        }

        return Ok(RendererChoice {
            renderer: RendererPreference::Opengl,
            detail,
        });
    }

    if preference == RendererPreference::Vulkan && !supported {
        return Err(Error::VulkanUnsupported(version_id.to_owned()));
    }
    if preference == RendererPreference::Vulkan && !runtime {
        return Err(Error::VulkanUnavailable);
    }

    on_progress(Progress {
        phase: "renderer",
        done: 0,
        total: 1,
        label: "VulkanMod".to_owned(),
    });
    let _ = vantage_mods::disable_preset(&mods_dir)?;

    match vantage_mods::latest_vulkan(downloader, version_id, loader).await {
        Ok(build) => {
            vantage_mods::install(downloader, &mods_dir, &build).await?;
            Ok(RendererChoice {
                renderer: RendererPreference::Vulkan,
                detail: build.name,
            })
        }
        Err(error) if preference == RendererPreference::Auto => {
            if vantage_mods::vulkan_installed(&mods_dir) {
                return Ok(RendererChoice {
                    renderer: RendererPreference::Vulkan,
                    detail: "VulkanMod (cached)".to_owned(),
                });
            }
            Ok(RendererChoice {
                renderer: RendererPreference::Opengl,
                detail: format!("OpenGL · VulkanMod unavailable ({error})"),
            })
        }
        Err(error) => Err(error.into()),
    }
}

fn extract_natives(
    version: &VersionJson,
    libraries_dir: &Path,
    natives_dir: &Path,
) -> Result<(), Error> {
    if natives_dir.exists() {
        std::fs::remove_dir_all(natives_dir).map_err(|source| Error::Io {
            path: natives_dir.display().to_string(),
            source,
        })?;
    }
    std::fs::create_dir_all(natives_dir).map_err(|source| Error::Io {
        path: natives_dir.display().to_string(),
        source,
    })?;

    let excludes = version.native_excludes();
    for jar in version.native_jars(libraries_dir) {
        if !jar.exists() {
            continue;
        }
        let file = std::fs::File::open(&jar).map_err(|source| Error::Io {
            path: jar.display().to_string(),
            source,
        })?;
        let mut archive = zip::ZipArchive::new(file)?;
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index)?;
            let name = entry.name().map_err(Error::Zip)?.to_string();
            if entry.is_dir()
                || name.starts_with("META-INF/")
                || excludes.iter().any(|prefix| name.starts_with(prefix))
            {
                continue;
            }
            let Some(file_name) = Path::new(&name).file_name() else {
                continue;
            };
            let out = natives_dir.join(file_name);
            let mut out_file = std::fs::File::create(&out).map_err(|source| Error::Io {
                path: out.display().to_string(),
                source,
            })?;
            std::io::copy(&mut entry, &mut out_file).map_err(|source| Error::Io {
                path: out.display().to_string(),
                source,
            })?;
        }
    }
    Ok(())
}

#[must_use]
pub fn era_label(era: vantage_core::McEra) -> &'static str {
    match era {
        vantage_core::McEra::LegacyPvp => "Legacy PvP",
        vantage_core::McEra::Classic => "Classic",
        vantage_core::McEra::Modern => "Modern",
        vantage_core::McEra::Snapshot => "Snapshot",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn benchmark_options_disable_narrator_onboarding() {
        let root = std::env::temp_dir().join(format!(
            "vantage-benchmark-options-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |value| value.as_nanos())
        ));
        std::fs::create_dir_all(&root).unwrap_or_else(|err| panic!("mkdir: {err}"));
        ensure_benchmark_options(&root).unwrap_or_else(|err| panic!("fresh: {err}"));
        let fresh = std::fs::read_to_string(root.join("options.txt"))
            .unwrap_or_else(|err| panic!("read fresh: {err}"));
        for expected in [
            "onboardAccessibility:false",
            "enableVsync:false",
            "maxFps:260",
            "inactivityFpsLimit:\"minimized\"",
            "pauseOnLostFocus:false",
        ] {
            assert!(fresh.contains(expected), "missing {expected} in {fresh}");
        }

        std::fs::write(
            root.join("options.txt"),
            "renderDistance:8\r\nonboardAccessibility:true\r\nenableVsync:true\r\nmaxFps:120\r\nmusic:1\r\n",
        )
        .unwrap_or_else(|err| panic!("write existing: {err}"));
        ensure_benchmark_options(&root).unwrap_or_else(|err| panic!("merge: {err}"));
        let merged = std::fs::read_to_string(root.join("options.txt"))
            .unwrap_or_else(|err| panic!("read merged: {err}"));
        assert!(merged.contains("renderDistance:8\r\n"));
        assert!(merged.contains("music:1\r\n"));
        assert!(!merged.contains("onboardAccessibility:true"));
        assert!(!merged.contains("enableVsync:true"));
        assert!(!merged.contains("maxFps:120"));
        assert!(merged.contains("onboardAccessibility:false\r\n"));
        assert!(merged.contains("enableVsync:false\r\n"));
        assert!(merged.contains("maxFps:260\r\n"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn legacy_forge_adds_the_vanilla_jar_but_modern_forge_uses_its_client_jar() {
        let legacy = serde_json::from_str::<VersionJson>(
            r#"{
                "id": "1.12.2-forge-14.23.5.2864",
                "mainClass": "net.minecraft.launchwrapper.Launch",
                "libraries": [
                    {"name": "net.minecraftforge:forge:1.12.2-14.23.5.2864"}
                ]
            }"#,
        )
        .unwrap_or_else(|err| panic!("legacy fixture: {err}"));
        assert!(needs_vanilla_version_jar(LoaderKind::Forge, &legacy));

        let modern = serde_json::from_str::<VersionJson>(
            r#"{
                "id": "1.21.4-forge-54.1.22",
                "mainClass": "net.minecraftforge.bootstrap.ForgeBootstrap",
                "libraries": [
                    {"name": "net.minecraftforge:forge:1.21.4-54.1.22:client"},
                    {"name": "net.minecraftforge:forge:1.21.4-54.1.22:universal"}
                ]
            }"#,
        )
        .unwrap_or_else(|err| panic!("modern fixture: {err}"));
        assert!(!needs_vanilla_version_jar(LoaderKind::Forge, &modern));
        assert!(!needs_vanilla_version_jar(LoaderKind::NeoForge, &legacy));
        assert!(needs_vanilla_version_jar(LoaderKind::Fabric, &legacy));
        assert!(needs_vanilla_version_jar(LoaderKind::Vanilla, &legacy));
    }

    #[test]
    fn benchmark_args_set_timed_window_and_leave_normal_launches_alone() {
        let mut args = vec!["-Xmx2G".to_owned(), "Main".to_owned()];
        apply_benchmark_args(&mut args, true, Some("village"));
        assert_eq!(args.len(), 7);
        assert!(args.contains(&format!(
            "-Dvantage.benchmark.seconds={BENCHMARK_WINDOW_SECONDS}"
        )));
        assert!(args.contains(&format!(
            "-Dvantage.benchmark.warmup={BENCHMARK_WARMUP_SECONDS}"
        )));
        assert!(args.contains(&"-Dvantage.benchmark.autoExit=true".to_owned()));
        assert!(args.contains(&"-Dvantage.benchmark.hideHud=true".to_owned()));
        assert!(args.contains(&"-Dvantage.benchmark.camera=village".to_owned()));
        assert_eq!(args.last().map(String::as_str), Some("Main"));
        let mut plain = vec!["-Xmx2G".to_owned(), "Main".to_owned()];
        apply_benchmark_args(&mut plain, false, None);
        assert_eq!(plain, vec!["-Xmx2G".to_owned(), "Main".to_owned()]);
        let mut manual = vec!["-Xmx2G".to_owned(), "Main".to_owned()];
        apply_benchmark_args(&mut manual, true, None);
        assert!(!manual.iter().any(|arg| arg.contains("benchmark.camera")));
    }

    #[test]
    fn launch_passes_game_version_to_the_agent() {
        let mut args = vec!["-Xmx2G".to_owned(), "Main".to_owned()];
        apply_version_property(&mut args, "1.21.4");
        assert_eq!(args.len(), 3);
        assert_eq!(args[0], "-Dvantage.game.version=1.21.4");
        assert_eq!(args.last().map(String::as_str), Some("Main"));
    }

    #[test]
    fn quick_play_args_append_only_when_requested() {
        let mut args = vec!["Minecraft".to_owned()];
        apply_quick_play_args(&mut args, LoaderKind::Vanilla, Some(BENCHMARK_WORLD_FOLDER));
        assert_eq!(
            args,
            vec![
                "Minecraft".to_owned(),
                "--quickPlaySingleplayer".to_owned(),
                BENCHMARK_WORLD_FOLDER.to_owned()
            ]
        );
        let mut plain = vec!["Minecraft".to_owned()];
        apply_quick_play_args(&mut plain, LoaderKind::Vanilla, None);
        assert_eq!(plain, vec!["Minecraft".to_owned()]);
    }

    #[test]
    fn forge_quick_play_starts_the_event_bus_before_world_load() {
        let mut forge = vec!["Minecraft".to_owned()];
        apply_quick_play_args(&mut forge, LoaderKind::Forge, Some(BENCHMARK_WORLD_FOLDER));
        assert_eq!(forge[0], "-Dvantage.forge.earlyBus=true");
        assert!(forge.contains(&"--quickPlaySingleplayer".to_owned()));

        let mut plain = vec!["Minecraft".to_owned()];
        apply_quick_play_args(&mut plain, LoaderKind::Forge, None);
        assert_eq!(plain, vec!["Minecraft".to_owned()]);

        let mut neoforge = vec!["Minecraft".to_owned()];
        apply_quick_play_args(
            &mut neoforge,
            LoaderKind::NeoForge,
            Some(BENCHMARK_WORLD_FOLDER),
        );
        assert!(!neoforge.iter().any(|arg| arg.contains("earlyBus")));
    }

    #[test]
    fn java_jvm_tuning_scopes_flags_by_major() {
        let mut modern = vec![
            "-Xmx4G".to_owned(),
            "-cp".to_owned(),
            "classpath".to_owned(),
        ];
        apply_java_tuning(&mut modern, 21, 4);
        assert_eq!(modern.len(), 3);
        assert_eq!(modern[0], "-Xmx4G");

        let mut legacy = vec![
            "-Xmx2G".to_owned(),
            "-cp".to_owned(),
            "classpath".to_owned(),
        ];
        apply_java_tuning(&mut legacy, 8, 2);
        assert_eq!(legacy[0], "-Xms2048M");
        for flag in JAVA_8_TUNING {
            assert!(legacy.iter().any(|arg| arg == flag), "missing {flag}");
        }
        assert!(
            !legacy
                .iter()
                .any(|arg| arg == "-XX:+UseCompactObjectHeaders")
        );
        assert!(
            !legacy
                .iter()
                .any(|arg| arg == "--add-modules=jdk.incubator.vector")
        );
        assert_eq!(legacy.last().map(String::as_str), Some("classpath"));

        let mut next = vec![
            "-Xmx4G".to_owned(),
            "-cp".to_owned(),
            "classpath".to_owned(),
        ];
        apply_java_tuning(&mut next, 25, 4);
        assert_eq!(next[0], "-Xms2048M");
        for flag in JAVA_25_TUNING {
            assert!(next.iter().any(|arg| arg == flag), "missing {flag}");
        }
        assert_eq!(next.last().map(String::as_str), Some("classpath"));
        let unlock = next
            .iter()
            .position(|arg| arg == "-XX:+UnlockExperimentalVMOptions");
        let experimental = next.iter().position(|arg| arg == "-XX:G1NewSizePercent=30");
        assert!(unlock.is_some_and(|index| experimental.is_some_and(|other| index < other)));
        assert_eq!(initial_heap_mb(0), 1024);
        assert_eq!(initial_heap_mb(1), 1024);
        assert_eq!(initial_heap_mb(2), 2048);
        assert_eq!(initial_heap_mb(8), 2048);
    }
}
