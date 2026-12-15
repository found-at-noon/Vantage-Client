#![allow(clippy::missing_errors_doc, clippy::must_use_candidate)]

use std::path::{Path, PathBuf};

use serde::Deserialize;
use thiserror::Error;
use vantage_core::{LoaderKind, McEra, UiError};

const ADOPTIUM: &str = "https://api.adoptium.net/v3";

#[derive(Debug, Error)]
pub enum Error {
    #[error("missing required Java {major} runtime")]
    MissingRuntime { major: u8 },
    #[error("Adoptium returned no package for Java {0}")]
    NoPackage(u32),
    #[error("Java binary not found after extracting into {0}")]
    BinaryMissing(String),
    #[error("zip error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("java I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Download(#[from] vantage_downloader::Error),
}

impl From<Error> for UiError {
    fn from(err: Error) -> Self {
        Self {
            code: "JAVA_ERROR".to_owned(),
            message: vantage_core::redact(&err.to_string()),
            remediation: Some("Let Vantage auto-provision the isolated Temurin JRE.".to_owned()),
        }
    }
}

/// Returns the isolated Adoptium Temurin major JRE version required for an era.
#[must_use]
pub const fn required_java_major(era: McEra) -> u8 {
    match era {
        McEra::LegacyPvp => 8,
        McEra::Classic => 17,
        McEra::Modern | McEra::Snapshot => 21,
    }
}

/// Returns the preferred Java major for a version and loader.
///
/// Modern Fabric/Quilt profiles on 1.21.11+ use Temurin 25 so compact object
/// headers and G1 tuning are available. Ornithe stays on 25 for Argentum's
/// `JAVA_25` Mixin config. Other loaders follow the era requirement and any
/// newer `javaVersion` from the version profile.
#[must_use]
pub fn preferred_java_major(era: McEra, mc_version: &str, loader: LoaderKind) -> u8 {
    if loader == LoaderKind::Ornithe {
        return 25;
    }
    if matches!(loader, LoaderKind::Fabric | LoaderKind::Quilt)
        && release_tuple(mc_version).is_some_and(|version| version >= (1, 21, 11))
    {
        return 25;
    }
    required_java_major(era)
}

fn release_tuple(version: &str) -> Option<(u32, u32, u32)> {
    let core = version.split(['-', '+']).next()?.trim();
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next().and_then(|part| part.parse().ok()).unwrap_or(0);
    Some((major, minor, patch))
}

/// Marketing-friendly runtime label used in the Preflight pill and inspector.
#[must_use]
pub const fn runtime_label(era: McEra) -> &'static str {
    runtime_label_for_major(required_java_major(era))
}

/// Runtime label for a resolved JVM major (loader overrides included).
#[must_use]
pub const fn runtime_label_for_major(major: u8) -> &'static str {
    match major {
        8 => "Temurin 8",
        17 => "Temurin 17",
        21 => "Temurin 21",
        25 => "Temurin 25",
        _ => "Temurin",
    }
}

#[derive(Debug, Deserialize)]
struct Release {
    binary: Binary,
}

#[derive(Debug, Deserialize)]
struct Binary {
    #[serde(default)]
    package: Option<Package>,
}

#[derive(Debug, Deserialize)]
struct Package {
    link: String,
    checksum: String,
    name: String,
}

/// True when the isolated runtime for `major` is already provisioned.
#[must_use]
pub fn is_installed(root: &Path, major: u32) -> bool {
    find_java(&root.join(format!("temurin-{major}"))).is_some()
}

/// Ensures `java/<major>` exists and returns the path to its launcher binary.
pub async fn ensure(
    downloader: &vantage_downloader::Downloader,
    root: &Path,
    major: u32,
) -> Result<PathBuf, Error> {
    let target = root.join(format!("temurin-{major}"));
    if let Some(java) = find_java(&target) {
        return Ok(java);
    }

    let os = match std::env::consts::OS {
        "macos" => "mac",
        other => other,
    };
    let arch = match std::env::consts::ARCH {
        "x86" => "x86",
        "aarch64" => "aarch64",
        _ => "x64",
    };
    let url = format!(
        "{ADOPTIUM}/assets/latest/{major}/hotspot?architecture={arch}&image_type=jdk&os={os}&vendor=eclipse"
    );
    let releases: Vec<Release> = downloader.json(&url).await?;
    let package = releases
        .first()
        .and_then(|release| release.binary.package.as_ref())
        .ok_or(Error::NoPackage(major))?;

    let archive = root.join(format!("temurin-{major}-{}.zip", package.name));
    downloader
        .fetch_sha256(&package.link, &package.checksum, &archive)
        .await?;

    std::fs::create_dir_all(&target)?;
    extract_zip(&archive, &target)?;
    let _ = std::fs::remove_file(&archive);

    find_java(&target).ok_or_else(|| Error::BinaryMissing(target.display().to_string()))
}

fn extract_zip(archive: &Path, dest: &Path) -> Result<(), Error> {
    let file = std::fs::File::open(archive)?;
    let mut zip = zip::ZipArchive::new(file)?;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index)?;
        let Some(name) = entry.enclosed_name() else {
            continue;
        };
        let out = dest.join(name);
        if entry.is_dir() {
            std::fs::create_dir_all(&out)?;
            continue;
        }
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut file = std::fs::File::create(&out)?;
        std::io::copy(&mut entry, &mut file)?;
    }
    Ok(())
}

fn find_java(root: &Path) -> Option<PathBuf> {
    let exe = if cfg!(windows) { "java.exe" } else { "java" };
    let direct = root.join("bin").join(exe);
    if direct.is_file() {
        return Some(direct);
    }
    find_below(root, exe, 4)
}

fn find_below(dir: &Path, exe: &str, depth: u8) -> Option<PathBuf> {
    if depth == 0 {
        return None;
    }
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let candidate = path.join("bin").join(exe);
            if candidate.is_file() {
                return Some(candidate);
            }
            if let Some(found) = find_below(&path, exe, depth - 1) {
                return Some(found);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn era_runtime_matrix() {
        assert_eq!(required_java_major(McEra::LegacyPvp), 8);
        assert_eq!(required_java_major(McEra::Classic), 17);
        assert_eq!(required_java_major(McEra::Modern), 21);
        assert_eq!(runtime_label(McEra::Modern), "Temurin 21");
    }

    #[test]
    fn modern_fabric_uses_java_25_from_1_21_11() {
        assert_eq!(
            preferred_java_major(McEra::Modern, "1.21.11", LoaderKind::Fabric),
            25
        );
        assert_eq!(
            preferred_java_major(McEra::Modern, "1.21.10", LoaderKind::Fabric),
            21
        );
        assert_eq!(
            preferred_java_major(McEra::Modern, "1.21.11", LoaderKind::Quilt),
            25
        );
        assert_eq!(
            preferred_java_major(McEra::Modern, "1.21.11", LoaderKind::Vanilla),
            21
        );
        assert_eq!(
            preferred_java_major(McEra::Modern, "26.1", LoaderKind::Fabric),
            25
        );
        assert_eq!(
            preferred_java_major(McEra::LegacyPvp, "1.8.9", LoaderKind::Ornithe),
            25
        );
        assert_eq!(
            preferred_java_major(McEra::LegacyPvp, "1.8.9", LoaderKind::Fabric),
            8
        );
    }
}
