//! Builds Vantage's local Fabric configuration compatibility mod.
//!
//! The small JAR supplies Polydium's required `oneconfigv1` surface and
//! persists its toggles to `config/polydium.json` without shipping `OneConfig` or
//! `PolyCompose`. Like the FPS agent, it is built from source at development and
//! bundle time rather than committed as a binary.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};

pub fn run(root: &Path) -> Result<()> {
    let work = root.join("target").join("vantage-config");
    let classes = work.join("classes");
    let out_dir = root
        .join("apps")
        .join("desktop")
        .join("src-tauri")
        .join("resources");
    std::fs::create_dir_all(&out_dir).context("create Tauri resources directory")?;
    let output = out_dir.join("vantage-config.jar");

    let source_root = root.join("tools").join("vantage-config").join("src");
    let resource_root = root.join("tools").join("vantage-config").join("resources");
    let sources = collect_java_sources(&source_root)?;
    if sources.is_empty() {
        bail!(
            "no Vantage Config Java sources found under {}",
            source_root.display()
        );
    }

    if classes.exists() {
        std::fs::remove_dir_all(&classes).context("clean Vantage Config classes")?;
    }
    std::fs::create_dir_all(&classes).context("create Vantage Config classes directory")?;

    let (javac, jar) = java_tools()?;
    let mut compile = Command::new(&javac);
    compile
        .arg("--release")
        .arg("21")
        .arg("-Xlint:all")
        .arg("-d")
        .arg(&classes)
        .args(&sources);
    run_tool(&mut compile, "javac (vantage-config)")?;

    copy_resources(&resource_root, &classes)?;

    let mut package = Command::new(&jar);
    package
        .arg("--create")
        .arg("--file")
        .arg(&output)
        .arg("-C")
        .arg(&classes)
        .arg(".");
    run_tool(&mut package, "jar --create (vantage-config)")?;

    let bytes = std::fs::metadata(&output)
        .with_context(|| format!("config jar missing at {}", output.display()))?
        .len();
    println!("config: built {} ({} bytes)", output.display(), bytes);
    Ok(())
}

fn collect_java_sources(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(current) = pending.pop() {
        let entries = std::fs::read_dir(&current)
            .with_context(|| format!("read directory {}", current.display()))?;
        for entry in entries {
            let path = entry?.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|ext| ext == "java") {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}

fn copy_resources(from: &Path, to: &Path) -> Result<()> {
    if !from.is_dir() {
        return Ok(());
    }
    for entry in std::fs::read_dir(from).with_context(|| format!("read {}", from.display()))? {
        let entry = entry?;
        let src = entry.path();
        let dest = to.join(entry.file_name());
        if src.is_dir() {
            std::fs::create_dir_all(&dest).with_context(|| format!("create {}", dest.display()))?;
            copy_resources(&src, &dest)?;
        } else {
            std::fs::copy(&src, &dest)
                .with_context(|| format!("copy {} to {}", src.display(), dest.display()))?;
        }
    }
    Ok(())
}

fn run_tool(command: &mut Command, label: &str) -> Result<()> {
    let output = command
        .output()
        .with_context(|| format!("failed to run {label} (is a JDK installed?)"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("{label} failed: {}", stderr.trim());
    }
    Ok(())
}

fn java_tools() -> Result<(OsString, OsString)> {
    if let Ok(home) = std::env::var("JAVA_HOME") {
        let bin = PathBuf::from(home).join("bin");
        if bin.join(exe("javac")).is_file() && bin.join(exe("jar")).is_file() {
            return Ok((
                bin.join(exe("javac")).into_os_string(),
                bin.join(exe("jar")).into_os_string(),
            ));
        }
    }

    for home in local_jdk_homes() {
        let bin = home.join("bin");
        if bin.join(exe("javac")).is_file() && bin.join(exe("jar")).is_file() {
            return Ok((
                bin.join(exe("javac")).into_os_string(),
                bin.join(exe("jar")).into_os_string(),
            ));
        }
    }

    for tool in ["javac", "jar"] {
        let probe = Command::new(tool)
            .arg(if tool == "javac" {
                "-version"
            } else {
                "--version"
            })
            .output();
        if probe.is_err() {
            bail!("no JDK found: set JAVA_HOME or install Temurin JDK 21+ to build Vantage Config");
        }
    }
    Ok((OsString::from("javac"), OsString::from("jar")))
}

fn exe(tool: &str) -> String {
    if cfg!(windows) {
        format!("{tool}.exe")
    } else {
        tool.to_owned()
    }
}

fn local_jdk_homes() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        roots.push(PathBuf::from(local).join("java"));
    }
    if let Ok(home) = std::env::var("USERPROFILE") {
        roots.push(PathBuf::from(home).join(".jdks"));
    }
    if let Ok(home) = std::env::var("HOME") {
        roots.push(PathBuf::from(home).join(".jdks"));
    }
    roots.push(PathBuf::from("/usr/lib/jvm"));

    let mut homes = Vec::new();
    for root in roots {
        let Ok(entries) = std::fs::read_dir(root) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if path.is_dir() && path.join("bin").join(exe("javac")).is_file() {
                homes.push(path);
            }
        }
    }
    homes.sort();
    homes.reverse();
    homes
}
