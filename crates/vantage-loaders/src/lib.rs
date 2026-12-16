#![allow(clippy::missing_errors_doc, clippy::must_use_candidate)]

use std::path::Path;
use std::process::Command;

use serde::Deserialize;
use thiserror::Error;
use vantage_core::{LoaderKind, McEra, UiError};
use vantage_versions::{Library, VersionJson};

const FABRIC_META: &str = "https://meta.fabricmc.net/v2";
const ORNITHE_META_V3: &str = "https://meta.ornithemc.net/v3";
const NEOFORGE_MAVEN: &str = "https://maven.neoforged.net/releases/net/neoforged/neoforge";
const FORGE_MAVEN: &str = "https://maven.minecraftforge.net/net/minecraftforge/forge";

#[derive(Debug, Error)]
pub enum Error {
    #[error("loader {loader:?} is incompatible with era {era:?}")]
    IncompatibleLoader { loader: LoaderKind, era: McEra },
    #[error("Fabric has no loader builds for Minecraft {0}")]
    NoFabricLoader(String),
    #[error("Ornithe has no loader builds for Minecraft {0}")]
    NoOrnitheLoader(String),
    #[error("loader profile is missing inherited version {0}")]
    MissingInheritance(String),
    #[error("{0:?} has no installer build for Minecraft {1}")]
    NoInstaller(LoaderKind, String),
    #[error("{0:?} installer failed: {1}")]
    InstallerFailed(LoaderKind, String),
    #[error("{0:?} installer did not create a version profile")]
    InstallerProfileMissing(LoaderKind),
    #[error("could not read local version profile at {path}: {source}")]
    LocalVersion {
        path: String,
        #[source]
        source: serde_json::Error,
    },
    #[error("installer I/O error at {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error(transparent)]
    Version(#[from] vantage_versions::Error),
    #[error(transparent)]
    Java(#[from] vantage_java::Error),
    #[error(transparent)]
    Download(#[from] vantage_downloader::Error),
}

impl From<Error> for UiError {
    fn from(err: Error) -> Self {
        Self {
            code: "LOADER_ERROR".to_owned(),
            message: vantage_core::redact(&err.to_string()),
            remediation: Some("Pick a version with a supported loader build.".to_owned()),
        }
    }
}

#[derive(Debug, Deserialize)]
struct FabricLoaderEntry {
    loader: FabricLoaderInfo,
}

#[derive(Debug, Deserialize)]
struct FabricLoaderInfo {
    version: String,
    #[serde(default)]
    stable: bool,
}

#[derive(Debug, Deserialize)]
struct OrnitheGenerations {
    #[serde(rename = "stableIntermediaryGeneration")]
    stable: u32,
}

/// Computes the required Java major version for a given Minecraft version string.
#[must_use]
pub fn preflight_java_major(mc_version: &str) -> u8 {
    let era = vantage_versions::classify_era(mc_version);
    vantage_java::required_java_major(era)
}

/// Looks up the newest stable Fabric loader for a Minecraft version.
pub async fn latest_fabric_loader(
    downloader: &vantage_downloader::Downloader,
    game_version: &str,
) -> Result<String, Error> {
    let url = format!("{FABRIC_META}/versions/loader/{game_version}");
    let entries: Vec<FabricLoaderEntry> = downloader.json(&url).await?;
    entries
        .iter()
        .find(|entry| entry.loader.stable)
        .or_else(|| entries.first())
        .map(|entry| entry.loader.version.clone())
        .ok_or_else(|| Error::NoFabricLoader(game_version.to_owned()))
}

/// Fetches a Fabric loader profile and flattens it onto the vanilla parent.
///
/// `parent` is the Mojang version JSON already downloaded by the installer;
/// the returned version combines parent libraries/assets with the loader's
/// main class, JVM arguments and Maven libraries.
pub async fn fabric_version(
    downloader: &vantage_downloader::Downloader,
    parent: &VersionJson,
    game_version: &str,
    loader_version: Option<&str>,
) -> Result<VersionJson, Error> {
    let loader = match loader_version {
        Some(version) => version.to_owned(),
        None => latest_fabric_loader(downloader, game_version).await?,
    };
    let url = format!("{FABRIC_META}/versions/loader/{game_version}/{loader}/profile/json");
    let profile: VersionJson = downloader.json(&url).await?;

    if profile
        .inherits_from
        .as_deref()
        .is_some_and(|parent_id| parent_id != parent.id)
    {
        return Err(Error::MissingInheritance(parent.id.clone()));
    }

    Ok(vantage_versions::merge(parent, &profile))
}

/// Looks up the newest stable Ornithe Gen 2 Fabric loader for a legacy version.
///
/// Argentum and OSL ship `fabric.mod.json`, so they target Fabric Loader with
/// Ornithe's Calamus mappings (Gen 2), not the older `ornithe-loader` metadata.
pub async fn latest_ornithe_loader(
    downloader: &vantage_downloader::Downloader,
    game_version: &str,
) -> Result<String, Error> {
    let generation = ornithe_generation(downloader).await?;
    let url = format!("{ORNITHE_META_V3}/versions/gen{generation}/fabric-loader/{game_version}");
    let entries: Vec<FabricLoaderEntry> = downloader.json(&url).await?;
    entries
        .iter()
        .find(|entry| entry.loader.stable)
        .or_else(|| entries.first())
        .map(|entry| entry.loader.version.clone())
        .ok_or_else(|| Error::NoOrnitheLoader(game_version.to_owned()))
}

async fn ornithe_generation(downloader: &vantage_downloader::Downloader) -> Result<u32, Error> {
    let url = format!("{ORNITHE_META_V3}/versions/intermediary_generations");
    let generations: OrnitheGenerations = downloader.json(&url).await?;
    Ok(generations.stable)
}

/// Fetches an Ornithe Gen 2 Fabric profile and flattens it onto the vanilla parent.
pub async fn ornithe_version(
    downloader: &vantage_downloader::Downloader,
    parent: &VersionJson,
    game_version: &str,
    loader_version: Option<&str>,
) -> Result<VersionJson, Error> {
    let loader = match loader_version {
        Some(version) => version.to_owned(),
        None => latest_ornithe_loader(downloader, game_version).await?,
    };
    let generation = ornithe_generation(downloader).await?;
    let url = format!(
        "{ORNITHE_META_V3}/versions/gen{generation}/fabric-loader/{game_version}/{loader}/profile/json"
    );
    let mut profile: VersionJson = downloader.json(&url).await?;

    // Gen 2 also upgrades the legacy logging/Math libraries. Without these,
    // Mixin plugins compiled against modern Log4j fail on 1.8.9's 2.0-beta9.
    let upgrades_url =
        format!("{ORNITHE_META_V3}/versions/gen{generation}/libraries/{game_version}");
    let upgrades: Vec<Library> = downloader.json(&upgrades_url).await?;
    profile.libraries.extend(upgrades);

    // The Gen 2 profile inherits from `<game>-vanilla`; Vantage already has the
    // Mojang parent for `<game>`, so accept that convention and merge locally.
    if profile.inherits_from.as_deref().is_some_and(|parent_id| {
        parent_id != parent.id && !parent_id.starts_with(&format!("{}-", parent.id))
    }) {
        return Err(Error::MissingInheritance(parent.id.clone()));
    }

    Ok(vantage_versions::merge(parent, &profile))
}

/// Reads a locally installed loader version JSON.
pub fn read_local_version(versions_dir: &Path, id: &str) -> Result<VersionJson, Error> {
    let path = versions_dir.join(id).join(format!("{id}.json"));
    let bytes = std::fs::read(&path).map_err(|source| Error::Io {
        path: path.display().to_string(),
        source,
    })?;
    serde_json::from_slice(&bytes).map_err(|source| Error::LocalVersion {
        path: path.display().to_string(),
        source,
    })
}

/// Whether `NeoForge` publishes installers for this Minecraft version.
///
/// `NeoForge` moved to the `net.neoforged:neoforge` coordinate with Minecraft
/// 1.20.2. Earlier builds (including 1.20.1) live under the legacy Forge
/// coordinate and are not handled by this installer path.
#[must_use]
pub fn neoforge_supported(mc_version: &str) -> bool {
    let core = mc_version.split(['-', '+']).next().unwrap_or_default();
    let mut parts = core.split('.');
    let (Some(major), Some(minor), Some(patch)) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    let (Ok(major), Ok(minor), Ok(patch)) = (
        major.parse::<u32>(),
        minor.parse::<u32>(),
        patch.parse::<u32>(),
    ) else {
        return false;
    };
    major > 1 || (major == 1 && (minor > 20 || (minor == 20 && patch >= 2)))
}

/// Installs `NeoForge` through its official installer and returns the version id.
pub async fn install_neoforge(
    downloader: &vantage_downloader::Downloader,
    root: &Path,
    versions_dir: &Path,
    mc_version: &str,
    java: &Path,
) -> Result<String, Error> {
    let prefix = neoforge_prefix(mc_version)
        .filter(|_| neoforge_supported(mc_version))
        .ok_or_else(|| Error::NoInstaller(LoaderKind::NeoForge, mc_version.to_owned()))?;
    let metadata = downloader
        .bytes(&format!("{NEOFORGE_MAVEN}/maven-metadata.xml"))
        .await?;
    let versions = metadata_versions(&String::from_utf8_lossy(&metadata));
    let version = latest_matching(&versions, &prefix)
        .ok_or_else(|| Error::NoInstaller(LoaderKind::NeoForge, mc_version.to_owned()))?;
    let url = format!("{NEOFORGE_MAVEN}/{version}/neoforge-{version}-installer.jar");
    install_with_installer(
        downloader,
        root,
        versions_dir,
        LoaderKind::NeoForge,
        &version,
        &url,
        java,
    )
    .await
}

/// Installs Forge through its official installer and returns the version id.
pub async fn install_forge(
    downloader: &vantage_downloader::Downloader,
    root: &Path,
    versions_dir: &Path,
    mc_version: &str,
    java: &Path,
) -> Result<String, Error> {
    let prefix = format!("{mc_version}-");
    let metadata = downloader
        .bytes(&format!("{FORGE_MAVEN}/maven-metadata.xml"))
        .await?;
    let versions = metadata_versions(&String::from_utf8_lossy(&metadata));
    let version = latest_matching(&versions, &prefix)
        .ok_or_else(|| Error::NoInstaller(LoaderKind::Forge, mc_version.to_owned()))?;
    let url = format!("{FORGE_MAVEN}/{version}/forge-{version}-installer.jar");
    install_with_installer(
        downloader,
        root,
        versions_dir,
        LoaderKind::Forge,
        &version,
        &url,
        java,
    )
    .await
}

async fn install_with_installer(
    downloader: &vantage_downloader::Downloader,
    root: &Path,
    versions_dir: &Path,
    loader: LoaderKind,
    version: &str,
    url: &str,
    java: &Path,
) -> Result<String, Error> {
    let expected = expected_version(loader, version);
    if versions_dir
        .join(&expected)
        .join(format!("{expected}.json"))
        .exists()
    {
        return Ok(expected);
    }

    let cache = root.join("cache").join("installers");
    std::fs::create_dir_all(&cache).map_err(|source| Error::Io {
        path: cache.display().to_string(),
        source,
    })?;
    let installer = cache.join(url.rsplit('/').next().unwrap_or("loader-installer.jar"));
    let sha1_bytes = downloader.bytes(&format!("{url}.sha1")).await?;
    let sha1 = String::from_utf8_lossy(&sha1_bytes).trim().to_owned();
    downloader.fetch_sha1(url, &sha1, &installer).await?;

    let profiles = root.join("launcher_profiles.json");
    if !profiles.exists() {
        std::fs::write(&profiles, br#"{"profiles":{},"settings":{},"version":3}"#).map_err(
            |source| Error::Io {
                path: profiles.display().to_string(),
                source,
            },
        )?;
    }

    let output = Command::new(java)
        .arg("-jar")
        .arg(&installer)
        .arg("--installClient")
        .arg(root)
        .current_dir(root)
        .output()
        .map_err(|source| Error::Io {
            path: java.display().to_string(),
            source,
        })?;
    if !output.status.success() {
        let details = format!(
            "{} {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        return Err(Error::InstallerFailed(
            loader,
            details.chars().take(600).collect(),
        ));
    }

    if versions_dir
        .join(&expected)
        .join(format!("{expected}.json"))
        .exists()
    {
        return Ok(expected);
    }

    if let Ok(entries) = std::fs::read_dir(versions_dir) {
        for entry in entries.filter_map(Result::ok) {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.contains(version)
                && name.to_ascii_lowercase().contains("forge")
                && entry.path().join(format!("{name}.json")).exists()
            {
                return Ok(name);
            }
        }
    }
    Err(Error::InstallerProfileMissing(loader))
}

fn expected_version(loader: LoaderKind, version: &str) -> String {
    match loader {
        LoaderKind::NeoForge => format!("neoforge-{version}"),
        LoaderKind::Forge => {
            let (mc, build) = version.split_once('-').unwrap_or(("", version));
            format!("{mc}-forge-{build}")
        }
        _ => version.to_owned(),
    }
}

fn neoforge_prefix(mc_version: &str) -> Option<String> {
    let mut parts = mc_version.split('.');
    let _major = parts.next()?;
    let minor = parts.next()?;
    let patch = parts.next()?;
    Some(format!("{minor}.{patch}."))
}

fn metadata_versions(xml: &str) -> Vec<String> {
    xml.split("<version>")
        .skip(1)
        .filter_map(|chunk| chunk.split("</version>").next())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .collect()
}

fn latest_matching(versions: &[String], prefix: &str) -> Option<String> {
    versions
        .iter()
        .rev()
        .find(|version| {
            version.starts_with(prefix) && !version.contains("beta") && !version.contains("pre")
        })
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn era_runtime_matrix() {
        assert_eq!(preflight_java_major("1.8.9"), 8);
        assert_eq!(preflight_java_major("1.19.4"), 17);
        assert_eq!(preflight_java_major("1.21.4"), 21);
    }

    #[test]
    fn neoforge_starts_at_1_20_2() {
        assert!(!neoforge_supported("1.20.1"));
        assert!(!neoforge_supported("1.20"));
        assert!(neoforge_supported("1.20.2"));
        assert!(neoforge_supported("1.21.4"));
        assert!(neoforge_supported("1.21.4-pre1"));
        assert!(!neoforge_supported("1.8.9"));
    }

    #[test]
    fn installer_version_ids_match_profiles() {
        assert_eq!(
            expected_version(LoaderKind::NeoForge, "21.4.161"),
            "neoforge-21.4.161"
        );
        assert_eq!(
            expected_version(LoaderKind::Forge, "1.21.4-54.1.22"),
            "1.21.4-forge-54.1.22"
        );
        assert_eq!(
            expected_version(LoaderKind::Forge, "1.12.2-14.23.5.2860"),
            "1.12.2-forge-14.23.5.2860"
        );
    }

    #[test]
    fn latest_matching_skips_prereleases() {
        let versions = vec![
            "1.21.4-53.0.0".to_owned(),
            "1.21.4-54.1.22".to_owned(),
            "1.21.5-55.0.1".to_owned(),
        ];
        assert_eq!(
            latest_matching(&versions, "1.21.4-").as_deref(),
            Some("1.21.4-54.1.22")
        );

        let prereleases = vec!["21.4.161-beta".to_owned(), "21.4.160".to_owned()];
        assert_eq!(
            latest_matching(&prereleases, "21.4.").as_deref(),
            Some("21.4.160")
        );
    }
}
