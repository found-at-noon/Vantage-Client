use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{Cursor, Read, Seek};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;

const MAX_METADATA_BYTES: u64 = 512 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModMetadata {
    pub filename: String,
    pub id: String,
    pub name: String,
    pub version: Option<String>,
    pub provides: Vec<String>,
    pub depends: Vec<String>,
    pub breaks: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModIssueKind {
    MissingDependency,
    VersionMismatch,
    Conflict,
    Duplicate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModIssue {
    pub kind: ModIssueKind,
    pub dependent: String,
    pub other: String,
    /// Declared version range for dependency issues, when the mod metadata supplies one.
    pub requirement: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModScan {
    pub mods: Vec<ModMetadata>,
    pub issues: Vec<ModIssue>,
}

impl ModScan {
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.issues.is_empty()
    }
}

#[derive(Debug, Clone)]
struct DepRequirement {
    id: String,
    mandatory: bool,
    side: Option<String>,
    constraint: String,
}

#[derive(Debug, Clone)]
struct BreakRequirement {
    id: String,
    constraint: String,
}

#[derive(Debug, Clone)]
struct ParsedMod {
    filename: String,
    id: String,
    name: String,
    version: Option<String>,
    provides: Vec<String>,
    depends: Vec<DepRequirement>,
    breaks: Vec<BreakRequirement>,
}

impl ParsedMod {
    fn label(&self) -> String {
        if self.name.is_empty() || self.name == self.id {
            self.id.clone()
        } else {
            format!("{} ({})", self.name, self.id)
        }
    }
}

#[derive(Debug, Deserialize)]
struct FabricMeta {
    id: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    provides: Option<Value>,
    #[serde(default)]
    depends: BTreeMap<String, Value>,
    #[serde(default)]
    breaks: BTreeMap<String, Value>,
}

#[derive(Debug, Deserialize)]
struct QuiltMeta {
    quilt_loader: QuiltLoader,
}

#[derive(Debug, Deserialize)]
struct QuiltLoader {
    id: String,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    provides: Option<Value>,
    #[serde(default)]
    depends: Vec<Value>,
}

/// Scans enabled `.jar` files in `mods_dir` and resolves declared dependencies
/// against the installed mod IDs/provides list. Unreadable or non-mod jars are
/// ignored so library jars and test fixtures do not create false errors.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn scan_mods(mods_dir: &Path) -> ModScan {
    let Ok(entries) = std::fs::read_dir(mods_dir) else {
        return ModScan::default();
    };
    let mut jars: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let path = entry.path();
            let file_name = entry.file_name().to_string_lossy().into_owned();
            (path.is_file() && file_name.to_ascii_lowercase().ends_with(".jar")).then_some(path)
        })
        .collect();
    jars.sort();

    let mut parsed = Vec::new();
    let mut nested_providers = Vec::new();
    for path in jars {
        let filename = path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let (mods, nested) = read_mod_jar(&path, &filename);
        parsed.extend(mods);
        nested_providers.extend(nested);
    }

    let mut mods = Vec::new();
    let mut providers: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut id_providers: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for nested in nested_providers {
        let nested = normalize(&nested);
        if !nested.is_empty() {
            providers.entry(nested).or_default();
        }
    }
    for (index, item) in parsed.iter().enumerate() {
        let id = normalize(&item.id);
        providers.entry(id.clone()).or_default().push(index);
        id_providers.entry(id).or_default().push(index);
        for alias in &item.provides {
            let alias = normalize(alias);
            if !alias.is_empty() {
                let entry = providers.entry(alias).or_default();
                if !entry.contains(&index) {
                    entry.push(index);
                }
            }
        }
        mods.push(ModMetadata {
            filename: item.filename.clone(),
            id: item.id.clone(),
            name: if item.name.is_empty() {
                item.id.clone()
            } else {
                item.name.clone()
            },
            version: item.version.clone(),
            provides: item.provides.clone(),
            depends: item
                .depends
                .iter()
                .filter(|dep| dep.mandatory && dep.side.as_deref() != Some("SERVER"))
                .map(|dep| dep.id.clone())
                .collect(),
            breaks: item.breaks.iter().map(|item| item.id.clone()).collect(),
        });
    }

    let mut issues = Vec::new();
    let mut seen_duplicates = BTreeSet::new();
    for (id, indexes) in &id_providers {
        if indexes.len() > 1 {
            let names: Vec<String> = indexes
                .iter()
                .map(|index| parsed[*index].filename.clone())
                .collect();
            let key = format!("{id}:{}", names.join(","));
            if seen_duplicates.insert(key) {
                issues.push(ModIssue {
                    kind: ModIssueKind::Duplicate,
                    dependent: names.first().cloned().unwrap_or_else(|| id.clone()),
                    other: names.get(1).cloned().unwrap_or_else(|| id.clone()),
                    requirement: None,
                    message: format!("Duplicate mod id '{id}' provided by {}", names.join(", ")),
                });
            }
        }
    }

    for item in &parsed {
        for dep in &item.depends {
            if !dep.mandatory || dep.side.as_deref() == Some("SERVER") {
                continue;
            }
            let dep_id = normalize(&dep.id);
            if is_platform_dependency(&dep_id) {
                continue;
            }
            let constraint = dep.constraint.trim();
            let requirement =
                (!constraint.is_empty() && constraint != "*").then(|| constraint.to_owned());
            if let Some(indexes) = providers.get(&dep_id) {
                // Nested providers (for example Fabric API modules) have no
                // standalone version; treat the bundle as satisfying the dep.
                if indexes.is_empty()
                    || requirement.as_deref().is_none_or(|range| {
                        indexes
                            .iter()
                            .any(|index| version_matches(parsed[*index].version.as_deref(), range))
                    })
                {
                    continue;
                }
                let installed: BTreeSet<&str> = indexes
                    .iter()
                    .map(|index| parsed[*index].version.as_deref().unwrap_or("unknown"))
                    .collect();
                let installed = installed.into_iter().collect::<Vec<_>>().join(", ");
                issues.push(ModIssue {
                    kind: ModIssueKind::VersionMismatch,
                    dependent: item.filename.clone(),
                    other: dep.id.clone(),
                    requirement: requirement.clone(),
                    message: format!(
                        "{} requires {} {} (installed: {})",
                        item.label(),
                        dep.id,
                        requirement.as_deref().unwrap_or("*"),
                        installed
                    ),
                });
                continue;
            }
            issues.push(ModIssue {
                kind: ModIssueKind::MissingDependency,
                dependent: item.filename.clone(),
                other: dep.id.clone(),
                requirement,
                message: format!("{} requires {} (not installed)", item.label(), dep.id),
            });
        }
        let own_id = normalize(&item.id);
        for broken in &item.breaks {
            let broken_id = normalize(&broken.id);
            if broken_id == own_id {
                continue;
            }
            let Some(indexes) = providers.get(&broken_id) else {
                continue;
            };
            let other_version = indexes
                .first()
                .and_then(|index| parsed[*index].version.as_deref());
            if !version_matches(other_version, &broken.constraint) {
                continue;
            }
            let other_name = indexes
                .first()
                .map_or(broken.id.clone(), |index| parsed[*index].label());
            issues.push(ModIssue {
                kind: ModIssueKind::Conflict,
                dependent: item.filename.clone(),
                other: broken.id.clone(),
                requirement: None,
                message: format!(
                    "{} declares incompatibility with {}",
                    item.label(),
                    other_name
                ),
            });
        }
    }

    issues.sort_by(|left, right| {
        issue_rank(left.kind)
            .cmp(&issue_rank(right.kind))
            .then_with(|| left.message.cmp(&right.message))
            .then(Ordering::Equal)
    });
    issues.dedup_by(|left, right| left.message == right.message);
    mods.sort_by(|left, right| {
        left.id
            .cmp(&right.id)
            .then(left.filename.cmp(&right.filename))
    });
    ModScan { mods, issues }
}

