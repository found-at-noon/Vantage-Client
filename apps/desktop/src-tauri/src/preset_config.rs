//! Installs Vantage's tuned Polydium and Sodium defaults into a new instance.
//!
//! Existing user config files are never overwritten: only missing files are
//! copied from the bundled `preset-configs` resource directory.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const CONFIG_FILES: &[&str] = &["polydium.json", "sodium-options.json"];
pub const GAME_FILES: &[&str] = &["options.txt"];
pub const LEGACY_189_CONFIG_DIR: &str = "189";

/// Previous bundled options defaults; upgraded only when a profile still has
/// this exact content (user edits are always preserved).
const LEGACY_OPTIONS_DEFAULTS: &str = "ao:true\nbiomeBlendRadius:2\nenableVsync:false\nentityDistanceScaling:1.0\nentityShadows:false\nfullscreen:false\ngraphicsPreset:\"custom\"\ninactivityFpsLimit:\"minimized\"\nmaxFps:260\nmipmapLevels:4\nparticles:2\npauseOnLostFocus:true\nrenderClouds:\"true\"\nrenderDistance:12\nsimulationDistance:12\n";

/// Copies missing preset config and game-option files without overwriting any
/// existing values. On NVIDIA systems, Polydium's buffer-storage optimization
/// is enabled for fresh default configs.
pub fn install_missing(source_dir: &Path, game_dir: &Path) -> std::io::Result<usize> {
    install_missing_for(source_dir, game_dir, gpu_is_nvidia())
}

pub fn install_missing_for(
    source_dir: &Path,
    game_dir: &Path,
    nvidia: bool,
) -> std::io::Result<usize> {
    if !source_dir.is_dir() {
        return Ok(0);
    }
    let mut written = 0usize;
    let config_dir = game_dir.join("config");
    for name in CONFIG_FILES {
        let source = source_dir.join(name);
        let dest = config_dir.join(name);
        let copied = copy_missing(&source, &dest)?;
        written += copied;
        if *name == "polydium.json" && nvidia && (copied == 1 || same_contents(&source, &dest)) {
            enable_nvidia_buffer_storage(&dest);
        }
    }
    for name in GAME_FILES {
        let source = source_dir.join(name);
        let dest = game_dir.join(name);
        let copied = copy_missing(&source, &dest)?;
        written += copied;
        if *name == "options.txt"
            && copied == 0
            && source.is_file()
            && std::fs::read_to_string(&dest).is_ok_and(|text| {
                normalize_newlines(&text) == normalize_newlines(LEGACY_OPTIONS_DEFAULTS)
            })
        {
            std::fs::copy(&source, &dest)?;
            written += 1;
        }
    }
    Ok(written)
}

/// Applies the bundled 1.8.9 Max FPS defaults by merging only known performance
/// keys into the instance's options.txt and (for Ornithe/Argentum) argentum.json.
/// Keybinds and unrelated user settings are preserved.
pub fn apply_189_performance(
    source_dir: &Path,
    game_dir: &Path,
    include_argentum: bool,
) -> std::io::Result<usize> {
    if !source_dir.is_dir() {
        return Ok(0);
    }
    let mut changed = 0usize;
    let source_options = source_dir.join("options.txt");
    if source_options.is_file() {
        let dest = game_dir.join("options.txt");
        changed += merge_key_value_file(&source_options, &dest, ':')?;
    }
    if include_argentum {
        let source_argentum = source_dir.join("argentum.json");
        if source_argentum.is_file() {
            let dest = game_dir.join("config").join("argentum.json");
            changed += merge_json_object(&source_argentum, &dest)?;
        }
    }
    Ok(changed)
}

