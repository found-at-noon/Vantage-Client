#![allow(clippy::missing_errors_doc, clippy::must_use_candidate)]

use std::path::{Path, PathBuf};

use serde::Deserialize;
use thiserror::Error;
use vantage_core::{LoaderKind, RendererPreference, UiError};
use vantage_downloader::Downloader;
use vantage_versions::{LaunchContext, LaunchSpec, VersionJson};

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
            let installer_java = vantage_java::ensure(downloader, &paths.java_dir(), 21).await?;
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
    let major = if request.loader == LoaderKind::Ornithe {
        // Argentum's Mixin config targets JAVA_25 even on 1.8.9.
        25
    } else {
        version.java_version.as_ref().map_or_else(
            || u32::from(vantage_java::required_java_major(era)),
            |java| java.major_version,
        )
    };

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
        on_progress,
    )
    .await?;

    let stats_agent = if let Some(agent) = request.stats_agent {
        if !agent.is_file() {
            return Err(Error::StatsAgent(agent.display().to_string()));
        }
        Some(std::path::absolute(agent).map_err(|source| Error::Io {
            path: agent.display().to_string(),
            source,
        })?)
    } else {
        None
    };
    let stats_file = prepare_stats_file(&game_dir, stats_agent.is_some())?;

    let version_jar = (!matches!(request.loader, LoaderKind::Forge | LoaderKind::NeoForge))
        .then(|| paths.version_jar(version_id));
    let ctx = LaunchContext {
        java: &java,
        game_dir: &game_dir,
        libraries_dir: &paths.libraries_dir(),
        assets_dir: &paths.assets_dir(),
        natives_dir: &natives,
        version_jar: version_jar.as_deref(),
        stats_agent: stats_agent.as_deref(),
        stats_file: stats_file.as_deref(),
        player_name: &request.account.name,
        player_uuid: &request.account.uuid,
        ram_gb: request.ram_gb,
        launcher_version: request.launcher_version,
    };
    let mut spec = vantage_versions::build_launch(&version, &ctx);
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

/// Applies the profile renderer preference to the instance's `mods` folder.
///
/// `Auto` uses `VulkanMod` when the version/loader support it and a Vulkan loader
/// exists, otherwise OpenGL. An explicit Vulkan choice is an error when it
/// cannot be honoured; an `Auto` fallback never blocks the launch.
async fn apply_renderer<P>(
    downloader: &Downloader,
    game_dir: &Path,
    version_id: &str,
    loader: LoaderKind,
    preference: RendererPreference,
    on_progress: &P,
) -> Result<RendererChoice, Error>
where
    P: Fn(Progress) + Sync,
{
    let mods_dir = game_dir.join("mods");
    let supported = vantage_mods::vulkan_supported(version_id, loader);
    let runtime = vantage_mods::vulkan_runtime_available();

    if preference == RendererPreference::Opengl
        || (preference == RendererPreference::Auto && !(supported && runtime))
    {
        let _ = vantage_mods::disable(&mods_dir)?;
        let mut detail = if !supported {
            "OpenGL · VulkanMod does not support this version".to_owned()
        } else if !runtime {
            "OpenGL · no Vulkan loader on this system".to_owned()
        } else {
            "OpenGL".to_owned()
        };

        if let Some(preset) = vantage_mods::preset_status(&mods_dir)? {
            let (label, phase_label) = match preset.preset.as_str() {
                "performance" => ("performance preset", "Performance mods"),
                "argentum" => ("Argentum preset", "Argentum"),
                _ => ("managed preset", "Preset mods"),
            };
            let compatible = match preset.preset.as_str() {
                "performance" => vantage_mods::performance_supported(version_id, loader),
                "argentum" => vantage_mods::argentum_supported(version_id, loader),
                _ => true,
            };
            if !compatible {
                let _ = vantage_mods::remove_preset(&mods_dir);
                detail = format!("OpenGL · incompatible {label} removed");
            } else if preset.active {
                detail = format!("OpenGL · {label} ({} mods)", preset.mods.len());
            } else {
                on_progress(Progress {
                    phase: "renderer",
                    done: 0,
                    total: 1,
                    label: phase_label.to_owned(),
                });
                match vantage_mods::ensure_owned(downloader, &mods_dir, version_id, loader).await {
                    Ok(manifest) => {
                        detail = format!("OpenGL · {label} ({} mods)", manifest.mods.len());
                    }
                    Err(error) if preference == RendererPreference::Opengl => {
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