fn issue_rank(kind: ModIssueKind) -> u8 {
    match kind {
        ModIssueKind::MissingDependency => 0,
        ModIssueKind::VersionMismatch => 1,
        ModIssueKind::Conflict => 2,
        ModIssueKind::Duplicate => 3,
    }
}

fn normalize(value: &str) -> String {
    value.trim().to_ascii_lowercase()
}

fn is_platform_dependency(id: &str) -> bool {
    matches!(
        id,
        "minecraft"
            | "fabricloader"
            | "fabric-loader"
            | "fabric"
            | "java"
            | "forge"
            | "neoforge"
            | "quilt_loader"
            | "quilt-loader"
            | "javafml"
            | "lowcodefml"
    )
}

fn read_entry<R: Read + Seek>(archive: &mut zip::ZipArchive<R>, name: &str) -> Option<String> {
    let mut file = archive.by_name(name).ok()?;
    if file.size() > MAX_METADATA_BYTES {
        return None;
    }
    let mut text = String::new();
    file.by_ref()
        .take(MAX_METADATA_BYTES)
        .read_to_string(&mut text)
        .ok()?;
    Some(text)
}

fn nested_provider_ids<R: Read + Seek>(archive: &mut zip::ZipArchive<R>) -> Vec<String> {
    const MAX_NESTED_BYTES: u64 = 16 * 1024 * 1024;
    let names: Vec<String> = archive
        .file_names()
        .filter_map(Result::ok)
        .filter(|name| name.starts_with("META-INF/jars/") && name.ends_with(".jar"))
        .map(std::borrow::Cow::into_owned)
        .collect();
    let mut ids = Vec::new();
    for name in names {
        let Ok(mut file) = archive.by_name(&name) else {
            continue;
        };
        if file.size() > MAX_NESTED_BYTES {
            continue;
        }
        let mut bytes = Vec::new();
        if file
            .by_ref()
            .take(MAX_NESTED_BYTES)
            .read_to_end(&mut bytes)
            .is_err()
        {
            continue;
        }
        let Ok(mut nested) = zip::ZipArchive::new(Cursor::new(bytes)) else {
            continue;
        };
        if let Some(text) = read_entry(&mut nested, "fabric.mod.json")
            && let Ok(meta) = serde_json::from_str::<FabricMeta>(&text)
        {
            ids.push(meta.id);
            ids.extend(string_list(meta.provides.as_ref()));
        } else if let Some(text) = read_entry(&mut nested, "quilt.mod.json")
            && let Ok(meta) = serde_json::from_str::<QuiltMeta>(&text)
        {
            ids.push(meta.quilt_loader.id);
            ids.extend(string_list(meta.quilt_loader.provides.as_ref()));
        }
    }
    ids
}