fn merge_key_value_file(source: &Path, dest: &Path, delimiter: char) -> std::io::Result<usize> {
    let source_text = std::fs::read_to_string(source)?;
    let overrides: BTreeMap<String, String> = source_text
        .lines()
        .filter_map(|line| {
            let (key, value) = line.split_once(delimiter)?;
            Some((key.trim().to_owned(), value.trim().to_owned()))
        })
        .collect();
    if overrides.is_empty() {
        return Ok(0);
    }
    if !dest.exists() {
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(dest, &source_text)?;
        return Ok(1);
    }

    let existing = std::fs::read_to_string(dest)?;
    let eol = if existing.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut seen = BTreeSet::new();
    let mut changed = false;
    let mut output_lines = Vec::new();
    for line in existing.lines() {
        if let Some((key, value)) = line.split_once(delimiter) {
            let trimmed_key = key.trim();
            if let Some(target) = overrides.get(trimmed_key) {
                seen.insert(trimmed_key.to_owned());
                if value.trim() == target {
                    output_lines.push(line.to_owned());
                } else {
                    output_lines.push(format!("{key}:{target}"));
                    changed = true;
                }
                continue;
            }
        }
        output_lines.push(line.to_owned());
    }
    for (key, value) in &overrides {
        if !seen.contains(key) {
            output_lines.push(format!("{key}:{value}"));
            changed = true;
        }
    }
    if !changed {
        return Ok(0);
    }
    let had_trailing_newline = existing.ends_with('\n') || existing.ends_with('\r');
    let mut merged = output_lines.join(eol);
    if had_trailing_newline || !existing.is_empty() {
        merged.push_str(eol);
    }
    std::fs::write(dest, merged)?;
    Ok(1)
}

fn merge_json_object(source: &Path, dest: &Path) -> std::io::Result<usize> {
    let source_value: serde_json::Value = serde_json::from_slice(&std::fs::read(source)?)
        .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err))?;
    let Some(source_object) = source_value.as_object() else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "preset config is not a JSON object",
        ));
    };
    if !dest.exists() {
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let pretty = serde_json::to_string_pretty(&source_value)
            .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err))?;
        std::fs::write(dest, pretty)?;
        return Ok(1);
    }
    let existing = std::fs::read(dest)?;
    let mut value: serde_json::Value = serde_json::from_slice(&existing)
        .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err))?;
    let Some(object) = value.as_object_mut() else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "existing argentum.json is not a JSON object",
        ));
    };
    let mut changed = false;
    for (key, target) in source_object {
        if object.get(key) != Some(target) {
            object.insert(key.clone(), target.clone());
            changed = true;
        }
    }
    if !changed {
        return Ok(0);
    }
    let pretty = serde_json::to_string_pretty(&value)
        .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err))?;
    std::fs::write(dest, pretty)?;
    Ok(1)
}

fn normalize_newlines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

fn same_contents(left: &Path, right: &Path) -> bool {
    match (std::fs::read(left), std::fs::read(right)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

fn enable_nvidia_buffer_storage(path: &Path) {
    let Ok(bytes) = std::fs::read(path) else {
        return;
    };
    let Ok(mut value) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return;
    };
    let Some(object) = value.as_object_mut() else {
        return;
    };
    if !object.contains_key("glNvidiaBufferStorage")
        || object.get("glNvidiaBufferStorage") == Some(&serde_json::Value::Bool(true))
    {
        return;
    }
    object.insert(
        "glNvidiaBufferStorage".to_owned(),
        serde_json::Value::Bool(true),
    );
    if let Ok(pretty) = serde_json::to_string_pretty(&value) {
        let _ = std::fs::write(path, pretty);
    }
}

fn gpu_is_nvidia() -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const KEY: &str =
            r"HKLM\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
        let mut command = std::process::Command::new("reg.exe");
        command.creation_flags(0x0800_0000);
        if let Ok(output) = command
            .args(["query", KEY, "/s", "/v", "DriverDesc"])
            .output()
        {
            let text = String::from_utf8_lossy(&output.stdout);
            return text.to_ascii_lowercase().contains("nvidia");
        }
        false
    }
    #[cfg(not(windows))]
    {
        false
    }
}

