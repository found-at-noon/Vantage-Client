//! Installs Vantage's tuned Polydium and Sodium defaults into a new instance.
//!
//! Existing user config files are never overwritten: only missing files are
//! copied from the bundled `preset-configs` resource directory.

use std::path::Path;

pub const CONFIG_FILES: &[&str] = &["polydium.json", "sodium-options.json"];
pub const GAME_FILES: &[&str] = &["options.txt"];

/// Copies missing preset config and game-option files without overwriting any
/// existing values.
pub fn install_missing(source_dir: &Path, game_dir: &Path) -> std::io::Result<usize> {
    if !source_dir.is_dir() {
        return Ok(0);
    }
    let mut written = 0usize;
    let config_dir = game_dir.join("config");
    for name in CONFIG_FILES {
        written += copy_missing(&source_dir.join(name), &config_dir.join(name))?;
    }
    for name in GAME_FILES {
        written += copy_missing(&source_dir.join(name), &game_dir.join(name))?;
    }
    Ok(written)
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

        let written =
            install_missing(&source, &game).unwrap_or_else(|err| panic!("install missing: {err}"));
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
}
