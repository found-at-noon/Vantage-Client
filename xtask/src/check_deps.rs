use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};
use serde::Deserialize;

const FORBIDDEN_HUD_TRANSITIVE: &[&str] =
    &["tokio", "reqwest", "rusqlite", "tauri", "tauri-specta"];

const TAURI_CRATES: &[&str] = &["tauri", "tauri-build", "tauri-specta"];

#[derive(Deserialize)]
struct CargoMetadata {
    workspace_members: Vec<String>,
    packages: Vec<Package>,
    resolve: Resolve,
}

#[derive(Deserialize)]
struct Package {
    id: String,
    name: String,
}

#[derive(Deserialize)]
struct Resolve {
    nodes: Vec<ResolveNode>,
}

#[derive(Deserialize)]
struct ResolveNode {
    id: String,
    deps: Vec<NodeDep>,
}

#[derive(Deserialize)]
struct NodeDep {
    pkg: String,
    dep_kinds: Vec<DepKind>,
}

#[derive(Deserialize)]
struct DepKind {
    kind: Option<String>,
}

fn allowed_workspace_deps() -> BTreeMap<&'static str, &'static [&'static str]> {
    BTreeMap::from([
        ("vantage-core", &[][..]),
        ("vantage-store", &["vantage-core"][..]),
        ("vantage-auth", &["vantage-core"][..]),
        ("vantage-downloader", &["vantage-core"][..]),
        ("vantage-diagnostics", &["vantage-core"][..]),
        ("vantage-snapshots", &["vantage-core"][..]),
        ("vantage-ipc", &["vantage-core"][..]),
        (
            "vantage-versions",
            &["vantage-core", "vantage-downloader"][..],
        ),
        ("vantage-java", &["vantage-core", "vantage-downloader"][..]),
        (
            "vantage-loaders",
            &[
                "vantage-core",
                "vantage-downloader",
                "vantage-versions",
                "vantage-java",
            ][..],
        ),
        ("vantage-mods", &["vantage-core", "vantage-downloader"][..]),
        (
            "vantage-bundles",
            &[
                "vantage-core",
                "vantage-downloader",
                "vantage-loaders",
                "vantage-snapshots",
            ][..],
        ),
        ("vantage-hud-core", &["vantage-core", "vantage-ipc"][..]),
        (
            "vantage-launch",
            &[
                "vantage-core",
                "vantage-downloader",
                "vantage-versions",
                "vantage-java",
                "vantage-loaders",
                "vantage-mods",
            ][..],
        ),
        (
            "vantage-desktop",
            &[
                "vantage-core",
                "vantage-store",
                "vantage-auth",
                "vantage-downloader",
                "vantage-diagnostics",
                "vantage-snapshots",
                "vantage-ipc",
                "vantage-versions",
                "vantage-java",
                "vantage-loaders",
                "vantage-mods",
                "vantage-bundles",
                "vantage-launch",
            ][..],
        ),
        ("xtask", &[][..]),
    ])
}

pub fn run(root: &Path) -> Result<()> {
    let output = Command::new("cargo")
        .current_dir(root)
        .args(["metadata", "--format-version", "1"])
        .output()
        .context("failed to execute 'cargo metadata'")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("cargo metadata failed:\n{stderr}");
    }

    let meta: CargoMetadata =
        serde_json::from_slice(&output.stdout).context("failed to parse cargo metadata JSON")?;

    let id_to_name: BTreeMap<&str, &str> = meta
        .packages
        .iter()
        .map(|p| (p.id.as_str(), p.name.as_str()))
        .collect();

    let workspace_ids: BTreeSet<&str> = meta.workspace_members.iter().map(String::as_str).collect();

    let nodes_by_id: BTreeMap<&str, &ResolveNode> = meta
        .resolve
        .nodes
        .iter()
        .map(|n| (n.id.as_str(), n))
        .collect();

    let allowlist = allowed_workspace_deps();
    let mut violations: Vec<String> = Vec::new();

    for &ws_id in &workspace_ids {
        let Some(&pkg_name) = id_to_name.get(ws_id) else {
            continue;
        };
        let Some(allowed) = allowlist.get(pkg_name) else {
            violations.push(format!(
                "unregistered workspace crate '{pkg_name}' — add it to xtask/src/check_deps.rs"
            ));
            continue;
        };
        let Some(node) = nodes_by_id.get(ws_id) else {
            continue;
        };

        for dep in &node.deps {
            let is_normal = dep.dep_kinds.iter().any(|k| k.kind.is_none());
            if !is_normal {
                continue;
            }
            let Some(&dep_name) = id_to_name.get(dep.pkg.as_str()) else {
                continue;
            };

            if workspace_ids.contains(dep.pkg.as_str()) && !allowed.contains(&dep_name) {
                violations.push(format!(
                    "forbidden workspace dependency: '{pkg_name}' -> '{dep_name}' (violates acyclic DAG allowlist)"
                ));
            }

            if pkg_name != "vantage-desktop" && TAURI_CRATES.contains(&dep_name) {
                violations.push(format!(
                    "forbidden Tauri dependency in library crate: '{pkg_name}' -> '{dep_name}'"
                ));
            }
        }
    }

    if let Some(&hud_id) = workspace_ids
        .iter()
        .find(|&&id| id_to_name.get(id) == Some(&"vantage-hud-core"))
    {
        check_hud_core_transitives(hud_id, &nodes_by_id, &id_to_name, &mut violations);
    }

    if !violations.is_empty() {
        let report = violations.join("\n  - ");
        bail!("workspace dependency invariant check failed:\n  - {report}");
    }

    println!(
        "check-deps: verified {} workspace crates (acyclic DAG + lean vantage-hud-core).",
        workspace_ids.len()
    );
    Ok(())
}

fn check_hud_core_transitives(
    hud_id: &str,
    nodes_by_id: &BTreeMap<&str, &ResolveNode>,
    id_to_name: &BTreeMap<&str, &str>,
    violations: &mut Vec<String>,
) {
    let mut visited: BTreeSet<&str> = BTreeSet::new();
    let mut queue: VecDeque<&str> = VecDeque::new();
    visited.insert(hud_id);
    queue.push_back(hud_id);

    while let Some(curr) = queue.pop_front() {
        let Some(node) = nodes_by_id.get(curr) else {
            continue;
        };
        for dep in &node.deps {
            let is_normal = dep.dep_kinds.iter().any(|k| k.kind.is_none());
            if !is_normal {
                continue;
            }
            if let Some(&dep_name) = id_to_name.get(dep.pkg.as_str())
                && FORBIDDEN_HUD_TRANSITIVE.contains(&dep_name)
            {
                violations.push(format!(
                    "vantage-hud-core transitively pulls forbidden heavy runtime crate '{dep_name}'"
                ));
            }
            if visited.insert(dep.pkg.as_str()) {
                queue.push_back(dep.pkg.as_str());
            }
        }
    }
}