fn copy_missing(source: &Path, dest: &Path) -> std::io::Result<usize> {
    if !source.is_file() || dest.exists() {
        return Ok(0);
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::copy(source, dest)?;
    Ok(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installs_only_missing_config_files() {
        let root = std::env::temp_dir().join(format!(
            "vantage-preset-config-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        let source = root.join("source");
        let game = root.join("game");
        std::fs::create_dir_all(&source).unwrap_or_else(|err| panic!("mkdir source: {err}"));
        std::fs::create_dir_all(game.join("config"))
            .unwrap_or_else(|err| panic!("mkdir game: {err}"));
        for name in CONFIG_FILES {
            std::fs::write(source.join(name), format!("default-{name}"))
                .unwrap_or_else(|err| panic!("write source: {err}"));
        }
        for name in GAME_FILES {
            std::fs::write(source.join(name), format!("default-{name}"))
                .unwrap_or_else(|err| panic!("write source: {err}"));
        }
        std::fs::write(game.join("config").join("polydium.json"), "user-values")
            .unwrap_or_else(|err| panic!("write existing: {err}"));

        let written = install_missing_for(&source, &game, false)
            .unwrap_or_else(|err| panic!("install missing: {err}"));
        assert_eq!(written, 2);
        assert_eq!(
            std::fs::read_to_string(game.join("config").join("polydium.json"))
                .unwrap_or_else(|err| panic!("read existing: {err}")),
            "user-values"
        );
        assert_eq!(
            std::fs::read_to_string(game.join("config").join("sodium-options.json"))
                .unwrap_or_else(|err| panic!("read copied: {err}")),
            "default-sodium-options.json"
        );
        assert_eq!(
            std::fs::read_to_string(game.join("options.txt"))
                .unwrap_or_else(|err| panic!("read options: {err}")),
            "default-options.txt"
        );
    }

    #[test]
    fn enables_nvidia_buffer_storage_for_default_polydium_config_only() {
        let root = std::env::temp_dir().join(format!(
            "vantage-preset-nvidia-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        let source = root.join("source");
        let game = root.join("game");
        std::fs::create_dir_all(&source).unwrap_or_else(|err| panic!("mkdir source: {err}"));
        std::fs::create_dir_all(game.join("config"))
            .unwrap_or_else(|err| panic!("mkdir game: {err}"));
        let template = r#"{"glIndirectTerrain": true, "glNvidiaBufferStorage": false}"#;
        std::fs::write(source.join("polydium.json"), template)
            .unwrap_or_else(|err| panic!("write source: {err}"));
        let custom = r#"{"glNvidiaBufferStorage": false, "user": 1}"#;
        std::fs::write(game.join("config").join("polydium.json"), custom)
            .unwrap_or_else(|err| panic!("write existing: {err}"));

        install_missing_for(&source, &game, true)
            .unwrap_or_else(|err| panic!("install missing: {err}"));
        assert_eq!(
            std::fs::read_to_string(game.join("config").join("polydium.json"))
                .unwrap_or_else(|err| panic!("read existing: {err}")),
            custom
        );

        // A fresh default copy gets the NVIDIA optimization enabled.
        let fresh = root.join("fresh");
        std::fs::create_dir_all(fresh.join("config"))
            .unwrap_or_else(|err| panic!("mkdir fresh: {err}"));
        install_missing_for(&source, &fresh, true)
            .unwrap_or_else(|err| panic!("fresh install: {err}"));
        let text = std::fs::read_to_string(fresh.join("config").join("polydium.json"))
            .unwrap_or_else(|err| panic!("read fresh: {err}"));
        let parsed: serde_json::Value =
            serde_json::from_str(&text).unwrap_or_else(|err| panic!("parse fresh: {err}"));
        assert_eq!(parsed["glNvidiaBufferStorage"], serde_json::json!(true));
    }

    #[test]
    fn applies_189_performance_defaults_preserving_custom_keys() {
        let root = std::env::temp_dir().join(format!(
            "vantage-189-perf-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        let source = root.join("source");
        let game = root.join("game");
        std::fs::create_dir_all(&source).unwrap_or_else(|err| panic!("mkdir source: {err}"));
        std::fs::create_dir_all(game.join("config"))
            .unwrap_or_else(|err| panic!("mkdir game: {err}"));
        std::fs::write(
            source.join("options.txt"),
            "renderDistance:8\nuseVbo:true\nfancyGraphics:false\nparticles:0\n",
        )
        .unwrap_or_else(|err| panic!("write source options: {err}"));
        std::fs::write(
            source.join("argentum.json"),
            r#"{"biome_blend_radius": 0, "raster_culling": true}"#,
        )
        .unwrap_or_else(|err| panic!("write source argentum: {err}"));
        std::fs::write(
            game.join("options.txt"),
            "renderDistance:32\nfancyGraphics:true\nkey_key.forward:17\ncustomKey:keep\n",
        )
        .unwrap_or_else(|err| panic!("write existing options: {err}"));
        std::fs::write(
            game.join("config").join("argentum.json"),
            r#"{"biome_blend_radius": 3, "user_key": "keep"}"#,
        )
        .unwrap_or_else(|err| panic!("write existing argentum: {err}"));

        let changed = apply_189_performance(&source, &game, true)
            .unwrap_or_else(|err| panic!("apply 189: {err}"));
        assert_eq!(changed, 2);
        let options = std::fs::read_to_string(game.join("options.txt"))
            .unwrap_or_else(|err| panic!("read options: {err}"));
        assert!(options.contains("renderDistance:8"));
        assert!(options.contains("fancyGraphics:false"));
        assert!(options.contains("useVbo:true"));
        assert!(options.contains("particles:0"));
        assert!(options.contains("key_key.forward:17"));
        assert!(options.contains("customKey:keep"));
        let argentum = std::fs::read_to_string(game.join("config").join("argentum.json"))
            .unwrap_or_else(|err| panic!("read argentum: {err}"));
        let parsed: serde_json::Value =
            serde_json::from_str(&argentum).unwrap_or_else(|err| panic!("parse argentum: {err}"));
        assert_eq!(parsed["biome_blend_radius"], serde_json::json!(0));
        assert_eq!(parsed["raster_culling"], serde_json::json!(true));
        assert_eq!(parsed["user_key"], serde_json::json!("keep"));

        // Running again is idempotent.
        assert_eq!(
            apply_189_performance(&source, &game, true)
                .unwrap_or_else(|err| panic!("reapply 189: {err}")),
            0
        );

        // VantageCore/vanilla 1.8.9 profiles skip argentum.json.
        let fresh = root.join("fresh");
        apply_189_performance(&source, &fresh, false)
            .unwrap_or_else(|err| panic!("apply fresh: {err}"));
        assert!(fresh.join("options.txt").is_file());
        assert!(!fresh.join("config").join("argentum.json").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn upgrades_only_untouched_legacy_options_defaults() {
        let root = std::env::temp_dir().join(format!(
            "vantage-preset-options-upgrade-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        let source = root.join("source");
        let game = root.join("game");
        std::fs::create_dir_all(&source).unwrap_or_else(|err| panic!("mkdir source: {err}"));
        std::fs::create_dir_all(game.join("config"))
            .unwrap_or_else(|err| panic!("mkdir game: {err}"));
        let fresh = "simulationDistance:8\nrenderClouds:\"fast\"\n";
        std::fs::write(source.join("options.txt"), fresh)
            .unwrap_or_else(|err| panic!("write source: {err}"));
        let legacy = LEGACY_OPTIONS_DEFAULTS.replace('\n', "\r\n");
        std::fs::write(game.join("options.txt"), &legacy)
            .unwrap_or_else(|err| panic!("write legacy: {err}"));
        install_missing_for(&source, &game, false).unwrap_or_else(|err| panic!("upgrade: {err}"));
        assert_eq!(
            std::fs::read_to_string(game.join("options.txt"))
                .unwrap_or_else(|err| panic!("read upgraded: {err}")),
            fresh
        );

        let custom = "simulationDistance:16\nrenderClouds:\"true\"\n";
        std::fs::write(game.join("options.txt"), custom)
            .unwrap_or_else(|err| panic!("write custom: {err}"));
        install_missing_for(&source, &game, false).unwrap_or_else(|err| panic!("preserve: {err}"));
        assert_eq!(
            std::fs::read_to_string(game.join("options.txt"))
                .unwrap_or_else(|err| panic!("read custom: {err}")),
            custom
        );
    }
}