fn read_mod_jar(path: &Path, filename: &str) -> (Vec<ParsedMod>, Vec<String>) {
    let Ok(file) = File::open(path) else {
        return (Vec::new(), Vec::new());
    };
    let Ok(mut archive) = zip::ZipArchive::new(file) else {
        return (Vec::new(), Vec::new());
    };
    let nested = nested_provider_ids(&mut archive);
    if let Some(text) = read_entry(&mut archive, "fabric.mod.json")
        && let Ok(meta) = serde_json::from_str::<FabricMeta>(&text)
    {
        let depends = meta
            .depends
            .iter()
            .map(|(id, value)| DepRequirement {
                id: id.clone(),
                mandatory: true,
                side: None,
                constraint: constraint_string(value),
            })
            .collect();
        return (
            vec![ParsedMod {
                filename: filename.to_owned(),
                id: meta.id,
                name: meta.name.unwrap_or_default(),
                version: meta.version,
                provides: string_list(meta.provides.as_ref()),
                depends,
                breaks: meta
                    .breaks
                    .into_iter()
                    .map(|(id, value)| BreakRequirement {
                        id,
                        constraint: constraint_string(&value),
                    })
                    .collect(),
            }],
            nested,
        );
    }
    if let Some(text) = read_entry(&mut archive, "quilt.mod.json")
        && let Ok(meta) = serde_json::from_str::<QuiltMeta>(&text)
    {
        let mut depends = Vec::new();
        for entry in &meta.quilt_loader.depends {
            match entry {
                Value::String(id) => depends.push(DepRequirement {
                    id: id.clone(),
                    mandatory: true,
                    side: None,
                    constraint: "*".to_owned(),
                }),
                Value::Object(map) => {
                    if let Some(id) = map.get("id").and_then(Value::as_str) {
                        let optional = map
                            .get("optional")
                            .and_then(Value::as_bool)
                            .unwrap_or(false);
                        let constraint = map
                            .get("version")
                            .map_or_else(|| "*".to_owned(), constraint_string);
                        depends.push(DepRequirement {
                            id: id.to_owned(),
                            mandatory: !optional,
                            side: None,
                            constraint,
                        });
                    }
                }
                _ => {}
            }
        }
        return (
            vec![ParsedMod {
                filename: filename.to_owned(),
                id: meta.quilt_loader.id,
                name: String::new(),
                version: meta.quilt_loader.version,
                provides: string_list(meta.quilt_loader.provides.as_ref()),
                depends,
                breaks: Vec::new(),
            }],
            nested,
        );
    }
    for toml_name in ["META-INF/neoforge.mods.toml", "META-INF/mods.toml"] {
        if let Some(text) = read_entry(&mut archive, toml_name) {
            let parsed = parse_forge_toml(&text, filename);
            if !parsed.is_empty() {
                return (parsed, nested);
            }
        }
    }
    if let Some(text) = read_entry(&mut archive, "mcmod.info") {
        let parsed = parse_mcmod_info(&text, filename);
        if !parsed.is_empty() {
            return (parsed, nested);
        }
    }
    (Vec::new(), nested)
}

