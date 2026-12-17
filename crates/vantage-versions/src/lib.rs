#![allow(clippy::missing_errors_doc, clippy::must_use_candidate)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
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
    let Some((major, minor)) = release_major_minor(version) else {
        return McEra::Snapshot;
    };
    if major > 1 || (major == 1 && minor >= 20) {
        McEra::Modern
    } else if major == 1 && (7..=12).contains(&minor) {
        McEra::LegacyPvp
    } else if major == 1 {
        McEra::Classic
    } else {
        McEra::Snapshot
    }
}

fn release_major_minor(version: &str) -> Option<(u32, u32)> {
    let core = version.split(['-', '+']).next()?.trim();
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    Some((major, minor))
}

// ---------------------------------------------------------------------------
// Piston Meta v2
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct VersionManifest {
    pub versions: Vec<ManifestVersion>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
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
    pub inherits_from: Option<String>,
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
    pub url: Option<String>,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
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
                if let Some(artifact) = library.resolved_artifact() {
                    return Some(libraries_dir.join(artifact_path(library, &artifact)));
                }
                library
                    .maven_artifact()
                    .map(|(path, _)| libraries_dir.join(path))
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

impl Library {
    /// Maven coordinates (`path`, `url`) for loader libraries that publish a
    /// top-level `url` instead of a `downloads.artifact` block.
    #[must_use]
    pub fn maven_artifact(&self) -> Option<(String, String)> {
        let base = self.url.as_ref()?;
        let path = name_to_path(&self.name);
        let url = format!("{}/{}", base.trim_end_matches('/'), path);
        Some((path, url))
    }

    /// Returns the classpath artifact for this library, synthesizing it from the
    /// Maven-style `url` + `sha1` used by Fabric/Quilt profiles when no
    /// `downloads.artifact` block is present.
    #[must_use]
    pub fn resolved_artifact(&self) -> Option<Artifact> {
        if let Some(artifact) = &self.downloads.artifact {
            return Some(artifact.clone());
        }
        let sha1 = self.sha1.clone()?;
        let (path, url) = self.maven_artifact()?;
        Some(Artifact {
            url,
            path: Some(path),
            sha1,
            size: self.size.unwrap_or(0),
        })
    }
}

/// Flattens a loader profile (`child`) on top of its parent version (`parent`).
///
/// Loader JSONs use `inheritsFrom`: libraries are combined (child overrides by
/// name), arguments are appended in parent-then-child order, and the loader's
/// `mainClass` wins. Vanilla downloads and the asset index stay on the parent.
#[must_use]
pub fn merge(parent: &VersionJson, child: &VersionJson) -> VersionJson {
    let mut libraries = parent.libraries.clone();
    for library in &child.libraries {
        if let Some(existing) = libraries.iter_mut().find(|existing| {
            library_coordinate(&existing.name) == library_coordinate(&library.name)
        }) {
            *existing = library.clone();
        } else {
            libraries.push(library.clone());
        }
    }

    let arguments = match (&parent.arguments, &child.arguments) {
        (None, None) => None,
        (Some(parent_args), None) => Some(parent_args.clone()),
        (None, Some(child_args)) => Some(child_args.clone()),
        (Some(parent_args), Some(child_args)) => Some(Arguments {
            game: parent_args
                .game
                .iter()
                .chain(child_args.game.iter())
                .cloned()
                .collect(),
            jvm: parent_args
                .jvm
                .iter()
                .chain(child_args.jvm.iter())
                .cloned()
                .collect(),
        }),
    };

    VersionJson {
        id: child.id.clone(),
        main_class: child.main_class.clone(),
        inherits_from: None,
        assets: parent.assets.clone(),
        asset_index: parent.asset_index.clone(),
        downloads: parent.downloads.clone(),
        libraries,
        minecraft_arguments: child
            .minecraft_arguments
            .clone()
            .or_else(|| parent.minecraft_arguments.clone()),
        arguments,
        java_version: child
            .java_version
            .clone()
            .or_else(|| parent.java_version.clone()),
    }
}

fn library_coordinate(name: &str) -> String {
    let (coordinates, _extension) = name.split_once('@').unwrap_or((name, ""));
    let mut parts = coordinates.split(':');
    let group = parts.next().unwrap_or("unknown");
    let artifact = parts.next().unwrap_or("artifact");
    let _version = parts.next().unwrap_or_default();
    let classifier = parts.next().unwrap_or_default();
    if classifier.is_empty() {
        format!("{group}:{artifact}")
    } else {
        format!("{group}:{artifact}:{classifier}")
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
    pub version_jar: Option<&'a Path>,
    /// Optional `-javaagent` JAR that records local frame statistics.
    pub stats_agent: Option<&'a Path>,
    /// Where the agent writes its JSON summary, when enabled.
    pub stats_file: Option<&'a Path>,
    /// Optional native HUD renderer library, layout JSON path and per-launch
    /// IPC authentication nonce.
    pub hud_lib: Option<&'a Path>,
    pub hud_layout: Option<&'a Path>,
    pub hud_nonce: Option<&'a str>,
    pub access_token: &'a str,
    pub user_type: &'a str,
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
    if let Some(version_jar) = ctx.version_jar {
        classpath.push(version_jar.display().to_string());
    }
    let classpath = classpath.join(separator);

    let vars: BTreeMap<&str, String> = BTreeMap::from([
        ("auth_player_name", ctx.player_name.to_owned()),
        ("auth_uuid", ctx.player_uuid.to_owned()),
        ("auth_access_token", ctx.access_token.to_owned()),
        ("user_type", ctx.user_type.to_owned()),
        ("clientid", String::new()),
        ("auth_xuid", String::new()),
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
    // Fabric Loader normally opens a native crash window on startup errors. Keep
    // those errors on stderr so they stream into Vantage's Console instead.
    args.push("-Dfabric.noGui=true".to_owned());
    if let Some(agent) = ctx.stats_agent {
        args.push(format!("-javaagent:{}", agent.display()));
    }
    if let Some(file) = ctx.stats_file {
        args.push(format!("-Dvantage.stats.file={}", file.display()));
    }
    if let Some(lib) = ctx.hud_lib {
        args.push(format!("-Dvantage.hud.lib={}", lib.display()));
    }
    if let Some(layout) = ctx.hud_layout {
        args.push(format!("-Dvantage.hud.layout={}", layout.display()));
    }
    if let Some(nonce) = ctx.hud_nonce {
        args.push(format!("-Dvantage.hud.nonce={nonce}"));
    }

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
        // Some loader profiles (e.g. Ornithe Gen 2) supply partial JVM args
        // without a classpath. Add the missing pieces before their flags.
        if !jvm_args
            .iter()
            .any(|arg| arg.starts_with("-Djava.library.path="))
        {
            args.push(format!("-Djava.library.path={}", ctx.natives_dir.display()));
        }
        if !jvm_args
            .iter()
            .any(|arg| arg == "-cp" || arg == "-classpath")
        {
            args.push("-cp".to_owned());
            args.push(classpath);
        }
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
        assert_eq!(classify_era("26.4"), McEra::Modern);
        assert_eq!(classify_era("24w14a"), McEra::Snapshot);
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
    fn merges_loader_profile_onto_parent() {
        let parent = version(
            r#"{
                "id": "1.21.4", "mainClass": "net.minecraft.client.main.Main",
                "assets": "19",
                "assetIndex": {"id": "19", "sha1": "index", "url": "u"},
                "arguments": {
                    "game": ["--username", "${auth_player_name}"],
                    "jvm": ["-cp", "${classpath}"]
                },
                "libraries": [
                    {"name": "com.mojang:brigadier:1.0.18", "downloads": {"artifact": {"url": "u", "sha1": "s"}}},
                    {"name": "org.ow2.asm:asm:9.6", "downloads": {"artifact": {"url": "u", "sha1": "s"}}}
                ]
            }"#,
        );
        let child = version(
            r#"{
                "id": "fabric-loader-0.16.9-1.21.4",
                "inheritsFrom": "1.21.4",
                "mainClass": "net.fabricmc.loader.impl.launch.knot.KnotClient",
                "arguments": { "jvm": ["-DFabricMcEmu=net.minecraft.client.main.Main"] },
                "libraries": [
                    {
                        "name": "net.fabricmc:fabric-loader:0.16.9",
                        "url": "https://maven.fabricmc.net/",
                        "sha1": "abc",
                        "size": 42
                    },
                    {
                        "name": "org.ow2.asm:asm:9.7.1",
                        "url": "https://maven.fabricmc.net/",
                        "sha1": "def",
                        "size": 43
                    }
                ]
            }"#,
        );

        let merged = merge(&parent, &child);
        assert_eq!(
            merged.main_class,
            "net.fabricmc.loader.impl.launch.knot.KnotClient"
        );
        assert_eq!(
            merged.asset_index.as_ref().map(|index| index.id.as_str()),
            Some("19")
        );
        assert_eq!(merged.libraries.len(), 3);
        assert!(
            merged
                .libraries
                .iter()
                .any(|library| library.name == "org.ow2.asm:asm:9.7.1")
        );
        assert!(
            !merged
                .libraries
                .iter()
                .any(|library| library.name == "org.ow2.asm:asm:9.6")
        );
        assert_eq!(
            merged.arguments.as_ref().map(|args| args.jvm.len()),
            Some(3)
        );
        assert_eq!(
            merged.arguments.as_ref().map(|args| args.game.len()),
            Some(2)
        );

        let fabric = merged
            .libraries
            .iter()
            .find(|library| library.name.starts_with("net.fabricmc"))
            .and_then(Library::resolved_artifact);
        let Some(fabric) = fabric else {
            panic!("fabric artifact missing");
        };
        assert_eq!(
            fabric.url,
            "https://maven.fabricmc.net/net/fabricmc/fabric-loader/0.16.9/fabric-loader-0.16.9.jar"
        );
    }

    #[test]
    fn legacy_loader_minecraft_arguments_override_parent_tweaker() {
        let parent = version(
            r#"{
                "id": "1.12.2", "mainClass": "net.minecraft.launchwrapper.Launch",
                "minecraftArguments": "--username ${auth_player_name} --tweakClass net.minecraft.launchwrapper.VanillaTweaker",
                "libraries": []
            }"#,
        );
        let child = version(
            r#"{
                "id": "1.12.2-forge-14.23.5.2864",
                "inheritsFrom": "1.12.2",
                "mainClass": "net.minecraft.launchwrapper.Launch",
                "minecraftArguments": "--username ${auth_player_name} --tweakClass net.minecraftforge.fml.common.launcher.FMLTweaker",
                "libraries": []
            }"#,
        );
        let merged = merge(&parent, &child);
        let args = merged.minecraft_arguments.unwrap_or_default();
        assert!(args.contains("FMLTweaker"));
        assert!(!args.contains("VanillaTweaker"));
    }

    #[test]
    fn library_coordinate_keeps_classifier_and_strips_extension() {
        assert_eq!(
            library_coordinate("net.minecraftforge:forge:1.21.4-54.1.22:universal"),
            "net.minecraftforge:forge:universal"
        );
        assert_eq!(
            library_coordinate("net.minecraftforge:forge:1.21.4-54.1.22:client"),
            "net.minecraftforge:forge:client"
        );
        assert_eq!(
            library_coordinate("com.mojang:brigadier:1.3.10"),
            "com.mojang:brigadier"
        );
        assert_eq!(
            library_coordinate("org.lwjgl:lwjgl:3.3.3:natives-windows@jar"),
            "org.lwjgl:lwjgl:natives-windows"
        );
    }

    #[test]
    fn classpath_includes_checksumless_maven_library() {
        let parsed = version(
            r#"{
                "id": "fabric-loader-0.20.1-1.21.4",
                "mainClass": "net.fabricmc.loader.impl.launch.knot.KnotClient",
                "libraries": [
                    {
                        "name": "net.fabricmc:fabric-loader:0.20.1",
                        "url": "https://maven.fabricmc.net/"
                    }
                ]
            }"#,
        );
        let paths = parsed.classpath(Path::new("libs"));
        assert_eq!(
            paths,
            vec![PathBuf::from(
                "libs/net/fabricmc/fabric-loader/0.20.1/fabric-loader-0.20.1.jar"
            )]
        );
        let library = &parsed.libraries[0];
        assert!(library.resolved_artifact().is_none());
        let (path, url) = library.maven_artifact().unwrap_or_else(|| {
            panic!("maven artifact");
        });
        assert_eq!(
            path,
            "net/fabricmc/fabric-loader/0.20.1/fabric-loader-0.20.1.jar"
        );
        assert_eq!(
            url,
            "https://maven.fabricmc.net/net/fabricmc/fabric-loader/0.20.1/fabric-loader-0.20.1.jar"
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
            version_jar: Some(Path::new("C:/vantage/1.8.9.jar")),
            stats_agent: None,
            stats_file: None,
            hud_lib: None,
            hud_layout: None,
            hud_nonce: None,
            access_token: "0",
            user_type: "legacy",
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

    #[test]
    fn injects_classpath_for_partial_jvm_profiles() {
        let parsed = version(
            r#"{
                "id": "fabric-loader-0.20.1-1.8.9-ornithe-gen2",
                "mainClass": "net.fabricmc.loader.impl.launch.knot.KnotClient",
                "minecraftArguments": "--username ${auth_player_name} --gameDir ${game_directory}",
                "arguments": {
                    "jvm": ["-Dfabric.fixPackageAccess=true", "-Dfabric.gameVersion=1.8.9"],
                    "game": []
                },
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
            version_jar: Some(Path::new("C:/vantage/1.8.9.jar")),
            stats_agent: None,
            stats_file: None,
            hud_lib: None,
            hud_layout: None,
            hud_nonce: None,
            access_token: "0",
            user_type: "legacy",
            player_name: "Player",
            player_uuid: "uuid-1",
            ram_gb: 2,
            launcher_version: "0.1.0",
        };
        let spec = build_launch(&parsed, &ctx);
        assert!(spec.args.iter().any(|arg| arg == "-cp"));
        assert!(
            spec.args
                .iter()
                .any(|arg| arg == "-Djava.library.path=C:/vantage")
        );
        assert!(spec.args.iter().any(|arg| arg == "C:/vantage/1.8.9.jar"));
        assert!(
            spec.args
                .iter()
                .any(|arg| arg == "-Dfabric.gameVersion=1.8.9")
        );
    }

    #[test]
    fn launch_args_include_stats_agent() {
        let parsed = version(
            r#"{
                "id": "1.8.9",
                "mainClass": "net.minecraft.client.main.Main",
                "minecraftArguments": "--username ${auth_player_name}",
                "assets": "1.8",
                "libraries": []
            }"#,
        );
        let dir = Path::new("C:/vantage");
        let agent = dir.join("vantage-agent.jar");
        let stats = dir.join("session.json");
        let ctx = LaunchContext {
            java: Path::new("java.exe"),
            game_dir: dir,
            libraries_dir: dir,
            assets_dir: dir,
            natives_dir: dir,
            version_jar: Some(Path::new("C:/vantage/1.8.9.jar")),
            stats_agent: Some(&agent),
            stats_file: Some(&stats),
            hud_lib: None,
            hud_layout: None,
            hud_nonce: None,
            access_token: "0",
            user_type: "legacy",
            player_name: "Player",
            player_uuid: "uuid-1",
            ram_gb: 2,
            launcher_version: "0.1.0",
        };
        let spec = build_launch(&parsed, &ctx);
        assert!(
            spec.args
                .iter()
                .any(|arg| arg == &format!("-javaagent:{}", agent.display()))
        );
        assert!(
            spec.args
                .iter()
                .any(|arg| arg == &format!("-Dvantage.stats.file={}", stats.display()))
        );
    }
}
