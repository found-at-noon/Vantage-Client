#![allow(clippy::missing_errors_doc, clippy::must_use_candidate)]

//! Modrinth-backed mod resolution and instance mod-folder management.
//!
//! The first consumer is `VulkanMod`: a Fabric renderer replacement that gives
//! modern Minecraft a Vulkan path. Vantage never bundles mod jars; jars are
//! downloaded on an explicit launch into the profile's `mods` folder and
//! SHA-1 verified.

use std::path::{Path, PathBuf};

use serde::Deserialize;
use thiserror::Error;
use vantage_core::{LoaderKind, RendererPreference, UiError};

const MODRINTH: &str = "https://api.modrinth.com/v2";
const VULKANMOD_SLUG: &str = "vulkanmod";
const VULKANMOD_PREFIX: &str = "VulkanMod";
const VULKANMOD_MIN: (u32, u32, u32) = (1, 18, 2);

#[derive(Debug, Error)]
pub enum Error {
    #[error("VulkanMod has no build for Minecraft {mc_version} on {loader:?}")]
    NoBuild {
        mc_version: String,
        loader: LoaderKind,
    },
    #[error("VulkanMod is not available for this version or loader")]
    Unsupported,
    #[error("Vulkan is not available on this system (no Vulkan loader found)")]
    NoRuntime,
    #[error("refusing unsafe mod filename: {0}")]
    UnsafeFilename(String),
    #[error("mod download error: {0}")]
    Download(#[from] vantage_downloader::Error),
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
    pub name: String,
    pub version: String,
    pub filename: String,
    pub url: String,
    pub sha1: String,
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
    let loader_key = match loader {
        LoaderKind::Quilt => "quilt",
        _ => "fabric",
    };
    let url = format!(
        "{MODRINTH}/project/{VULKANMOD_SLUG}/version?game_versions=%5B%22{mc_version}%22%5D&loaders=%5B%22{loader_key}%22%5D"
    );
    let entries: Vec<ModrinthVersion> = downloader.json(&url).await?;
    entries
        .into_iter()
        .find(|entry| {
            entry
                .game_versions
                .iter()
                .any(|version| version == mc_version)
                && entry.loaders.iter().any(|name| name == loader_key)
        })
        .and_then(|entry| {
            let file = entry
                .files
                .iter()
                .find(|file| file.primary)
                .or_else(|| entry.files.first())?;
            let sha1 = file.hashes.sha1.clone()?;
            Some(ModBuild {
                name: format!("VulkanMod {}", entry.version_number),
                version: entry.version_number,
                filename: file.filename.clone(),
                url: file.url.clone(),
                sha1,
            })
        })
        .ok_or_else(|| Error::NoBuild {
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
