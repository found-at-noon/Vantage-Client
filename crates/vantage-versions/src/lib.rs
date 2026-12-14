#![allow(clippy::missing_errors_doc, clippy::must_use_candidate)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use thiserror::Error;
use vantage_core::{McEra, UiError};

pub const VERSION_MANIFEST_URL: &str =
    "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

#[derive(Debug, Error)]
pub enum Error {
    #[error("unknown Minecraft version: {0}")]
    UnknownVersion(String),
    #[error("version manifest has no client jar")]
    MissingClient,
    #[error("invalid version manifest: {0}")]
    InvalidManifest(String),
    #[error(transparent)]
    Download(#[from] vantage_downloader::Error),
}

impl From<Error> for UiError {
    fn from(err: Error) -> Self {
        Self {
            code: "VERSION_ERROR".to_owned(),
            message: vantage_core::redact(&err.to_string()),
            remediation: Some("Refresh the version list and retry.".to_owned()),
        }
    }
}

/// Maps a Minecraft release version string into its runtime era.
#[must_use]
pub fn classify_era(version: &str) -> McEra {
    if version.starts_with("1.7")
        || version.starts_with("1.8")
        || version.starts_with("1.9")
        || version.starts_with("1.10")
        || version.starts_with("1.11")
        || version.starts_with("1.12")
    {
        McEra::LegacyPvp
    } else if version.starts_with("1.20") || version.starts_with("1.21") {
        McEra::Modern
    } else if version.starts_with("1.") {
        McEra::Classic
    } else {
        McEra::Snapshot
    }
}

// ---------------------------------------------------------------------------
// Piston Meta v2
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
pub struct VersionManifest {
    pub versions: Vec<ManifestVersion>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ManifestVersion {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    #[serde(rename = "releaseTime")]
    pub released: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionJson {
    pub id: String,
    pub main_class: String,
    #[serde(default)]
    pub assets: Option<String>,
    #[serde(default)]
    pub asset_index: Option<AssetIndexRef>,
    #[serde(default)]
    pub downloads: VersionDownloads,
    #[serde(default)]
    pub libraries: Vec<Library>,
    #[serde(default)]
    pub minecraft_arguments: Option<String>,
    #[serde(default)]
    pub arguments: Option<Arguments>,
    #[serde(default)]
    pub java_version: Option<JavaVersion>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct VersionDownloads {
    #[serde(default)]
    pub client: Option<Artifact>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Artifact {
    #[serde(default)]
    pub path: Option<String>,
    pub sha1: String,
    #[serde(default)]
    pub size: u64,
    pub url: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetIndexRef {
    pub id: String,
    pub sha1: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub total_size: u64,
    pub url: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Library {
    pub name: String,
    #[serde(default)]
    pub downloads: LibraryDownloads,
    #[serde(default)]
    pub natives: Option<BTreeMap<String, String>>,
    #[serde(default)]
    pub rules: Option<Vec<Rule>>,
    #[serde(default)]
    pub extract: Option<Extract>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct LibraryDownloads {
    #[serde(default)]
    pub artifact: Option<Artifact>,
    #[serde(default)]
    pub classifiers: Option<BTreeMap<String, Artifact>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Extract {
    #[serde(default)]
    pub exclude: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Rule {
    pub action: String,
    #[serde(default)]
    pub os: Option<OsRule>,
    #[serde(default)]
    pub features: Option<BTreeMap<String, bool>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OsRule {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub arch: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Arguments {
    #[serde(default)]
    pub game: Vec<Argument>,
    #[serde(default)]
    pub jvm: Vec<Argument>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Argument {
    Plain(String),
    Conditional {
        #[serde(default)]
        rules: Vec<Rule>,
        value: serde_json::Value,
    },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaVersion {
    pub major_version: u32,
}

impl VersionJson {
    pub fn client(&self) -> Result<&Artifact, Error> {
        self.downloads.client.as_ref().ok_or(Error::MissingClient)
    }

    /// Libraries valid for this OS (after rule evaluation).
    #[must_use]
    pub fn libraries(&self) -> Vec<&Library> {
        self.libraries
            .iter()
            .filter(|library| rules_allow(library.rules.as_deref()))
            .collect()
    }

    /// Library jars that belong on the classpath (artifacts, not natives).
    #[must_use]
    pub fn classpath(&self, libraries_dir: &Path) -> Vec<PathBuf> {
        self.libraries()
            .into_iter()
            .filter_map(|library| {
                let artifact = library.downloads.artifact.as_ref()?;
                Some(libraries_dir.join(artifact_path(library, artifact)))
            })
            .collect()
    }

    /// Native classifier jars for this OS, e.g. `natives-windows`.
    #[must_use]
    pub fn native_jars(&self, libraries_dir: &Path) -> Vec<PathBuf> {
        let os = current_os();
        self.libraries()
            .into_iter()
            .filter_map(|library| {
                let classifier = library.natives.as_ref()?.get(os)?;
                let artifact = library.downloads.classifiers.as_ref()?.get(classifier)?;
                Some(libraries_dir.join(artifact_path(library, artifact)))
            })
            .collect()
    }

    /// Extraction exclusions for native jars (normally `META-INF/`).
    #[must_use]
    pub fn native_excludes(&self) -> Vec<String> {
        self.libraries()
            .into_iter()
            .filter_map(|library| {
                library
                    .extract
                    .as_ref()
                    .map(|extract| extract.exclude.clone())
            })
            .flatten()
            .collect()
    }

    #[must_use]
    pub fn asset_index_id(&self) -> Option<&str> {
        self.asset_index
            .as_ref()
            .map(|index| index.id.as_str())
            .or(self.assets.as_deref())
    }
}

#[must_use]
pub fn artifact_path(library: &Library, artifact: &Artifact) -> PathBuf {
    artifact
        .path
        .as_ref()
        .map_or_else(|| PathBuf::from(name_to_path(&library.name)), PathBuf::from)
}

/// `com.example:artifact:1.0:natives-windows` -> `com/example/artifact/1.0/artifact-1.0-natives-windows.jar`
#[must_use]
pub fn name_to_path(name: &str) -> String {
    let mut parts = name.split(':');
    let group = parts.next().unwrap_or("unknown");
    let artifact = parts.next().unwrap_or("artifact");
    let version = parts.next().unwrap_or("0");
    let classifier = parts.next();
    let file = match classifier {
        Some(classifier) => format!("{artifact}-{version}-{classifier}.jar"),
        None => format!("{artifact}-{version}.jar"),
    };
    format!("{}/{artifact}/{version}/{file}", group.replace('.', "/"))
}

#[must_use]
pub fn current_os() -> &'static str {
    match std::env::consts::OS {
        "windows" => "windows",
        "macos" => "osx",
        other => other,
    }
}

fn current_arch() -> &'static str {
    match std::env::consts::ARCH {
        "x86" => "x86",
        "aarch64" => "arm64",
        _ => "x86_64",
    }
}

#[must_use]
pub fn rules_allow(rules: Option<&[Rule]>) -> bool {
    let Some(rules) = rules else {
        return true;
    };
    if rules.is_empty() {
        return true;
    }
    let mut allowed = false;
    for rule in rules {
        if rule_matches(rule) {
            allowed = rule.action == "allow";
        }
    }
    allowed
}

fn rule_matches(rule: &Rule) -> bool {
    if let Some(os) = &rule.os {
        if let Some(name) = &os.name
            && name != current_os()
        {
            return false;
        }
        if let Some(arch) = &os.arch
            && arch != current_arch()
        {
            return false;
        }
    }
    if let Some(features) = &rule.features
        && features.values().any(|enabled| *enabled)
    {
        // Vantage does not advertise demo mode or custom resolution features.
        return false;
    }
    true
}

pub async fn fetch_manifest(
    downloader: &vantage_downloader::Downloader,
) -> Result<VersionManifest, Error> {
    Ok(downloader.json(VERSION_MANIFEST_URL).await?)
}

pub fn find_version<'a>(
    manifest: &'a VersionManifest,
    id: &str,
) -> Result<&'a ManifestVersion, Error> {
    manifest
        .versions
        .iter()
        .find(|version| version.id == id)
        .ok_or_else(|| Error::UnknownVersion(id.to_owned()))
}

pub async fn fetch_version(
    downloader: &vantage_downloader::Downloader,
    url: &str,
) -> Result<VersionJson, Error> {
    Ok(downloader.json(url).await?)
}

// ---------------------------------------------------------------------------
// Launch arguments
// ---------------------------------------------------------------------------

pub struct LaunchContext<'a> {
    pub java: &'a Path,
    pub game_dir: &'a Path,
    pub libraries_dir: &'a Path,
    pub assets_dir: &'a Path,
    pub natives_dir: &'a Path,
    pub version_jar: &'a Path,
    pub player_name: &'a str,
    pub player_uuid: &'a str,
    pub ram_gb: u32,
    pub launcher_version: &'a str,
}

#[derive(Debug, Clone)]
pub struct LaunchSpec {
    pub java: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
}

pub fn build_launch(version: &VersionJson, ctx: &LaunchContext<'_>) -> LaunchSpec {
    let separator = if cfg!(windows) { ";" } else { ":" };
    let mut classpath: Vec<String> = version
        .classpath(ctx.libraries_dir)
        .into_iter()
        .map(|path| path.display().to_string())
        .collect();
    classpath.push(ctx.version_jar.display().to_string());
    let classpath = classpath.join(separator);

    let vars: BTreeMap<&str, String> = BTreeMap::from([
        ("auth_player_name", ctx.player_name.to_owned()),
        ("auth_uuid", ctx.player_uuid.to_owned()),
        ("auth_access_token", "0".to_owned()),
        ("user_type", "legacy".to_owned()),
        ("version_name", version.id.clone()),
        ("version_type", "release".to_owned()),
        ("game_directory", ctx.game_dir.display().to_string()),
        ("assets_root", ctx.assets_dir.display().to_string()),
        (
            "assets_index_name",
            version.asset_index_id().unwrap_or("legacy").to_owned(),
        ),
        ("natives_directory", ctx.natives_dir.display().to_string()),
        ("launcher_name", "Vantage".to_owned()),
        ("launcher_version", ctx.launcher_version.to_owned()),
        ("classpath", classpath.clone()),
        ("classpath_separator", separator.to_owned()),
        ("library_directory", ctx.libraries_dir.display().to_string()),
        ("user_properties", "{}".to_owned()),
    ]);

    let mut args = vec![format!("-Xmx{}G", ctx.ram_gb.max(1))];
    args.push("-Dminecraft.launcher.brand=Vantage".to_owned());

    let jvm_args = version
        .arguments
        .as_ref()
        .map(|arguments| resolve_arguments(&arguments.jvm, &vars))
        .unwrap_or_default();
    if jvm_args.is_empty() {
        args.push(format!("-Djava.library.path={}", ctx.natives_dir.display()));
        args.push("-cp".to_owned());
        args.push(classpath);
    } else {
        args.extend(jvm_args);
    }

    args.push(version.main_class.clone());

    let game_args = version.minecraft_arguments.as_ref().map_or_else(
        || {
            version
                .arguments
                .as_ref()
                .map(|arguments| resolve_arguments(&arguments.game, &vars))
                .unwrap_or_default()
        },
        |legacy| {
            legacy
                .split_whitespace()
                .map(|arg| substitute(arg, &vars))
                .collect()
        },
    );
    args.extend(game_args);

    LaunchSpec {
        java: ctx.java.to_path_buf(),
        args,
        cwd: ctx.game_dir.to_path_buf(),
    }
}

fn resolve_arguments(arguments: &[Argument], vars: &BTreeMap<&str, String>) -> Vec<String> {
    let mut out = Vec::new();
    for argument in arguments {
        match argument {
            Argument::Plain(value) => out.push(substitute(value, vars)),
            Argument::Conditional { rules, value } => {
                if !rules_allow(Some(rules)) {
                    continue;
                }
                match value {
                    serde_json::Value::String(text) => out.push(substitute(text, vars)),
                    serde_json::Value::Array(items) => {
                        for item in items {
                            if let Some(text) = item.as_str() {
                                out.push(substitute(text, vars));
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    out
}

fn substitute(input: &str, vars: &BTreeMap<&str, String>) -> String {
    let mut out = input.to_owned();
    for (key, value) in vars {
        out = out.replace(&format!("${{{key}}}"), value);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(json: &str) -> VersionJson {
        serde_json::from_str(json).unwrap_or_else(|err| panic!("fixture: {err}"))
    }

    #[test]
    fn classifies_eras() {
        assert_eq!(classify_era("1.8.9"), McEra::LegacyPvp);
        assert_eq!(classify_era("1.12.2"), McEra::LegacyPvp);
        assert_eq!(classify_era("1.19.4"), McEra::Classic);
        assert_eq!(classify_era("1.21.4"), McEra::Modern);
    }

    #[test]
    fn filters_libraries_by_rules() {
        let parsed = version(
            r#"{
                "id": "1.8.9", "mainClass": "net.minecraft.client.main.Main",
                "libraries": [
                    {"name": "always:one:1.0", "downloads": {"artifact": {"url": "u", "sha1": "s", "path": "always/one/1.0/one-1.0.jar"}}},
                    {"name": "other:os:1.0", "rules": [{"action": "allow", "os": {"name": "osx"}}], "downloads": {"artifact": {"url": "u", "sha1": "s"}}}
                ]
            }"#,
        );
        let libs = parsed.libraries();
        assert_eq!(libs.len(), 1);
        assert_eq!(libs[0].name, "always:one:1.0");
        assert_eq!(
            name_to_path("com.example:artifact:1.0:natives-windows"),
            "com/example/artifact/1.0/artifact-1.0-natives-windows.jar"
        );
    }

    #[test]
    fn builds_legacy_launch_arguments() {
        let parsed = version(
            r#"{
                "id": "1.8.9", "mainClass": "net.minecraft.client.main.Main",
                "minecraftArguments": "--username ${auth_player_name} --uuid ${auth_uuid} --gameDir ${game_directory} --assetsDir ${assets_root} --assetIndex ${assets_index_name}",
                "assets": "1.8",
                "libraries": []
            }"#,
        );
        let dir = Path::new("C:/vantage");
        let ctx = LaunchContext {
            java: Path::new("java.exe"),
            game_dir: dir,
            libraries_dir: dir,
            assets_dir: dir,
            natives_dir: dir,
            version_jar: Path::new("C:/vantage/1.8.9.jar"),
            player_name: "Player",
            player_uuid: "uuid-1",
            ram_gb: 4,
            launcher_version: "0.1.0",
        };
        let spec = build_launch(&parsed, &ctx);
        assert!(spec.args.iter().any(|arg| arg == "-Xmx4G"));
        assert!(spec.args.iter().any(|arg| arg == "Player"));
        assert!(
            spec.args
                .iter()
                .any(|arg| arg == "net.minecraft.client.main.Main")
        );
        assert!(spec.args.iter().any(|arg| arg == "C:/vantage"));
        assert_eq!(spec.cwd, dir);
        assert_eq!(spec.java, Path::new("java.exe"));
    }
}
