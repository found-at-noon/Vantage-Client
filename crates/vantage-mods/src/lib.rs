#![allow(clippy::missing_errors_doc, clippy::must_use_candidate)]

//! Modrinth-backed mod resolution and instance mod-folder management.
//!
//! The first consumer is `VulkanMod`: a Fabric renderer replacement that gives
//! modern Minecraft a Vulkan path. Vantage never bundles mod jars; jars are
//! downloaded on an explicit launch into the profile's `mods` folder and
//! SHA-1 verified.

use std::path::{Path, PathBuf};

mod mod_metadata;
pub use mod_metadata::{ModIssue, ModIssueKind, ModMetadata, ModScan, scan_mods};

use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use thiserror::Error;
use vantage_core::{LoaderKind, RendererPreference, UiError};

const MODRINTH: &str = "https://api.modrinth.com/v2";
const VULKANMOD_SLUG: &str = "vulkanmod";
const VULKANMOD_PREFIX: &str = "VulkanMod";
const VULKANMOD_MIN: (u32, u32, u32) = (1, 18, 2);
const PERFORMANCE_MIN: (u32, u32, u32) = (1, 16, 5);
const PRESET_MANIFEST: &str = ".vantage-preset.json";

/// Modrinth projects required by the Fabric performance preset.
pub const PERFORMANCE_SLUGS: &[&str] =
    &["fabric-api", "sodium", "lithium", "ferrite-core", "krypton"];

/// Modrinth projects required by the Sodium + Vulkan (Polydium) preset.
///
/// `OneConfig` and `PolyCompose` are intentionally absent: Vantage ships its own
/// small `oneconfigv1` compatibility mod (`vantage-config.jar`) instead.
pub const PERFORMANCE_VULKAN_SLUGS: &[&str] = &[
    "fabric-api",
    "sodium",
    "lithium",
    "ferrite-core",
    "polydium",
    "fabric-language-kotlin",
    "c2me-fabric",
    "modernfix-mvus",
];

/// Minimum Minecraft version for the Polydium Vulkan backend.
const PERFORMANCE_VULKAN_MIN: (u32, u32, u32) = (1, 21, 11);

/// Additional performance mods installed when a build exists for the target
/// Minecraft version. Missing builds are skipped so older versions still work.
pub const PERFORMANCE_EXTRA_SLUGS: &[&str] = &[
    "cloth-config",
    "sodium-extra",
    "immediatelyfast",
    "entityculling",
];

/// Local Vantage-owned compatibility mod managed as part of the Vulkan preset.
pub const VANTAGE_CONFIG_SLUG: &str = "vantage-config";
pub const VANTAGE_CONFIG_FILENAME: &str = "vantage-config.jar";
const VANTAGE_CONFIG_VERSION: &str = "1.11.3";
const WINDOWS_PRIORITY_SLUG: &str = "windows-priority-boost";

/// Modrinth projects installed by the Ornithe/Argentum preset.
pub const ARGENTUM_SLUGS: &[&str] = &["osl", "argentum", "pylon"];

fn performance_optional_slugs() -> Vec<&'static str> {
    let mut optional = PERFORMANCE_EXTRA_SLUGS.to_vec();
    if cfg!(windows) {
        optional.push(WINDOWS_PRIORITY_SLUG);
    }
    optional
}