fn constraint_string(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Array(items) => items
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(" "),
        _ => "*".to_owned(),
    }
}

fn parse_semver(version: &str) -> Option<(Vec<u64>, Vec<String>)> {
    let trimmed = version.trim().trim_start_matches('v');
    if trimmed.is_empty() {
        return None;
    }
    let without_build = trimmed.split('+').next()?;
    let mut prerelease_split = without_build.splitn(2, '-');
    let core = prerelease_split.next()?;
    let prerelease = prerelease_split
        .next()
        .map(|text| text.split('.').map(str::to_owned).collect())
        .unwrap_or_default();
    let mut numbers = Vec::new();
    for part in core.split('.') {
        let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
        if digits.is_empty() {
            return None;
        }
        numbers.push(digits.parse::<u64>().ok()?);
    }
    Some((numbers, prerelease))
}

fn compare_semver(left: &str, right: &str) -> Option<Ordering> {
    let (left_nums, left_pre) = parse_semver(left)?;
    let (right_nums, right_pre) = parse_semver(right)?;
    let len = left_nums.len().max(right_nums.len());
    for index in 0..len {
        let a = left_nums.get(index).copied().unwrap_or(0);
        let b = right_nums.get(index).copied().unwrap_or(0);
        if a != b {
            return Some(a.cmp(&b));
        }
    }
    match (left_pre.is_empty(), right_pre.is_empty()) {
        (true, true) => Some(Ordering::Equal),
        (true, false) => Some(Ordering::Greater),
        (false, true) => Some(Ordering::Less),
        (false, false) => Some(left_pre.cmp(&right_pre)),
    }
}

