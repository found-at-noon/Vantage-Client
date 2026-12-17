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
const ASM_ARTIFACTS: [(&str, &str); 3] = [
    ("asm", "f0ed132a49244b042cd0e15702ab9f2ce3cc8436"),
    ("asm-tree", "3a53139787663b139de76b627fca0084ab60d32c"),
    ("asm-commons", "406c6a2225cfe1819f102a161e54cc16a5c24f75"),
];
const SOURCES: [&str; 4] = [
    "VantageAgent.java",
    "SwapTransformer.java",
    "FrameCounters.java",
    "HudBridge.java",
];

#[allow(clippy::too_many_lines)]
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

    let (javac, jar, java) = java_tools()?;
    let (asm, asm_tree, asm_commons) = asm_jars(&work)?;
    let classpath_separator = if cfg!(windows) { ";" } else { ":" };

    // Relocate ASM into the agent's own package before compiling the
    // transformer so Fabric/Forge/NeoForge can keep their own ASM untouched.
    let relocator_source = root
        .join("tools")
        .join("asm-relocator")
        .join("Relocate.java");
    let relocator_classes = work.join("relocator");
    let shaded_asm = work.join("shaded-asm");
    if relocator_classes.exists() {
        std::fs::remove_dir_all(&relocator_classes).context("clean relocator classes")?;
    }
    if shaded_asm.exists() {
        std::fs::remove_dir_all(&shaded_asm).context("clean shaded ASM")?;
    }
    std::fs::create_dir_all(&relocator_classes).context("create relocator classes")?;
    let asm_tool_cp = format!(
        "{}{sep}{}{sep}{}",
        asm.display(),
        asm_tree.display(),
        asm_commons.display(),
        sep = classpath_separator
    );
    let mut compile_relocator = Command::new(&javac);
    compile_relocator
        .arg("-cp")
        .arg(&asm_tool_cp)
        .arg("-d")
        .arg(&relocator_classes)
        .arg(&relocator_source);
    run_tool(&mut compile_relocator, "javac (asm relocator)")?;
    let relocator_cp = format!(
        "{asm_tool_cp}{sep}{}",
        relocator_classes.display(),
        sep = classpath_separator
    );
    let mut relocate = Command::new(&java);
    relocate
        .arg("-cp")
        .arg(&relocator_cp)
        .arg("Relocate")
        .arg(&asm)
        .arg(&shaded_asm);
    run_tool(&mut relocate, "java Relocate")?;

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
        .arg(&shaded_asm)
        .arg("-d")
        .arg(&classes)
        .args(&sources);
    run_tool(&mut compile, "javac")?;
    copy_dir_all(&shaded_asm, &classes).context("copy shaded ASM into agent classes")?;

    // A tiny boot-classpath JAR keeps only the counter/bridge visible to every
    // classloader. ASM stays out of the boot path and out of the global package.
    let boot_output = out_dir.join("vantage-agent-boot.jar");
    let boot_classes = [
        "dev/vantage/agent/FrameCounters.class",
        "dev/vantage/agent/FrameCounters$Snapshot.class",
        "dev/vantage/agent/FrameCounters$ServerSnapshot.class",
        "dev/vantage/agent/FrameCounters$ServerLogWatcher.class",
        "dev/vantage/agent/FrameCounters$Report.class",
        "dev/vantage/agent/FrameCounters$Flusher.class",
        "dev/vantage/agent/HudBridge.class",
        "dev/vantage/agent/HudBridge$GameStateProbe.class",
    ];
    let mut boot_package = Command::new(&jar);
    boot_package.arg("--create").arg("--file").arg(&boot_output);
    for class in boot_classes {
        boot_package.arg("-C").arg(&classes).arg(class);
    }
    run_tool(&mut boot_package, "jar --create (boot)")?;
    // Keep the counter/bridge classes exclusively in the boot JAR: Fabric's
    // Knot classloader refuses classes that also appear in the -javaagent JAR.
    for class in boot_classes {
        let _ = std::fs::remove_file(classes.join(class));
    }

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

    // Compile and run the Ornithe reflection adapter against stub classes that
    // expose the fixed Calamus field/method names, so the binding is exercised
    // without launching Minecraft.
    let selftest = work.join("selftest");
    if selftest.exists() {
        std::fs::remove_dir_all(&selftest).context("clean agent selftest classes")?;
    }
    std::fs::create_dir_all(&selftest).context("create agent selftest directory")?;
    let mut selftest_sources = vec![
        source_dir.join("HudBridge.java"),
        source_dir.join("FrameCounters.java"),
    ];
    collect_java_sources(
        &root.join("tools").join("vantage-agent").join("test"),
        &mut selftest_sources,
    )?;
    let mut compile_selftest = Command::new(&javac);
    compile_selftest
        .arg("--release")
        .arg("8")
        .arg("-Xlint:-options")
        .arg("-d")
        .arg(&selftest)
        .args(&selftest_sources);
    run_tool(&mut compile_selftest, "javac (agent selftest)")?;
    let mut run_selftest = Command::new(&java);
    run_selftest
        .arg("-cp")
        .arg(&selftest)
        .arg("dev.vantage.agent.OrnitheProbeTest");
    let selftest_output = run_tool_output(&mut run_selftest, "java (agent selftest)")?;
    if !selftest_output.is_empty() {
        println!("agent: {selftest_output}");
    }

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
    let _ = run_tool_output(command, label)?;
    Ok(())
}

