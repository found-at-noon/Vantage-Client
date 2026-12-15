//! Builds the native in-game HUD renderer (`vantage-hud-core` cdylib) into the
//! Tauri resources directory.

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};

const OUTPUT_NAME: &str = "vantage-hud-core.dll";

pub fn run(root: &Path) -> Result<()> {
    let status = Command::new("cargo")
        .current_dir(root)
        .args(["build", "-p", "vantage-hud-core", "--release"])
        .status()
        .context("failed to invoke cargo build for vantage-hud-core")?;
    if !status.success() {
        bail!("vantage-hud-core build failed with status {status}");
    }

    let built_name = if cfg!(windows) {
        "vantage_hud_core.dll"
    } else if cfg!(target_os = "macos") {
        "libvantage_hud_core.dylib"
    } else {
        "libvantage_hud_core.so"
    };
    let source = root.join("target").join("release").join(built_name);
    let out_dir = root
        .join("apps")
        .join("desktop")
        .join("src-tauri")
        .join("resources");
    std::fs::create_dir_all(&out_dir).context("create Tauri resources directory")?;
    let destination = out_dir.join(OUTPUT_NAME);
    std::fs::copy(&source, &destination)
        .with_context(|| format!("copy {} to {}", source.display(), destination.display()))?;
    let bytes = std::fs::metadata(&destination)?.len();
    println!("hud: built {} ({} bytes)", destination.display(), bytes);
    Ok(())
}
