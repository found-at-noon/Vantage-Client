//! Builds the local frame-sampling Java agent.
//!
//! The agent is a tiny JAR that instruments the LWJGL buffer-swap call and
//! writes per-session FPS statistics next to the instance. It is built at
//! development/bundle time instead of being committed, and it needs a JDK
//! (`JAVA_HOME`, `PATH`, or a standard local install) plus one HTTP fetch of
//! Apache ASM (or `VANTAGE_ASM_JAR` for offline builds).

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use sha1::{Digest, Sha1};

const ASM_VERSION: &str = "9.7.1";
const ASM_URL: &str = "https://repo1.maven.org/maven2/org/ow2/asm/asm/9.7.1/asm-9.7.1.jar";
const ASM_SHA1: &str = "f0ed132a49244b042cd0e15702ab9f2ce3cc8436";
const SOURCES: [&str; 4] = [
    "VantageAgent.java",
    "SwapTransformer.java",
    "FrameCounters.java",
    "HudBridge.java",
];

pub fn run(root: &Path) -> Result<()> {
    let work = root.join("target").join("agent");
    let classes = work.join("classes");
    std::fs::create_dir_all(&classes).context("create agent work directory")?;
    let out_dir = root
        .join("apps")
        .join("desktop")
        .join("src-tauri")
        .join("resources");
    std::fs::create_dir_all(&out_dir).context("create Tauri resources directory")?;
    let output = out_dir.join("vantage-agent.jar");

    let (javac, jar) = java_tools()?;
    let asm = asm_jar(&work)?;

    let source_dir = root
        .join("tools")
        .join("vantage-agent")
        .join("src")
        .join("dev")
        .join("vantage")
        .join("agent");
    let sources: Vec<PathBuf> = SOURCES.iter().map(|name| source_dir.join(name)).collect();
    for source in &sources {
        if !source.is_file() {
            bail!("missing agent source {}", source.display());
        }
    }

    if classes.exists() {
        std::fs::remove_dir_all(&classes).context("clean agent classes")?;
    }
    std::fs::create_dir_all(&classes).context("recreate agent classes")?;

    let mut compile = Command::new(&javac);
    compile
        .arg("--release")
        .arg("8")
        .arg("-Xlint:-options")
        .arg("-cp")
        .arg(&asm)
        .arg("-d")
        .arg(&classes)
        .args(&sources);
    run_tool(&mut compile, "javac")?;

    // A tiny boot-classpath JAR keeps only the counter visible to every
    // classloader. ASM must not leak to the boot path where ModLauncher keeps
    // its own (newer) version.
    let boot_output = out_dir.join("vantage-agent-boot.jar");
    let boot_classes = [
        "dev/vantage/agent/FrameCounters.class",
        "dev/vantage/agent/FrameCounters$Snapshot.class",
        "dev/vantage/agent/FrameCounters$Report.class",
        "dev/vantage/agent/FrameCounters$Flusher.class",
        "dev/vantage/agent/HudBridge.class",
    ];
    let mut boot_package = Command::new(&jar);
    boot_package.arg("--create").arg("--file").arg(&boot_output);
    for class in boot_classes {
        boot_package.arg("-C").arg(&classes).arg(class);
    }
    run_tool(&mut boot_package, "jar --create (boot)")?;

    let mut extract = Command::new(&jar);
    extract
        .arg("--extract")
        .arg("--file")
        .arg(&asm)
        .current_dir(&classes);
    run_tool(&mut extract, "jar --extract")?;
    let _ = std::fs::remove_dir_all(classes.join("META-INF"));
    let _ = std::fs::remove_file(classes.join("module-info.class"));

    let manifest = work.join("MANIFEST.MF");
    std::fs::write(
        &manifest,
        "Manifest-Version: 1.0\r\nPremain-Class: dev.vantage.agent.VantageAgent\r\nCan-Retransform-Classes: true\r\n\r\n",
    )
    .context("write agent manifest")?;

    let mut package = Command::new(&jar);
    package
        .arg("--create")
        .arg("--file")
        .arg(&output)
        .arg("--manifest")
        .arg(&manifest)
        .arg("-C")
        .arg(&classes)
        .arg(".");
    run_tool(&mut package, "jar --create")?;

    let bytes = std::fs::metadata(&output)
        .with_context(|| format!("agent jar missing at {}", output.display()))?
        .len();
    let boot_bytes = std::fs::metadata(&boot_output)
        .with_context(|| format!("boot agent jar missing at {}", boot_output.display()))?
        .len();
    println!(
        "agent: built {} ({} bytes) + {} ({} bytes, ASM {ASM_VERSION})",
        output.display(),
        bytes,
        boot_output.display(),
        boot_bytes
    );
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
            bail!(
                "no JDK found: set JAVA_HOME or install Temurin JDK 17+ to build the stats agent"
            );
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

fn asm_jar(work: &Path) -> Result<PathBuf> {
    if let Ok(path) = std::env::var("VANTAGE_ASM_JAR") {
        let path = PathBuf::from(path);
        if !path.is_file() {
            bail!(
                "VANTAGE_ASM_JAR points at a missing file: {}",
                path.display()
            );
        }
        return Ok(path);
    }

    let jar = work.join(format!("asm-{ASM_VERSION}.jar"));
    if jar.is_file() && sha1(&jar)? == ASM_SHA1 {
        return Ok(jar);
    }

    let curl = if cfg!(windows) { "curl.exe" } else { "curl" };
    let status = Command::new(curl)
        .args([
            "--location",
            "--fail",
            "--silent",
            "--show-error",
            ASM_URL,
            "--output",
        ])
        .arg(&jar)
        .status()
        .context("download Apache ASM (curl is required, or set VANTAGE_ASM_JAR)")?;
    if !status.success() {
        bail!("failed to download Apache ASM from {ASM_URL}");
    }

    let actual = sha1(&jar)?;
    if actual != ASM_SHA1 {
        let _ = std::fs::remove_file(&jar);
        bail!("ASM checksum mismatch: expected {ASM_SHA1}, got {actual}");
    }
    Ok(jar)
}

fn sha1(path: &Path) -> Result<String> {
    let bytes = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
    let digest = Sha1::digest(bytes);
    Ok(hex::encode(digest))
}