fn run_tool_output(command: &mut Command, label: &str) -> Result<String> {
    let output = command
        .output()
        .with_context(|| format!("failed to run {label} (is a JDK installed?)"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("{label} failed: {}", stderr.trim());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn collect_java_sources(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    if !dir.is_dir() {
        bail!("missing Java test directory {}", dir.display());
    }
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .with_context(|| format!("read {}", dir.display()))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect_java_sources(&path, out)?;
        } else if path.extension().is_some_and(|ext| ext == "java") {
            out.push(path);
        }
    }
    Ok(())
}

fn java_tools() -> Result<(OsString, OsString, OsString)> {
    if let Ok(home) = std::env::var("JAVA_HOME") {
        let bin = PathBuf::from(home).join("bin");
        if bin.join(exe("javac")).is_file()
            && bin.join(exe("jar")).is_file()
            && bin.join(exe("java")).is_file()
        {
            return Ok((
                bin.join(exe("javac")).into_os_string(),
                bin.join(exe("jar")).into_os_string(),
                bin.join(exe("java")).into_os_string(),
            ));
        }
    }

    for home in local_jdk_homes() {
        let bin = home.join("bin");
        if bin.join(exe("javac")).is_file()
            && bin.join(exe("jar")).is_file()
            && bin.join(exe("java")).is_file()
        {
            return Ok((
                bin.join(exe("javac")).into_os_string(),
                bin.join(exe("jar")).into_os_string(),
                bin.join(exe("java")).into_os_string(),
            ));
        }
    }

    for tool in ["javac", "jar", "java"] {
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
    Ok((
        OsString::from("javac"),
        OsString::from("jar"),
        OsString::from("java"),
    ))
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

fn asm_jars(work: &Path) -> Result<(PathBuf, PathBuf, PathBuf)> {
    let mut jars = Vec::new();
    for (name, expected_sha1) in ASM_ARTIFACTS {
        let jar = if name == "asm"
            && let Ok(path) = std::env::var("VANTAGE_ASM_JAR")
        {
            let path = PathBuf::from(path);
            if !path.is_file() {
                bail!(
                    "VANTAGE_ASM_JAR points at a missing file: {}",
                    path.display()
                );
            }
            path
        } else {
            download_artifact(work, name, expected_sha1)?
        };
        jars.push(jar);
    }
    let mut iter = jars.into_iter();
    match (iter.next(), iter.next(), iter.next()) {
        (Some(asm), Some(tree), Some(commons)) => Ok((asm, tree, commons)),
        _ => unreachable!(),
    }
}

fn download_artifact(work: &Path, name: &str, expected_sha1: &str) -> Result<PathBuf> {
    let jar = work.join(format!("{name}-{ASM_VERSION}.jar"));
    if jar.is_file() && sha1(&jar)? == expected_sha1 {
        return Ok(jar);
    }
    let url = format!(
        "https://repo1.maven.org/maven2/org/ow2/asm/{name}/{ASM_VERSION}/{name}-{ASM_VERSION}.jar"
    );
    let curl = if cfg!(windows) { "curl.exe" } else { "curl" };
    let status = Command::new(curl)
        .args([
            "--location",
            "--fail",
            "--silent",
            "--show-error",
            &url,
            "--output",
        ])
        .arg(&jar)
        .status()
        .context("download Apache ASM (curl is required, or set VANTAGE_ASM_JAR)")?;
    if !status.success() {
        bail!("failed to download Apache ASM from {url}");
    }
    let actual = sha1(&jar)?;
    if actual != expected_sha1 {
        let _ = std::fs::remove_file(&jar);
        bail!("{name} checksum mismatch: expected {expected_sha1}, got {actual}");
    }
    Ok(jar)
}

fn copy_dir_all(source: &Path, destination: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(destination)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let target = destination.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir_all(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

fn sha1(path: &Path) -> Result<String> {
    let bytes = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
    let digest = Sha1::digest(bytes);
    Ok(hex::encode(digest))
}
