mod agent;
mod check_deps;
mod config_mod;
mod hud;
mod tokens;

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "xtask",
    about = "Vantage Client build, codegen, and invariant tasks"
)]
struct Cli {
    #[command(subcommand)]
    command: Task,
}

#[derive(Subcommand)]
enum Task {
    /// Compile shared/design-tokens/design-tokens.json into CSS and Rust HUD tokens.
    Tokens {
        /// Fail instead of writing if generated files are missing or stale.
        #[arg(long)]
        check: bool,
    },
    /// Build the local FPS-sampling Java agent into Tauri resources.
    Agent,
    /// Build the native in-game HUD renderer into Tauri resources.
    Hud,
    /// Build the local Vantage Config Fabric mod into Tauri resources.
    Config,
    /// Export TypeScript IPC bindings from vantage-desktop (tauri-specta).
    Bindings,
    /// Verify workspace acyclic crate boundaries and lean vantage-hud-core invariants.
    CheckDeps,
    /// Run all codegen freshness checks and dependency boundary invariants (CI gate).
    VerifyCodegen,
}

fn workspace_root() -> Result<PathBuf> {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .map(Path::to_path_buf)
        .context("xtask manifest directory must reside inside workspace root")
}

fn run_bindings(root: &Path) -> Result<()> {
    let status = Command::new("cargo")
        .current_dir(root)
        .args([
            "test",
            "-p",
            "vantage-desktop",
            "export_ts_bindings",
            "--",
            "--ignored",
            "--nocapture",
        ])
        .status()
        .context("failed to invoke cargo test for export_ts_bindings")?;

    if !status.success() {
        bail!("export_ts_bindings failed with status {status}");
    }
    Ok(())
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let root = workspace_root()?;

    match cli.command {
        Task::Tokens { check } => tokens::run(&root, check),
        Task::Agent => agent::run(&root),
        Task::Hud => hud::run(&root),
        Task::Config => config_mod::run(&root),
        Task::Bindings => run_bindings(&root),
        Task::CheckDeps => check_deps::run(&root),
        Task::VerifyCodegen => {
            tokens::run(&root, true)?;
            check_deps::run(&root)?;
            println!("verify-codegen: all generated tokens and workspace invariants are clean.");
            Ok(())
        }
    }
}
