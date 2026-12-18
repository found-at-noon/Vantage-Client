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
///   cargo run -p vantage-launch --bin vantage-install -- 1.12.2 --forge --prepare --root target/smoke-root
///   cargo run -p vantage-launch --bin vantage-install -- 1.8.9 --instance bench189 --benchmark-manual --auto-world "New World" --run --run-seconds 35 --stats-agent apps/desktop/src-tauri/resources/vantage-agent.jar --hud-lib apps/desktop/src-tauri/resources/vantage-hud-core.dll
///   cargo run -p vantage-launch --bin vantage-install -- 1.21.11 --fabric --opengl --benchmark village --run --run-seconds 130 --stats-agent apps/desktop/src-tauri/resources/vantage-agent.jar --hud-lib apps/desktop/src-tauri/resources/vantage-hud-core.dll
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
    let root = args
        .iter()
        .position(|arg| arg == "--root")
        .and_then(|index| args.get(index + 1))
        .map_or_else(Paths::default_root, std::path::PathBuf::from);
    let benchmark_scene = args
        .iter()
        .position(|arg| arg == "--benchmark")
        .and_then(|index| args.get(index + 1))
        .map(String::as_str);
    let benchmark_manual = args.iter().any(|arg| arg == "--benchmark-manual");
    if benchmark_scene.is_some() && benchmark_manual {
        anyhow::bail!("choose either --benchmark <scene> or --benchmark-manual");
    }
    let auto_world = args
        .iter()
        .position(|arg| arg == "--auto-world")
        .and_then(|index| args.get(index + 1))
        .map(String::as_str);
    if auto_world.is_some() && !benchmark_manual {
        anyhow::bail!("--auto-world requires --benchmark-manual");
    }
    let run_seconds = args
        .iter()
        .position(|arg| arg == "--run-seconds")
        .and_then(|index| args.get(index + 1))
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(25);
    let benchmark_warmup = args
        .iter()
        .position(|arg| arg == "--benchmark-warmup")
        .and_then(|index| args.get(index + 1))
        .and_then(|value| value.parse::<u64>().ok());
    let benchmark_seconds = args
        .iter()
        .position(|arg| arg == "--benchmark-seconds")
        .and_then(|index| args.get(index + 1))
        .and_then(|value| value.parse::<u64>().ok());

    let paths = Paths::new(root);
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

    let world_folder = if let Some(scene_id) = benchmark_scene {
        let scene = vantage_launch::benchmark_scene(scene_id)
            .ok_or_else(|| anyhow::anyhow!("unknown benchmark scene: {scene_id}"))?;
        if scene.world_version != version {
            anyhow::bail!(
                "benchmark scene {scene_id} requires Minecraft {}, not {version}",
                scene.world_version
            );
        }
        let worlds_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("apps")
            .join("desktop")
            .join("src-tauri")
            .join("resources")
            .join("benchmark-worlds");
        let game_dir = paths.instances_dir().join(&instance_id);
        Some(vantage_launch::install_benchmark_world(
            &worlds_dir,
            &game_dir,
            scene_id,
        )?)
    } else {
        None
    };

    let account = vantage_launch::Account {
        name: "Player".to_owned(),
        uuid: "00000000-0000-0000-0000-000000000001".to_owned(),
        access_token: "0".to_owned(),
        user_type: "legacy".to_owned(),
    };
    let mut prepared = vantage_launch::prepare(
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
            quick_play_world: world_folder.as_deref(),
            benchmark: benchmark_scene.is_some() || benchmark_manual,
            benchmark_camera: benchmark_scene,
        },
        &|progress| {
            println!("  [{}] {}", progress.phase, progress.label);
        },
    )
    .await?;

    if let Some(warmup) = benchmark_warmup {
        for arg in &mut prepared.spec.args {
            if arg.starts_with("-Dvantage.benchmark.warmup=") {
                *arg = format!("-Dvantage.benchmark.warmup={warmup}");
            }
        }
    }
    if let Some(seconds) = benchmark_seconds {
        for arg in &mut prepared.spec.args {
            if arg.starts_with("-Dvantage.benchmark.seconds=") {
                *arg = format!("-Dvantage.benchmark.seconds={seconds}");
            }
        }
    }
    if let Some(folder) = auto_world {
        prepared
            .spec
            .args
            .insert(0, format!("-Dvantage.benchmark.autoWorld={folder}"));
    }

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
        println!("spawning Minecraft for {run_seconds}s…");
        let mut command = Command::new(&prepared.spec.java);
        command
            .args(&prepared.spec.args)
            .current_dir(&prepared.spec.cwd)
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit());
        if std::env::var("ALSOFT_DRIVERS")
            .is_ok_and(|value| value.trim().eq_ignore_ascii_case("null"))
        {
            command.env_remove("ALSOFT_DRIVERS");
        }
        let mut child = command.spawn()?;
        let started = std::time::Instant::now();
        loop {
            if let Some(status) = child.try_wait()? {
                println!("smoke process exited: {status}");
                break;
            }
            if started.elapsed() >= Duration::from_secs(run_seconds) {
                println!("smoke window elapsed");
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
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
