#![allow(clippy::missing_errors_doc, clippy::must_use_candidate)]

use serde::Deserialize;
use thiserror::Error;
use vantage_core::{LoaderKind, McEra, UiError};
use vantage_versions::{Library, VersionJson};

const FABRIC_META: &str = "https://meta.fabricmc.net/v2";
const ORNITHE_META_V3: &str = "https://meta.ornithemc.net/v3";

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn era_runtime_matrix() {
        assert_eq!(preflight_java_major("1.8.9"), 8);
        assert_eq!(preflight_java_major("1.19.4"), 17);
        assert_eq!(preflight_java_major("1.21.4"), 21);
    }
}