#[derive(Debug, Error)]
pub enum Error {
    #[error("{project} has no build for Minecraft {mc_version} on {loader:?}")]
    NoBuild {
        project: String,
        mc_version: String,
        loader: LoaderKind,
    },
    #[error("{project} {version} is not published for Minecraft {mc_version} on {loader:?}")]
    VersionMissing {
        project: String,
        version: String,
        mc_version: String,
        loader: LoaderKind,
    },
    #[error("preset manifest has no mods")]
    EmptyPreset,
    #[error("VulkanMod is not available for this version or loader")]
    Unsupported,
    #[error("the requested preset is not available for this version or loader")]
    PresetUnsupported,
    #[error("Vantage Config mod is missing at {0}")]
    LocalModMissing(String),
    #[error("Vulkan is not available on this system (no Vulkan loader found)")]
    NoRuntime,
    #[error("refusing unsafe mod filename: {0}")]
    UnsafeFilename(String),
    #[error("mod download error: {0}")]
    Download(#[from] vantage_downloader::Error),
    #[error("preset manifest error: {0}")]
    Manifest(#[from] serde_json::Error),
    #[error("I/O error at {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
}

impl From<Error> for UiError {
    fn from(err: Error) -> Self {
        Self {
            code: "MOD_ERROR".to_owned(),
            message: vantage_core::redact(&err.to_string()),
            remediation: Some(
                "Retry the launch, or switch the profile renderer to OpenGL.".to_owned(),
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModBuild {
    pub slug: String,
    pub name: String,
    pub version: String,
    pub filename: String,
    pub url: String,
    pub sha1: String,
}

/// One jar owned by a named preset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresetMod {
    pub slug: String,
    pub version: String,
    pub filename: String,
    pub sha1: String,
}

/// Persisted ownership record for a preset, stored inside the `mods` folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresetManifest {
    pub schema: u32,
    pub preset: String,
    pub mods: Vec<PresetMod>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetStatus {
    pub preset: String,
    pub active: bool,
    pub mods: Vec<PresetMod>,
}

#[derive(Deserialize)]
struct ModrinthVersion {
    version_number: String,
    #[serde(default)]
    game_versions: Vec<String>,
    #[serde(default)]
    loaders: Vec<String>,
    #[serde(default)]
    files: Vec<ModrinthFile>,
}

#[derive(Deserialize)]
struct ModrinthFile {
    url: String,
    filename: String,
    #[serde(default)]
    primary: bool,
    hashes: ModrinthHashes,
}

#[derive(Deserialize)]
struct ModrinthHashes {
    #[serde(default)]
    sha1: Option<String>,
}

/// True when `VulkanMod` publishes builds for this Minecraft version and loader.
///
/// `VulkanMod` starts at 1.18.2 and is Fabric/Quilt only, so 1.8.9 and 1.12.2
/// remain OpenGL.
#[must_use]
pub fn vulkan_supported(mc_version: &str, loader: LoaderKind) -> bool {
    matches!(loader, LoaderKind::Fabric | LoaderKind::Quilt)
        && release_tuple(mc_version).is_some_and(|version| version >= VULKANMOD_MIN)
}

/// True when the Sodium/Lithium performance preset is available.
#[must_use]
pub fn performance_supported(mc_version: &str, loader: LoaderKind) -> bool {
    loader == LoaderKind::Fabric
        && release_tuple(mc_version).is_some_and(|version| version >= PERFORMANCE_MIN)
}

/// True when a managed preset owns rendering and must stay on OpenGL.
#[must_use]
pub fn preset_manages_rendering(preset: &str) -> bool {
    matches!(preset, "performance" | "performance-vulkan" | "argentum")
}

/// True when the Sodium + Polydium Vulkan preset is available.
#[must_use]
pub fn performance_vulkan_supported(mc_version: &str, loader: LoaderKind) -> bool {
    loader == LoaderKind::Fabric
        && release_tuple(mc_version).is_some_and(|version| version >= PERFORMANCE_VULKAN_MIN)
}

/// True when the Ornithe/Argentum preset is available.
#[must_use]
pub fn argentum_supported(mc_version: &str, loader: LoaderKind) -> bool {
    loader == LoaderKind::Ornithe && mc_version == "1.8.9"
}

/// True when a stored Vulkan preset manifest predates the trimmed mod stack or
/// the Vantage-owned config mod and should be refreshed on launch.
#[must_use]
pub fn performance_vulkan_needs_refresh(status: &PresetStatus) -> bool {
    if status.preset != "performance-vulkan" {
        return false;
    }
    let has = |slug: &str| status.mods.iter().any(|item| item.slug == slug);
    if !PERFORMANCE_VULKAN_SLUGS.iter().all(|slug| has(slug)) || !has(VANTAGE_CONFIG_SLUG) {
        return true;
    }
    let allowed = |slug: &str| {
        slug == VANTAGE_CONFIG_SLUG
            || slug == WINDOWS_PRIORITY_SLUG
            || PERFORMANCE_VULKAN_SLUGS.contains(&slug)
            || PERFORMANCE_EXTRA_SLUGS.contains(&slug)
    };
    status.mods.iter().any(|item| !allowed(&item.slug))
}

/// True when the operating system exposes a Vulkan loader.
#[must_use]
pub fn vulkan_runtime_available() -> bool {
    #[cfg(windows)]
    {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        Path::new(&root)
            .join("System32")
            .join("vulkan-1.dll")
            .exists()
    }
    #[cfg(target_os = "linux")]
    {
        [
            "/usr/lib/x86_64-linux-gnu/libvulkan.so.1",
            "/usr/lib/aarch64-linux-gnu/libvulkan.so.1",
            "/usr/lib/libvulkan.so.1",
            "/usr/local/lib/libvulkan.so.1",
        ]
        .iter()
        .any(|path| Path::new(path).exists())
    }
    #[cfg(target_os = "macos")]
    {
        [
            "/usr/local/lib/libvulkan.1.dylib",
            "/opt/homebrew/lib/libvulkan.1.dylib",
        ]
        .iter()
        .any(|path| Path::new(path).exists())
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        false
    }
}

/// Resolves `Auto` to the renderer Vantage will actually use.
#[must_use]
pub fn resolve_renderer(
    preference: RendererPreference,
    mc_version: &str,
    loader: LoaderKind,
) -> RendererPreference {
    match preference {
        RendererPreference::Auto => {
            if vulkan_supported(mc_version, loader) && vulkan_runtime_available() {
                RendererPreference::Vulkan
            } else {
                RendererPreference::Opengl
            }
        }
        explicit => explicit,
    }
}

/// Looks up the newest `VulkanMod` build for a Minecraft version and loader.
pub async fn latest_vulkan(
    downloader: &vantage_downloader::Downloader,
    mc_version: &str,
    loader: LoaderKind,
) -> Result<ModBuild, Error> {
    if !vulkan_supported(mc_version, loader) {
        return Err(Error::Unsupported);
    }
    let mut build = latest_project(downloader, VULKANMOD_SLUG, mc_version, loader).await?;
    build.name = format!("VulkanMod {}", build.version);
    Ok(build)
}

async fn project_entries(
    downloader: &vantage_downloader::Downloader,
    slug: &str,
    mc_version: &str,
    loader: LoaderKind,
) -> Result<Vec<ModrinthVersion>, Error> {
    let loader_key = match loader {
        LoaderKind::Ornithe => "ornithe",
        LoaderKind::Quilt => "quilt",
        _ => "fabric",
    };
    let url = format!(
        "{MODRINTH}/project/{slug}/version?game_versions=%5B%22{mc_version}%22%5D&loaders=%5B%22{loader_key}%22%5D"
    );
    Ok(downloader.json(&url).await?)
}

fn entry_build(slug: &str, entry: ModrinthVersion, filename: Option<&str>) -> Option<ModBuild> {
    let file = entry
        .files
        .iter()
        .find(|file| file.primary)
        .or_else(|| entry.files.first())?;
    let sha1 = file.hashes.sha1.clone()?;
    Some(ModBuild {
        slug: slug.to_owned(),
        name: format!("{slug} {}", entry.version_number),
        version: entry.version_number,
        filename: filename.map_or_else(|| file.filename.clone(), str::to_owned),
        url: file.url.clone(),
        sha1,
    })
}

fn matches_version(entry: &ModrinthVersion, mc_version: &str, loader: LoaderKind) -> bool {
    let loader_key = match loader {
        LoaderKind::Ornithe => "ornithe",
        LoaderKind::Quilt => "quilt",
        _ => "fabric",
    };
    entry
        .game_versions
        .iter()
        .any(|version| version == mc_version)
        && entry.loaders.iter().any(|name| name == loader_key)
}

async fn latest_project(
    downloader: &vantage_downloader::Downloader,
    slug: &str,
    mc_version: &str,
    loader: LoaderKind,
) -> Result<ModBuild, Error> {
    let entries = project_entries(downloader, slug, mc_version, loader).await?;
    entries
        .into_iter()
        .find(|entry| matches_version(entry, mc_version, loader))
        .and_then(|entry| entry_build(slug, entry, None))
        .ok_or_else(|| Error::NoBuild {
            project: slug.to_owned(),
            mc_version: mc_version.to_owned(),
            loader,
        })
}

async fn exact_project(
    downloader: &vantage_downloader::Downloader,
    slug: &str,
    version: &str,
    mc_version: &str,
    loader: LoaderKind,
    filename: &str,
) -> Result<ModBuild, Error> {
    let entries = project_entries(downloader, slug, mc_version, loader).await?;
    entries
        .into_iter()
        .find(|entry| entry.version_number == version && matches_version(entry, mc_version, loader))
        .and_then(|entry| entry_build(slug, entry, Some(filename)))
        .ok_or_else(|| Error::VersionMissing {
            project: slug.to_owned(),
            version: version.to_owned(),
            mc_version: mc_version.to_owned(),
            loader,
        })
}

/// Downloads and verifies a build into `<instance>/mods`.
pub async fn install(
    downloader: &vantage_downloader::Downloader,
    mods_dir: &Path,
    build: &ModBuild,
) -> Result<PathBuf, Error> {
    if !is_safe_jar_name(&build.filename) {
        return Err(Error::UnsafeFilename(build.filename.clone()));
    }
    std::fs::create_dir_all(mods_dir).map_err(|source| Error::Io {
        path: mods_dir.display().to_string(),
        source,
    })?;
    let dest = mods_dir.join(&build.filename);
    downloader
        .fetch_sha1(&build.url, &build.sha1, &dest)
        .await?;
    remove_other_vulkan_jars(mods_dir, &build.filename)?;
    remove_disabled_vulkan_jars(mods_dir)?;
    Ok(dest)
}

/// Downloads the performance preset, verifies every jar, and records ownership.
pub async fn ensure_performance(
    downloader: &vantage_downloader::Downloader,
    mods_dir: &Path,
    mc_version: &str,
) -> Result<PresetManifest, Error> {
    if !performance_supported(mc_version, LoaderKind::Fabric) {
        return Err(Error::PresetUnsupported);
    }
    let optional = performance_optional_slugs();
    ensure_preset(
        downloader,
        mods_dir,
        "performance",
        PERFORMANCE_SLUGS,
        &optional,
        mc_version,
        LoaderKind::Fabric,
        None,
    )
    .await
}

/// Downloads the Sodium + Polydium Vulkan performance preset and records ownership.
pub async fn ensure_performance_vulkan(
    downloader: &vantage_downloader::Downloader,
    mods_dir: &Path,
    mc_version: &str,
    local_config: Option<&Path>,
) -> Result<PresetManifest, Error> {
    if !performance_vulkan_supported(mc_version, LoaderKind::Fabric) {
        return Err(Error::PresetUnsupported);
    }
    let optional = performance_optional_slugs();
    ensure_preset(
        downloader,
        mods_dir,
        "performance-vulkan",
        PERFORMANCE_VULKAN_SLUGS,
        &optional,
        mc_version,
        LoaderKind::Fabric,
        local_config,
    )
    .await
}

/// Downloads the Ornithe Standard Libraries + Argentum preset for 1.8.9.
pub async fn ensure_argentum(
    downloader: &vantage_downloader::Downloader,
    mods_dir: &Path,
    mc_version: &str,
) -> Result<PresetManifest, Error> {
    if !argentum_supported(mc_version, LoaderKind::Ornithe) {
        return Err(Error::PresetUnsupported);
    }
    ensure_preset(
        downloader,
        mods_dir,
        "argentum",
        ARGENTUM_SLUGS,
        &[],
        mc_version,
        LoaderKind::Ornithe,
        None,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn ensure_preset(
    downloader: &vantage_downloader::Downloader,
    mods_dir: &Path,
    preset: &str,
    slugs: &[&str],
    optional_slugs: &[&str],
    mc_version: &str,
    loader: LoaderKind,
    local_config: Option<&Path>,
) -> Result<PresetManifest, Error> {
    std::fs::create_dir_all(mods_dir).map_err(|source| Error::Io {
        path: mods_dir.display().to_string(),
        source,
    })?;

    let mut preset_mods = Vec::with_capacity(slugs.len() + optional_slugs.len());
    for slug in slugs {
        let build = latest_project(downloader, slug, mc_version, loader).await?;
        install(downloader, mods_dir, &build).await?;
        preset_mods.push(PresetMod {
            slug: build.slug,
            version: build.version,
            filename: build.filename,
            sha1: build.sha1,
        });
    }
    for slug in optional_slugs {
        let build = match latest_project(downloader, slug, mc_version, loader).await {
            Ok(build) => build,
            // No build for this Minecraft version: keep the preset usable and
            // install this mod on versions that do have one.
            Err(Error::NoBuild { .. }) => continue,
            Err(err) => return Err(err),
        };
        install(downloader, mods_dir, &build).await?;
        preset_mods.push(PresetMod {
            slug: build.slug,
            version: build.version,
            filename: build.filename,
            sha1: build.sha1,
        });
    }
    if let Some(source) = local_config {
        preset_mods.push(install_local_config(mods_dir, source)?);
    } else if preset == "performance-vulkan" {
        return Err(Error::LocalModMissing(VANTAGE_CONFIG_FILENAME.to_owned()));
    }

    let manifest = PresetManifest {
        schema: 1,
        preset: preset.to_owned(),
        mods: preset_mods,
    };
    if let Some(previous) = read_manifest(mods_dir)? {
        for old in previous.mods {
            if !manifest.mods.iter().any(|new| new.filename == old.filename) {
                remove_if_exists(&mods_dir.join(&old.filename))?;
                remove_if_exists(&disabled_dir(mods_dir).join(&old.filename))?;
            }
        }
    }
    for item in &manifest.mods {
        remove_if_exists(&disabled_dir(mods_dir).join(&item.filename))?;
    }
    write_manifest(mods_dir, &manifest)?;
    if preset == "performance-vulkan"
        && let Some(game_dir) = mods_dir.parent()
    {
        cleanup_legacy_oneconfig(game_dir)?;
    }
    Ok(manifest)
}

/// Removes leftover `OneConfig` folders/files after replacing it with Vantage
/// Config. Polydium's own cache directory and user configs are preserved.
pub fn cleanup_legacy_oneconfig(game_dir: &Path) -> Result<(), Error> {
    for relative in [".oneconfig", "oneconfig"] {
        let path = game_dir.join(relative);
        if path.is_dir() {
            std::fs::remove_dir_all(&path).map_err(|source| Error::Io {
                path: path.display().to_string(),
                source,
            })?;
        }
    }
    remove_if_exists(&game_dir.join("config").join("oneconfig.json"))
}

/// Writes an ownership manifest for an imported bundle without downloading jars.
pub fn write_owned(mods_dir: &Path, preset: Option<&str>, mods: &[PresetMod]) -> Result<(), Error> {
    std::fs::create_dir_all(mods_dir).map_err(|source| Error::Io {
        path: mods_dir.display().to_string(),
        source,
    })?;
    write_manifest(
        mods_dir,
        &PresetManifest {
            schema: 1,
            preset: preset.unwrap_or("custom").to_owned(),
            mods: mods.to_vec(),
        },
    )
}

/// Re-downloads the exact mod versions recorded in the manifest.
pub async fn ensure_owned(
    downloader: &vantage_downloader::Downloader,
    mods_dir: &Path,
    mc_version: &str,
    loader: LoaderKind,
    local_config: Option<&Path>,
) -> Result<PresetManifest, Error> {
    let Some(manifest) = read_manifest(mods_dir)? else {
        return Err(Error::EmptyPreset);
    };
    if manifest.mods.is_empty() {
        return Err(Error::EmptyPreset);
    }
    std::fs::create_dir_all(mods_dir).map_err(|source| Error::Io {
        path: mods_dir.display().to_string(),
        source,
    })?;
    for item in &manifest.mods {
        if item.slug == VANTAGE_CONFIG_SLUG {
            if !is_safe_jar_name(&item.filename) {
                return Err(Error::UnsafeFilename(item.filename.clone()));
            }
            let source = local_config
                .ok_or_else(|| Error::LocalModMissing(VANTAGE_CONFIG_FILENAME.to_owned()))?;
            if !source.is_file() {
                return Err(Error::LocalModMissing(source.display().to_string()));
            }
            let dest = mods_dir.join(&item.filename);
            std::fs::copy(source, &dest).map_err(|source_error| Error::Io {
                path: dest.display().to_string(),
                source: source_error,
            })?;
            remove_if_exists(&disabled_dir(mods_dir).join(&item.filename))?;
            continue;
        }
        let mut build = exact_project(
            downloader,
            &item.slug,
            &item.version,
            mc_version,
            loader,
            &item.filename,
        )
        .await?;
        // Trust the bundle's recorded hash, not a mutable Modrinth response.
        build.sha1.clone_from(&item.sha1);
        install(downloader, mods_dir, &build).await?;
        remove_if_exists(&disabled_dir(mods_dir).join(&item.filename))?;
    }
    write_manifest(mods_dir, &manifest)?;
    Ok(manifest)
}

fn install_local_config(mods_dir: &Path, source: &Path) -> Result<PresetMod, Error> {
    if !source.is_file() {
        return Err(Error::LocalModMissing(source.display().to_string()));
    }
    let bytes = std::fs::read(source).map_err(|source_error| Error::Io {
        path: source.display().to_string(),
        source: source_error,
    })?;
    let dest = mods_dir.join(VANTAGE_CONFIG_FILENAME);
    std::fs::write(&dest, &bytes).map_err(|source_error| Error::Io {
        path: dest.display().to_string(),
        source: source_error,
    })?;
    let digest = Sha1::digest(&bytes);
    Ok(PresetMod {
        slug: VANTAGE_CONFIG_SLUG.to_owned(),
        version: VANTAGE_CONFIG_VERSION.to_owned(),
        filename: VANTAGE_CONFIG_FILENAME.to_owned(),
        sha1: hex::encode(digest),
    })
}

/// Reports the managed preset without touching the network.
pub fn preset_status(mods_dir: &Path) -> Result<Option<PresetStatus>, Error> {
    let Some(manifest) = read_manifest(mods_dir)? else {
        return Ok(None);
    };
    let active = !manifest.mods.is_empty()
        && manifest
            .mods
            .iter()
            .all(|item| mods_dir.join(&item.filename).exists());
    Ok(Some(PresetStatus {
        preset: manifest.preset,
        active,
        mods: manifest.mods,
    }))
}

/// Moves a managed preset out of `mods` without forgetting it.
pub fn disable_preset(mods_dir: &Path) -> Result<usize, Error> {
    let Some(manifest) = read_manifest(mods_dir)? else {
        return Ok(0);
    };
    let disabled = disabled_dir(mods_dir);
    std::fs::create_dir_all(&disabled).map_err(|source| Error::Io {
        path: disabled.display().to_string(),
        source,
    })?;
    for item in &manifest.mods {
        move_to_disabled(mods_dir, &item.filename)?;
    }
    Ok(manifest.mods.len())
}

/// Deletes every jar owned by the preset and its ownership record.
pub fn remove_preset(mods_dir: &Path) -> Result<usize, Error> {
    let Some(manifest) = read_manifest(mods_dir)? else {
        return Ok(0);
    };
    for item in &manifest.mods {
        remove_if_exists(&mods_dir.join(&item.filename))?;
        remove_if_exists(&disabled_dir(mods_dir).join(&item.filename))?;
    }
    remove_if_exists(&manifest_path(mods_dir))?;
    Ok(manifest.mods.len())
}

fn manifest_path(mods_dir: &Path) -> PathBuf {
    mods_dir.join(PRESET_MANIFEST)
}

fn read_manifest(mods_dir: &Path) -> Result<Option<PresetManifest>, Error> {
    match std::fs::read(manifest_path(mods_dir)) {
        Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
        Err(source) if source.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(Error::Io {
            path: manifest_path(mods_dir).display().to_string(),
            source,
        }),
    }
}

fn write_manifest(mods_dir: &Path, manifest: &PresetManifest) -> Result<(), Error> {
    let bytes = serde_json::to_vec_pretty(manifest)?;
    std::fs::write(manifest_path(mods_dir), bytes).map_err(|source| Error::Io {
        path: manifest_path(mods_dir).display().to_string(),
        source,
    })
}

fn disabled_dir(mods_dir: &Path) -> PathBuf {
    mods_dir.parent().map_or_else(
        || mods_dir.join("disabled"),
        |parent| parent.join("mods-disabled"),
    )
}

fn move_to_disabled(mods_dir: &Path, filename: &str) -> Result<(), Error> {
    let source = mods_dir.join(filename);
    if !source.exists() {
        return Ok(());
    }
    let disabled = disabled_dir(mods_dir);
    std::fs::create_dir_all(&disabled).map_err(|source| Error::Io {
        path: disabled.display().to_string(),
        source,
    })?;
    let dest = disabled.join(filename);
    remove_if_exists(&dest)?;
    std::fs::rename(&source, &dest).map_err(|source| Error::Io {
        path: dest.display().to_string(),
        source,
    })
}

fn remove_if_exists(path: &Path) -> Result<(), Error> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(source) if source.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(Error::Io {
            path: path.display().to_string(),
            source,
        }),
    }
}

fn remove_disabled_vulkan_jars(mods_dir: &Path) -> Result<(), Error> {
    let Some(parent) = mods_dir.parent() else {
        return Ok(());
    };
    let disabled_dir = parent.join("mods-disabled");
    let Ok(entries) = std::fs::read_dir(&disabled_dir) else {
        return Ok(());
    };
    for entry in entries {
        let entry = entry.map_err(|source| Error::Io {
            path: disabled_dir.display().to_string(),
            source,
        })?;
        let name = entry.file_name();
        if is_vulkan_jar(&name.to_string_lossy()) {
            std::fs::remove_file(entry.path()).map_err(|source| Error::Io {
                path: entry.path().display().to_string(),
                source,
            })?;
        }
    }
    Ok(())
}

fn remove_other_vulkan_jars(mods_dir: &Path, keep: &str) -> Result<(), Error> {
    let entries = std::fs::read_dir(mods_dir).map_err(|source| Error::Io {
        path: mods_dir.display().to_string(),
        source,
    })?;
    for entry in entries {
        let entry = entry.map_err(|source| Error::Io {
            path: mods_dir.display().to_string(),
            source,
        })?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name != keep && is_vulkan_jar(&name) {
            std::fs::remove_file(entry.path()).map_err(|source| Error::Io {
                path: entry.path().display().to_string(),
                source,
            })?;
        }
    }
    Ok(())
}

/// Moves Vantage-managed `VulkanMod` jars out of `mods` so OpenGL launches stay clean.
pub fn disable(mods_dir: &Path) -> Result<Vec<PathBuf>, Error> {
    if !mods_dir.exists() {
        return Ok(Vec::new());
    }
    let disabled_dir = mods_dir.parent().map_or_else(
        || mods_dir.join("disabled"),
        |parent| parent.join("mods-disabled"),
    );
    let mut moved = Vec::new();
    let entries = std::fs::read_dir(mods_dir).map_err(|source| Error::Io {
        path: mods_dir.display().to_string(),
        source,
    })?;
    for entry in entries {
        let entry = entry.map_err(|source| Error::Io {
            path: mods_dir.display().to_string(),
            source,
        })?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !is_vulkan_jar(&name) {
            continue;
        }
        std::fs::create_dir_all(&disabled_dir).map_err(|source| Error::Io {
            path: disabled_dir.display().to_string(),
            source,
        })?;
        let dest = disabled_dir.join(name.as_ref());
        if dest.exists() {
            std::fs::remove_file(&dest).map_err(|source| Error::Io {
                path: dest.display().to_string(),
                source,
            })?;
        }
        std::fs::rename(entry.path(), &dest).map_err(|source| Error::Io {
            path: dest.display().to_string(),
            source,
        })?;
        moved.push(dest);
    }
    Ok(moved)
}

/// True when a Vantage-managed `VulkanMod` jar is present.
#[must_use]
pub fn vulkan_installed(mods_dir: &Path) -> bool {
    std::fs::read_dir(mods_dir).is_ok_and(|entries| {
        entries.filter_map(Result::ok).any(|entry| {
            let name = entry.file_name();
            is_vulkan_jar(&name.to_string_lossy())
        })
    })
}

fn is_vulkan_jar(name: &str) -> bool {
    name.starts_with(VULKANMOD_PREFIX) && name.to_ascii_lowercase().ends_with(".jar")
}

fn is_safe_jar_name(name: &str) -> bool {
    !name.is_empty()
        && name.to_ascii_lowercase().ends_with(".jar")
        && !name.contains(['/', '\\', ':'])
        && !name.starts_with('.')
}

fn release_tuple(version: &str) -> Option<(u32, u32, u32)> {
    let core = version.split(['-', '+']).next()?.trim();
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next().and_then(|part| part.parse().ok()).unwrap_or(0);
    Some((major, minor, patch))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vulkan_support_follows_loader_and_version() {
        assert!(vulkan_supported("1.21.4", LoaderKind::Fabric));
        assert!(vulkan_supported("1.18.2", LoaderKind::Quilt));
        assert!(!vulkan_supported("1.18.1", LoaderKind::Fabric));
        assert!(!vulkan_supported("1.8.9", LoaderKind::Fabric));
        assert!(!vulkan_supported("1.21.4", LoaderKind::Vanilla));
    }

    #[test]
    fn auto_prefers_vulkan_only_when_supported() {
        if vulkan_runtime_available() {
            assert_eq!(
                resolve_renderer(RendererPreference::Auto, "1.21.4", LoaderKind::Fabric),
                RendererPreference::Vulkan
            );
        }
        assert_eq!(
            resolve_renderer(RendererPreference::Auto, "1.8.9", LoaderKind::VantageCore),
            RendererPreference::Opengl
        );
        assert_eq!(
            resolve_renderer(RendererPreference::Opengl, "1.21.4", LoaderKind::Fabric),
            RendererPreference::Opengl
        );
    }

    #[test]
    fn rejects_path_traversal_filenames() {
        assert!(is_safe_jar_name("VulkanMod_1.21.4-0.5.6.jar"));
        assert!(!is_safe_jar_name("../evil.jar"));
        assert!(!is_safe_jar_name("C:\\evil.jar"));
        assert!(!is_safe_jar_name("notajar.txt"));
    }

    #[test]
    fn performance_preset_support_follows_fabric_and_version() {
        assert!(performance_supported("1.21.4", LoaderKind::Fabric));
        assert!(performance_supported("1.16.5", LoaderKind::Fabric));
        assert!(!performance_supported("1.16.4", LoaderKind::Fabric));
        assert!(!performance_supported("1.21.4", LoaderKind::Quilt));
        assert!(!performance_supported("1.8.9", LoaderKind::VantageCore));
    }

    #[test]
    fn vulkan_preset_uses_vantage_config_and_trimmed_stack() {
        for slug in [
            "fabric-api",
            "sodium",
            "lithium",
            "ferrite-core",
            "polydium",
            "fabric-language-kotlin",
            "c2me-fabric",
            "modernfix-mvus",
        ] {
            assert!(
                PERFORMANCE_VULKAN_SLUGS.contains(&slug),
                "missing required slug {slug}"
            );
        }
        for legacy in [
            "oneconfig",
            "polycompose",
            "krypton",
            "moreculling",
            "badoptimizations",
            "threadtweak",
            "asyncparticles",
        ] {
            assert!(!PERFORMANCE_VULKAN_SLUGS.contains(&legacy));
            assert!(!PERFORMANCE_EXTRA_SLUGS.contains(&legacy));
        }
    }

    #[test]
    fn windows_priority_boost_is_optional_only_on_windows() {
        let optional = performance_optional_slugs();
        assert_eq!(optional.contains(&WINDOWS_PRIORITY_SLUG), cfg!(windows));
    }

    #[test]
    fn local_vantage_config_is_recorded_and_safe() {
        let root = std::env::temp_dir().join(format!(
            "vantage-config-mod-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        let mods = root.join("mods");
        std::fs::create_dir_all(&mods).unwrap_or_else(|err| panic!("mkdir: {err}"));
        let source = root.join("vantage-config.jar");
        std::fs::write(&source, b"vantage-config-bytes")
            .unwrap_or_else(|err| panic!("write source: {err}"));
        let entry = install_local_config(&mods, &source)
            .unwrap_or_else(|err| panic!("install local: {err}"));
        assert_eq!(entry.slug, VANTAGE_CONFIG_SLUG);
        assert_eq!(entry.filename, VANTAGE_CONFIG_FILENAME);
        assert_eq!(entry.version, "1.11.3");
        assert_eq!(entry.sha1.len(), 40);
        assert!(mods.join(VANTAGE_CONFIG_FILENAME).is_file());
        let missing = root.join("missing.jar");
        assert!(matches!(
            install_local_config(&mods, &missing),
            Err(Error::LocalModMissing(_))
        ));
    }

    #[test]
    fn stale_vulkan_manifest_requests_refresh() {
        let entry = |slug: &str| PresetMod {
            slug: slug.to_owned(),
            version: "1".to_owned(),
            filename: format!("{slug}.jar"),
            sha1: "a".to_owned(),
        };
        let old = PresetStatus {
            preset: "performance-vulkan".to_owned(),
            active: true,
            mods: vec![entry("polydium"), entry("oneconfig"), entry("polycompose")],
        };
        assert!(performance_vulkan_needs_refresh(&old));
        let mut current_mods: Vec<PresetMod> = PERFORMANCE_VULKAN_SLUGS
            .iter()
            .map(|slug| entry(slug))
            .collect();
        current_mods.push(entry(VANTAGE_CONFIG_SLUG));
        let current = PresetStatus {
            preset: "performance-vulkan".to_owned(),
            active: true,
            mods: current_mods,
        };
        assert!(!performance_vulkan_needs_refresh(&current));
    }

    #[test]
    fn cleanup_removes_legacy_oneconfig_but_keeps_polydium_cache() {
        let root = std::env::temp_dir().join(format!(
            "vantage-oneconfig-cleanup-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        std::fs::create_dir_all(root.join(".oneconfig"))
            .unwrap_or_else(|err| panic!("mkdir .oneconfig: {err}"));
        std::fs::create_dir_all(root.join("oneconfig"))
            .unwrap_or_else(|err| panic!("mkdir oneconfig: {err}"));
        std::fs::create_dir_all(root.join("config"))
            .unwrap_or_else(|err| panic!("mkdir config: {err}"));
        std::fs::create_dir_all(root.join("polydium"))
            .unwrap_or_else(|err| panic!("mkdir polydium: {err}"));
        std::fs::write(root.join("config/oneconfig.json"), b"{}")
            .unwrap_or_else(|err| panic!("write oneconfig.json: {err}"));
        std::fs::write(root.join("config/polydium.json"), b"{}")
            .unwrap_or_else(|err| panic!("write polydium.json: {err}"));
        std::fs::write(root.join("polydium/pipelines.bin"), b"cache")
            .unwrap_or_else(|err| panic!("write polydium cache: {err}"));

        cleanup_legacy_oneconfig(&root).unwrap_or_else(|err| panic!("cleanup: {err}"));
        assert!(!root.join(".oneconfig").exists());
        assert!(!root.join("oneconfig").exists());
        assert!(!root.join("config/oneconfig.json").exists());
        assert!(root.join("config/polydium.json").is_file());
        assert!(root.join("polydium/pipelines.bin").is_file());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn preset_manifest_tracks_and_removes_owned_jars() {
        let root = std::env::temp_dir().join(format!(
            "vantage-preset-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        let mods = root.join("mods");
        std::fs::create_dir_all(&mods).unwrap_or_else(|err| panic!("mkdir: {err}"));
        std::fs::write(mods.join("sodium.jar"), b"jar")
            .unwrap_or_else(|err| panic!("write: {err}"));
        std::fs::write(mods.join("lithium.jar"), b"jar")
            .unwrap_or_else(|err| panic!("write: {err}"));
        let manifest = PresetManifest {
            schema: 1,
            preset: "performance".to_owned(),
            mods: vec![
                PresetMod {
                    slug: "sodium".to_owned(),
                    version: "1".to_owned(),
                    filename: "sodium.jar".to_owned(),
                    sha1: "a".to_owned(),
                },
                PresetMod {
                    slug: "lithium".to_owned(),
                    version: "1".to_owned(),
                    filename: "lithium.jar".to_owned(),
                    sha1: "b".to_owned(),
                },
            ],
        };
        write_manifest(&mods, &manifest).unwrap_or_else(|err| panic!("manifest: {err}"));
        let status = preset_status(&mods)
            .unwrap_or_else(|err| panic!("status: {err}"))
            .unwrap_or_else(|| panic!("missing status"));
        assert!(status.active);
        assert_eq!(status.mods.len(), 2);

        disable_preset(&mods).unwrap_or_else(|err| panic!("disable: {err}"));
        let status = preset_status(&mods)
            .unwrap_or_else(|err| panic!("status: {err}"))
            .unwrap_or_else(|| panic!("missing status"));
        assert!(!status.active);
        assert!(disabled_dir(&mods).join("sodium.jar").exists());

        remove_preset(&mods).unwrap_or_else(|err| panic!("remove: {err}"));
        assert!(
            preset_status(&mods)
                .unwrap_or_else(|err| panic!("status: {err}"))
                .is_none()
        );
        assert!(!disabled_dir(&mods).join("sodium.jar").exists());
    }

    #[test]
    fn disables_only_vulkan_jars() {
        let root = std::env::temp_dir().join(format!(
            "vantage-mods-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        let mods = root.join("mods");
        std::fs::create_dir_all(&mods).unwrap_or_else(|err| panic!("mkdir: {err}"));
        std::fs::write(mods.join("VulkanMod_1.21.4-0.5.6.jar"), b"jar")
            .unwrap_or_else(|err| panic!("write: {err}"));
        std::fs::write(mods.join("Sodium.jar"), b"jar")
            .unwrap_or_else(|err| panic!("write: {err}"));
        assert!(vulkan_installed(&mods));
        let moved = disable(&mods).unwrap_or_else(|err| panic!("disable: {err}"));
        assert_eq!(moved.len(), 1);
        assert!(!vulkan_installed(&mods));
        assert!(mods.join("Sodium.jar").exists());

        // Toggling Vulkan -> OpenGL twice must not fail on the existing copy.
        std::fs::write(mods.join("VulkanMod_1.21.4-0.5.6.jar"), b"jar")
            .unwrap_or_else(|err| panic!("write: {err}"));
        let moved = disable(&mods).unwrap_or_else(|err| panic!("disable twice: {err}"));
        assert_eq!(moved.len(), 1);
        assert!(!vulkan_installed(&mods));
    }
}
