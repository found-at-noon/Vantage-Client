//! Installs Vantage's tuned Polydium and Sodium defaults into a new instance.
//!
//! Existing user config files are never overwritten: only missing files are
//! copied from the bundled `preset-configs` resource directory.

use std::path::Path;

pub const CONFIG_FILES: &[&str] = &["polydium.json", "sodium-options.json"];

/// Copies missing preset config files into `<game_dir>/config`.
pub fn install_missing(source_dir: &Path, game_dir: &Path) -> std::io::Result<usize> {
    if !source_dir.is_dir() {
        return Ok(0);
    }
    let config_dir = game_dir.join("config");
    let mut written = 0usize;
    for name in CONFIG_FILES {
        let source = source_dir.join(name);
        if !source.is_file() {
            continue;
        }
        let dest = config_dir.join(name);
        if dest.exists() {
            continue;
        }
        std::fs::create_dir_all(&config_dir)?;
        std::fs::copy(&source, &dest)?;
        written += 1;
    }
    Ok(written)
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
        std::fs::write(game.join("config").join("polydium.json"), "user-values")
            .unwrap_or_else(|err| panic!("write existing: {err}"));

        let written =
            install_missing(&source, &game).unwrap_or_else(|err| panic!("install missing: {err}"));
        assert_eq!(written, 1);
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
    }
}
