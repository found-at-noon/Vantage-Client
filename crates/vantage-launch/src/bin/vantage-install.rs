use anyhow::Result;
use std::process::{Command, Stdio};
use std::time::Duration;
use vantage_core::{LoaderKind, RendererPreference};
use vantage_downloader::Downloader;
use vantage_launch::Paths;

/// Contributor tool:
///   cargo run -p vantage-launch --bin vantage-install -- 1.8.9
///   cargo run -p vantage-launch --bin vantage-install -- 1.8.9 --prepare
///   cargo run -p vantage-launch --bin vantage-install -- 1.8.9 --run
///   cargo run -p vantage-launch --bin vantage-install -- 1.21.4 --fabric --performance --run
///   cargo run -p vantage-launch --bin vantage-install -- 1.8.9 --ornithe --argentum --run
///   cargo run -p vantage-launch --bin vantage-install -- 1.21.4 --neoforge --run
///   cargo run -p vantage-launch --bin vantage-install -- 1.8.9 --run --stats-agent target/agent/vantage-agent.jar
#[tokio::main]
#[allow(clippy::too_many_lines)]
async fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let version = args.get(1).cloned().unwrap_or_else(|| "1.8.9".to_owned());
    let prepare = args.iter().any(|arg| arg == "--prepare" || arg == "--run");
    let run = args.iter().any(|arg| arg == "--run");
    let loader = if args.iter().any(|arg| arg == "--ornithe") {
        LoaderKind::Ornithe
    } else if args.iter().any(|arg| arg == "--fabric") {
        LoaderKind::Fabric
    } else if args.iter().any(|arg| arg == "--neoforge") {
        LoaderKind::NeoForge
    } else if args.iter().any(|arg| arg == "--forge") {
        LoaderKind::Forge
    } else {
        LoaderKind::Vanilla
    };
    let performance = args.iter().any(|arg| arg == "--performance");
    let argentum = args.iter().any(|arg| arg == "--argentum");
    let renderer = if performance || args.iter().any(|arg| arg == "--opengl") {
        RendererPreference::Opengl
    } else if args.iter().any(|arg| arg == "--vulkan") {
        RendererPreference::Vulkan
    } else {
        RendererPreference::Auto
    };
    let stats_agent = args
        .iter()
        .position(|arg| arg == "--stats-agent")
        .and_then(|index| args.get(index + 1))
        .map(std::path::PathBuf::from);
    let hud_lib = args
        .iter()
        .position(|arg| arg == "--hud-lib")
        .and_then(|index| args.get(index + 1))
        .map(std::path::PathBuf::from);
    let hud_layout = args
        .iter()
        .position(|arg| arg == "--hud-layout")
        .and_then(|index| args.get(index + 1))
        .map(std::path::PathBuf::from);
    let hud_nonce = args
        .iter()
        .position(|arg| arg == "--hud-nonce")
        .and_then(|index| args.get(index + 1))
        .cloned();
    let instance_id = args
        .iter()
        .position(|arg| arg == "--instance")
        .and_then(|index| args.get(index + 1))
        .cloned()
        .unwrap_or_else(|| "smoke".to_owned());

    let paths = Paths::new(Paths::default_root());
    println!("vantage-install {version}");
    println!("  data: {}", paths.root().display());

    let downloader = Downloader::new(paths.cache_dir())?;
    let installed = vantage_launch::install(&downloader, &paths, &version, &|progress| {
        if progress.done == progress.total || progress.done % 25 == 0 {
            println!(
                "  [{}] {:>4}/{:<4} {}",
                progress.phase, progress.done, progress.total, progress.label
            );
        }
    })
    .await?;

    println!(
        "installed {} ({} files, assets index {})",
        installed.version.id,
        installed.files,
        installed.version.asset_index_id().unwrap_or("none")
    );

    if !prepare {
        return Ok(());
    }

    if performance || argentum {
        install_preset(&downloader, &paths, &version, performance, argentum).await?;
    }

    let account = vantage_launch::Account {
        name: "Player".to_owned(),
        uuid: "00000000-0000-0000-0000-000000000001".to_owned(),
        access_token: "0".to_owned(),
        user_type: "legacy".to_owned(),
    };
    let prepared = vantage_launch::prepare(
        &downloader,
        &paths,
        &vantage_launch::LaunchRequest {
            instance_id: &instance_id,
            version_id: &version,
            ram_gb: 2,
            loader,
            renderer,
            account: &account,
            launcher_version: "0.1.0",
            stats_agent: stats_agent.as_deref(),
            config_mod: None,
            hud_lib: hud_lib.as_deref(),
            hud_layout: hud_layout.as_deref(),
            hud_nonce: hud_nonce.as_deref(),
        },
        &|progress| {
            println!("  [{}] {}", progress.phase, progress.label);
        },
    )
    .await?;

    println!("java: {}", prepared.spec.java.display());
    println!(
        "renderer: {:?} ({})",
        prepared.renderer.renderer, prepared.renderer.detail
    );
    println!("cwd:  {}", prepared.spec.cwd.display());
    println!("args:");
    for arg in &prepared.spec.args {
        println!("  {arg}");
    }

    if run {
        println!("spawning Minecraft for 25s…");
        let mut child = Command::new(&prepared.spec.java)
            .env("ALSOFT_DRIVERS", "null")
            .args(&prepared.spec.args)
            .current_dir(&prepared.spec.cwd)
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .spawn()?;
        tokio::time::sleep(Duration::from_secs(25)).await;
        let _ = child.kill();
        let _ = child.wait();
        println!("smoke window elapsed");
    }

    Ok(())
}

async fn install_preset(
    downloader: &Downloader,
    paths: &Paths,
    version: &str,
    performance: bool,
    argentum: bool,
) -> Result<()> {
    let mods = paths.instances_dir().join("smoke").join("mods");
    let manifest = if argentum {
        vantage_mods::ensure_argentum(downloader, &mods, version).await?
    } else if performance {
        vantage_mods::ensure_performance(downloader, &mods, version).await?
    } else {
        return Ok(());
    };
    println!(
        "{} preset: {} mods ({})",
        manifest.preset,
        manifest.mods.len(),
        manifest
            .mods
            .iter()
            .map(|item| item.slug.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    );
    Ok(())
}