pub(crate) fn version_matches(version: Option<&str>, constraint: &str) -> bool {
    let constraint = constraint.trim();
    if constraint.is_empty() || constraint == "*" {
        return true;
    }
    let Some(version) = version else {
        return false;
    };
    if constraint.starts_with(['[', '(']) && constraint.ends_with([']', ')']) {
        let lower_inclusive = constraint.starts_with('[');
        let upper_inclusive = constraint.ends_with(']');
        let inner = &constraint[1..constraint.len() - 1];
        let mut parts = inner.split(',');
        let lower = parts.next().unwrap_or("").trim();
        let upper = parts.next().unwrap_or("").trim();
        if !lower.is_empty() {
            let Some(ordering) = compare_semver(version, lower) else {
                return false;
            };
            if ordering == Ordering::Less || (!lower_inclusive && ordering == Ordering::Equal) {
                return false;
            }
        }
        if !upper.is_empty() {
            let Some(ordering) = compare_semver(version, upper) else {
                return false;
            };
            if ordering == Ordering::Greater || (!upper_inclusive && ordering == Ordering::Equal) {
                return false;
            }
        }
        return true;
    }
    let tokens: Vec<&str> = constraint
        .split(|ch: char| ch.is_whitespace() || ch == ',')
        .filter(|token| !token.is_empty())
        .collect();
    if tokens.is_empty() {
        return true;
    }
    tokens.iter().all(|token| {
        let (operator, target) = if let Some(rest) = token.strip_prefix(">=") {
            (">=", rest)
        } else if let Some(rest) = token.strip_prefix("<=") {
            ("<=", rest)
        } else if let Some(rest) = token.strip_prefix('>') {
            (">", rest)
        } else if let Some(rest) = token.strip_prefix('<') {
            ("<", rest)
        } else if let Some(rest) = token.strip_prefix('=') {
            ("=", rest)
        } else if let Some(rest) = token.strip_prefix('~') {
            ("~", rest)
        } else if let Some(rest) = token.strip_prefix('^') {
            ("^", rest)
        } else {
            ("=", *token)
        };
        let Some(ordering) = compare_semver(version, target) else {
            return false;
        };
        match operator {
            ">=" => ordering != Ordering::Less,
            "<=" => ordering != Ordering::Greater,
            ">" => ordering == Ordering::Greater,
            "<" => ordering == Ordering::Less,
            "=" => ordering == Ordering::Equal,
            "~" => ordering != Ordering::Less && semver_prefix_matches(version, target, 2),
            "^" => ordering != Ordering::Less && semver_major_matches(version, target),
            _ => false,
        }
    })
}

fn semver_prefix_matches(version: &str, target: &str, parts: usize) -> bool {
    let (Some(version), Some(target)) = (parse_semver(version), parse_semver(target)) else {
        return false;
    };
    for (index, target_part) in target.0.iter().take(parts).enumerate() {
        if version.0.get(index).copied().unwrap_or(0) != *target_part {
            return false;
        }
    }
    true
}

fn semver_major_matches(version: &str, target: &str) -> bool {
    let (Some(version_parsed), Some(target_parsed)) = (parse_semver(version), parse_semver(target))
    else {
        return false;
    };
    let major = target_parsed.0.first().copied().unwrap_or(0);
    if major > 0 {
        version_parsed.0.first().copied().unwrap_or(0) == major
    } else if target_parsed.0.get(1).copied().unwrap_or(0) > 0 {
        version_parsed.0.first().copied().unwrap_or(0) == 0
            && version_parsed.0.get(1).copied().unwrap_or(0) == target_parsed.0[1]
    } else {
        semver_prefix_matches(version, target, 3)
    }
}

fn string_list(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::String(text)) => vec![text.clone()],
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
        _ => Vec::new(),
    }
}

#[derive(Default)]
struct TomlMod {
    id: String,
    name: String,
    version: Option<String>,
}

#[derive(Default)]
struct TomlDependency {
    mod_id: Option<String>,
    mandatory: Option<bool>,
    side: Option<String>,
    kind: Option<String>,
    version_range: Option<String>,
}

fn toml_value<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let rest = line.strip_prefix(key)?.trim_start();
    let rest = rest.strip_prefix('=')?.trim();
    Some(rest)
}

fn toml_string(line: &str, key: &str) -> Option<String> {
    let rest = toml_value(line, key)?;
    let inner = rest.strip_prefix('"')?;
    let end = inner.find('"')?;
    Some(inner[..end].to_owned())
}

fn toml_bool(line: &str, key: &str) -> Option<bool> {
    let rest = toml_value(line, key)?;
    match rest {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

#[allow(clippy::too_many_lines)]
fn parse_forge_toml(text: &str, filename: &str) -> Vec<ParsedMod> {
    let mut mods: Vec<TomlMod> = Vec::new();
    let mut deps: BTreeMap<String, Vec<DepRequirement>> = BTreeMap::new();
    let mut breaks: BTreeMap<String, Vec<BreakRequirement>> = BTreeMap::new();
    let mut in_mods = false;
    let mut current_mod: Option<TomlMod> = None;
    let mut dep_owner: Option<String> = None;
    let mut current_dep: Option<TomlDependency> = None;

    let finish_dep = |dep_owner: &mut Option<String>,
                      current_dep: &mut Option<TomlDependency>,
                      deps: &mut BTreeMap<String, Vec<DepRequirement>>,
                      breaks: &mut BTreeMap<String, Vec<BreakRequirement>>| {
        if let (Some(owner), Some(dep)) = (dep_owner.take(), current_dep.take())
            && let Some(target) = dep.mod_id
        {
            let target = target.trim().to_owned();
            if target.is_empty() {
                return;
            }
            let kind = dep.kind.unwrap_or_default().to_ascii_lowercase();
            if kind == "incompatible" {
                breaks.entry(owner).or_default().push(BreakRequirement {
                    id: target,
                    constraint: dep.version_range.unwrap_or_else(|| "*".to_owned()),
                });
                return;
            }
            let mandatory = dep.mandatory.unwrap_or(true);
            let optional_kind = matches!(kind.as_str(), "optional" | "discouraged" | "bonus");
            if mandatory && !optional_kind {
                deps.entry(owner).or_default().push(DepRequirement {
                    id: target,
                    mandatory: true,
                    side: dep.side,
                    constraint: dep.version_range.unwrap_or_else(|| "*".to_owned()),
                });
            }
        }
    };

    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix("[[") {
            finish_dep(&mut dep_owner, &mut current_dep, &mut deps, &mut breaks);
            if in_mods
                && let Some(module) = current_mod.take()
                && !module.id.trim().is_empty()
            {
                mods.push(module);
            }
            in_mods = false;
            if rest.starts_with("mods]]") {
                in_mods = true;
                current_mod = Some(TomlMod::default());
            } else if let Some(rest) = rest.strip_prefix("dependencies.") {
                let owner = rest.trim_end_matches(']').trim().trim_matches('"');
                dep_owner = Some(normalize(owner));
                current_dep = Some(TomlDependency::default());
            }
            continue;
        }
        if line.starts_with('[') {
            finish_dep(&mut dep_owner, &mut current_dep, &mut deps, &mut breaks);
            if in_mods
                && let Some(module) = current_mod.take()
                && !module.id.trim().is_empty()
            {
                mods.push(module);
            }
            in_mods = false;
            continue;
        }
        if let Some(dep) = current_dep.as_mut() {
            if let Some(value) = toml_string(line, "modId") {
                dep.mod_id = Some(value);
            } else if let Some(value) = toml_bool(line, "mandatory") {
                dep.mandatory = Some(value);
            } else if let Some(value) = toml_string(line, "side") {
                dep.side = Some(value.to_ascii_uppercase());
            } else if let Some(value) = toml_string(line, "type") {
                dep.kind = Some(value);
            } else if let Some(value) = toml_string(line, "versionRange") {
                dep.version_range = Some(value);
            }
        } else if in_mods && let Some(module) = current_mod.as_mut() {
            if let Some(value) = toml_string(line, "modId") {
                module.id = value;
            } else if let Some(value) = toml_string(line, "displayName") {
                module.name = value;
            } else if let Some(value) = toml_string(line, "version") {
                module.version = Some(value);
            }
        }
    }
    finish_dep(&mut dep_owner, &mut current_dep, &mut deps, &mut breaks);
    if in_mods
        && let Some(module) = current_mod.take()
        && !module.id.trim().is_empty()
    {
        mods.push(module);
    }

    mods.into_iter()
        .filter(|module| !module.id.trim().is_empty())
        .map(|module| {
            let key = normalize(&module.id);
            let own_deps = deps.remove(&key).unwrap_or_default();
            let own_breaks = breaks.remove(&key).unwrap_or_default();
            ParsedMod {
                filename: filename.to_owned(),
                id: module.id.clone(),
                name: if module.name.is_empty() {
                    module.id.clone()
                } else {
                    module.name
                },
                version: module.version,
                provides: Vec::new(),
                depends: own_deps,
                breaks: own_breaks,
            }
        })
        .collect()
}

fn parse_mcmod_info(text: &str, filename: &str) -> Vec<ParsedMod> {
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return Vec::new();
    };
    let entries = match &value {
        Value::Array(items) => items.clone(),
        Value::Object(map) => map
            .get("modList")
            .or_else(|| map.get("modlist"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default(),
        _ => Vec::new(),
    };
    let mut mods = Vec::new();
    for entry in entries {
        let Some(id) = entry
            .get("modid")
            .or_else(|| entry.get("modId"))
            .and_then(Value::as_str)
        else {
            continue;
        };
        let name = entry
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or(id)
            .to_owned();
        let version = entry
            .get("version")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let depends = entry
            .get("requiredMods")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .filter_map(|item| {
                        let mut parts = item.splitn(2, '@');
                        let id = parts.next().unwrap_or(item).trim().to_owned();
                        if id.is_empty() {
                            return None;
                        }
                        let constraint = parts
                            .next()
                            .map(str::trim)
                            .filter(|range| !range.is_empty())
                            .unwrap_or("*")
                            .to_owned();
                        Some(DepRequirement {
                            id,
                            mandatory: true,
                            side: None,
                            constraint,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        mods.push(ParsedMod {
            filename: filename.to_owned(),
            id: id.to_owned(),
            name,
            version,
            provides: Vec::new(),
            depends,
            breaks: Vec::new(),
        });
    }
    mods
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn write_jar(path: &Path, files: &[(&str, &str)]) {
        let file = File::create(path).unwrap_or_else(|err| panic!("create jar: {err}"));
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (name, content) in files {
            writer
                .start_file(*name, options)
                .unwrap_or_else(|err| panic!("start file: {err}"));
            writer
                .write_all(content.as_bytes())
                .unwrap_or_else(|err| panic!("write file: {err}"));
        }
        writer
            .finish()
            .unwrap_or_else(|err| panic!("finish jar: {err}"));
    }

    #[test]
    fn detects_missing_fabric_dependency_and_resolves_after_install() {
        let root =
            std::env::temp_dir().join(format!("vantage-mod-scan-fabric-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap_or_else(|err| panic!("mkdir: {err}"));
        write_jar(
            &root.join("sodium-extra.jar"),
            &[(
                "fabric.mod.json",
                r#"{"id":"sodium-extra","name":"Sodium Extra","version":"0.6.0","depends":{"minecraft":"*","fabricloader":">=0.15","sodium":">=0.6","cloth-config":">=15"}}"#,
            )],
        );
        write_jar(
            &root.join("sodium.jar"),
            &[(
                "fabric.mod.json",
                r#"{"id":"sodium","name":"Sodium","version":"0.6.13","depends":{"minecraft":"*"},"provides":["sodium-api"]}"#,
            )],
        );
        let scan = scan_mods(&root);
        assert_eq!(scan.mods.len(), 2);
        assert_eq!(scan.issues.len(), 1);
        assert_eq!(scan.issues[0].kind, ModIssueKind::MissingDependency);
        assert_eq!(scan.issues[0].other, "cloth-config");
        assert!(scan.issues[0].message.contains("Sodium Extra"));
        assert!(scan.issues[0].message.contains("cloth-config"));

        write_jar(
            &root.join("cloth-config.jar"),
            &[(
                "fabric.mod.json",
                r#"{"id":"cloth-config","name":"Cloth Config","version":"15.0.0","provides":["cloth-config2"],"depends":{"minecraft":"*"}}"#,
            )],
        );
        let scan = scan_mods(&root);
        assert_eq!(scan.issues.len(), 0);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn reports_incompatible_dependency_versions_with_the_declared_range() {
        let root =
            std::env::temp_dir().join(format!("vantage-mod-scan-mismatch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap_or_else(|err| panic!("mkdir: {err}"));
        write_jar(
            &root.join("sodium-extra.jar"),
            &[(
                "fabric.mod.json",
                r#"{"id":"sodium-extra","name":"Sodium Extra","version":"0.6.0","depends":{"minecraft":"*","sodium":">=0.7"}}"#,
            )],
        );
        write_jar(
            &root.join("sodium.jar"),
            &[(
                "fabric.mod.json",
                r#"{"id":"sodium","name":"Sodium","version":"0.6.13","depends":{"minecraft":"*"}}"#,
            )],
        );
        let scan = scan_mods(&root);
        assert_eq!(scan.issues.len(), 1);
        assert_eq!(scan.issues[0].kind, ModIssueKind::VersionMismatch);
        assert_eq!(scan.issues[0].requirement.as_deref(), Some(">=0.7"));
        assert!(scan.issues[0].message.contains(">=0.7"));
        assert!(scan.issues[0].message.contains("0.6.13"));

        write_jar(
            &root.join("sodium.jar"),
            &[(
                "fabric.mod.json",
                r#"{"id":"sodium","name":"Sodium","version":"0.7.1","depends":{"minecraft":"*"}}"#,
            )],
        );
        assert_eq!(scan_mods(&root).issues.len(), 0);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn evaluates_fabric_and_maven_version_constraints() {
        assert!(!version_matches(Some("0.141.7+1.21.11"), "<0.140.0"));
        assert!(version_matches(Some("0.139.0"), "<0.140.0"));
        assert!(!version_matches(Some("0.8.15"), "<0.8.12-beta.1"));
        assert!(version_matches(Some("0.8.10-beta.1"), "<0.8.12-beta.1"));
        assert!(version_matches(Some("1.2.0"), "*"));
        assert!(version_matches(Some("1.5.0"), "[1.0,2.0)"));
        assert!(!version_matches(Some("2.0.0"), "[1.0,2.0)"));
        assert!(!version_matches(None, "<1.0"));
    }

    #[test]
    fn detects_forge_missing_dependencies_duplicates_and_breaks() {
        let root =
            std::env::temp_dir().join(format!("vantage-mod-scan-forge-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap_or_else(|err| panic!("mkdir: {err}"));
        write_jar(
            &root.join("alpha.jar"),
            &[(
                "META-INF/mods.toml",
                "modLoader=\"javafml\"\n[[mods]]\nmodId=\"alpha\"\ndisplayName=\"Alpha\"\nversion=\"1.0\"\n[[dependencies.alpha]]\nmodId=\"missing-lib\"\nmandatory=true\nside=\"BOTH\"\n[[dependencies.alpha]]\nmodId=\"forge\"\nmandatory=true\nside=\"BOTH\"\n[[dependencies.alpha]]\nmodId=\"optional-lib\"\nmandatory=false\nside=\"BOTH\"\n",
            )],
        );
        write_jar(
            &root.join("gamma.jar"),
            &[(
                "META-INF/mods.toml",
                "modLoader=\"javafml\"\n[[mods]]\nmodId=\"gamma\"\ndisplayName=\"Gamma\"\n[[dependencies.gamma]]\nmodId=\"beta\"\nmandatory=true\ntype=\"incompatible\"\n",
            )],
        );
        write_jar(
            &root.join("beta-one.jar"),
            &[(
                "META-INF/mods.toml",
                "[[mods]]\nmodId=\"beta\"\ndisplayName=\"Beta\"\n",
            )],
        );
        write_jar(
            &root.join("beta-two.jar"),
            &[(
                "META-INF/mods.toml",
                "[[mods]]\nmodId=\"beta\"\ndisplayName=\"Beta\"\n",
            )],
        );
        write_jar(
            &root.join("broken.jar"),
            &[(
                "META-INF/mods.toml",
                "modLoader=\"javafml\"\n[[mods]]\nmodId=\"delta\"\n[[dependencies.delta]]\nmodId=\"unknown-lib\"\nmandatory=true\n",
            )],
        );
        let scan = scan_mods(&root);
        assert!(scan.issues.iter().any(|issue| {
            issue.kind == ModIssueKind::MissingDependency
                && issue.message == "Alpha (alpha) requires missing-lib (not installed)"
        }));
        assert!(scan.issues.iter().any(|issue| {
            issue.kind == ModIssueKind::Conflict
                && issue.message.contains("Gamma")
                && issue.message.contains("Beta")
        }));
        assert!(scan.issues.iter().any(|issue| {
            issue.kind == ModIssueKind::Duplicate && issue.message.contains("beta")
        }));
        assert!(
            scan.mods
                .iter()
                .all(|module| !module.depends.iter().any(|dep| dep == "optional-lib"))
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
