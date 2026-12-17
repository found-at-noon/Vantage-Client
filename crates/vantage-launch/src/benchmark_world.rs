//! Official Vantage Performance Lab world templates.
//!
//! The templates are small fixed-seed, naturally generated saves shipped as zip
//! resources for 1.20.4, 1.21.4 and 1.21.11. They are sliced to compact core
//! chunks from normal vanilla world generation (plains village seed 123456789,
//! warm-ocean coral reef seed 13579, cherry grove and flower meadow seed
//! 123456789), with frozen gamerules and natural entities frozen in place
//! (`NoAI`/`NoGravity`). Each benchmark launch installs a fresh copy into the
//! instance's `saves` folder so runs start identically. Older versions without
//! quick-play support, including 1.8.9, use the manual timed-scene flow.

use std::path::{Component, Path};

use crate::Error;

/// Folder name inside the instance `saves` directory and the quick-play target.
pub const BENCHMARK_WORLD_FOLDER: &str = "Vantage Benchmark";
const MARKER_FILE: &str = ".vantage-benchmark-world";

/// A selectable official benchmark scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BenchmarkScene {
    pub id: &'static str,
    pub name: &'static str,
    pub tagline: &'static str,
    pub detail: &'static str,
    /// The Minecraft version the world template was generated for.
    pub world_version: &'static str,
}

pub const BENCHMARK_SCENES: &[BenchmarkScene] = &[
    BenchmarkScene {
        id: "village",
        name: "Plains Village",
        tagline: "Natural plains village",
        detail: "A naturally generated plains village with villagers, cats, an iron golem and livestock.",
        world_version: "1.21.11",
    },
    BenchmarkScene {
        id: "reef",
        name: "Coral Reef",
        tagline: "Natural coral reef",
        detail: "A naturally generated warm-ocean coral reef with coral gardens, sea pickles, kelp and seagrass.",
        world_version: "1.21.11",
    },
    BenchmarkScene {
        id: "cherry",
        name: "Cherry Grove",
        tagline: "Natural cherry grove",
        detail: "A naturally generated cherry grove with blossom canopy, pink petals and hillside terrain.",
        world_version: "1.21.11",
    },
    BenchmarkScene {
        id: "meadow",
        name: "Flower Meadow",
        tagline: "Natural flower meadow",
        detail: "A naturally generated flower meadow with flowers, grasses, trees and grazing animals.",
        world_version: "1.21.11",
    },
    BenchmarkScene {
        id: "village-1214",
        name: "Plains Village",
        tagline: "Natural plains village",
        detail: "A naturally generated plains village with villagers, cats, an iron golem and livestock.",
        world_version: "1.21.4",
    },
    BenchmarkScene {
        id: "reef-1214",
        name: "Coral Reef",
        tagline: "Natural coral reef",
        detail: "A naturally generated warm-ocean coral reef with coral gardens, sea pickles, kelp and seagrass.",
        world_version: "1.21.4",
    },
    BenchmarkScene {
        id: "cherry-1214",
        name: "Cherry Grove",
        tagline: "Natural cherry grove",
        detail: "A naturally generated cherry grove with blossom canopy, pink petals and hillside terrain.",
        world_version: "1.21.4",
    },
    BenchmarkScene {
        id: "meadow-1214",
        name: "Flower Meadow",
        tagline: "Natural flower meadow",
        detail: "A naturally generated flower meadow with flowers, grasses, trees and grazing animals.",
        world_version: "1.21.4",
    },
    BenchmarkScene {
        id: "village-1204",
        name: "Plains Village",
        tagline: "Natural plains village",
        detail: "A naturally generated plains village with villagers, cats, an iron golem and livestock.",
        world_version: "1.20.4",
    },
    BenchmarkScene {
        id: "reef-1204",
        name: "Coral Reef",
        tagline: "Natural coral reef",
        detail: "A naturally generated warm-ocean coral reef with coral gardens, sea pickles, kelp and seagrass.",
        world_version: "1.20.4",
    },
    BenchmarkScene {
        id: "cherry-1204",
        name: "Cherry Grove",
        tagline: "Natural cherry grove",
        detail: "A naturally generated cherry grove with blossom canopy, pink petals and hillside terrain.",
        world_version: "1.20.4",
    },
    BenchmarkScene {
        id: "meadow-1204",
        name: "Flower Meadow",
        tagline: "Natural flower meadow",
        detail: "A naturally generated flower meadow with flowers, grasses, trees and grazing animals.",
        world_version: "1.20.4",
    },
];

#[must_use]
pub fn benchmark_scene(id: &str) -> Option<&'static BenchmarkScene> {
    BENCHMARK_SCENES.iter().find(|scene| scene.id == id)
}

/// Official world templates ship for Minecraft 1.20.4, 1.21.4 and 1.21.11;
/// other versions keep the manual scene flow.
#[must_use]
pub fn benchmark_world_supported(version_id: &str) -> bool {
    BENCHMARK_SCENES
        .iter()
        .any(|scene| scene.world_version == version_id)
}

/// Extracts a fresh copy of the selected scene into
/// `<game_dir>/saves/Vantage Benchmark` and returns the quick-play world folder
/// name. Existing Vantage benchmark saves are replaced; an unrelated save with
/// the same folder name is never overwritten.
pub fn install_benchmark_world(
    worlds_dir: &Path,
    game_dir: &Path,
    scene_id: &str,
) -> Result<String, Error> {
    let scene = benchmark_scene(scene_id)
        .ok_or_else(|| Error::BenchmarkWorld(format!("unknown benchmark scene: {scene_id}")))?;
    let archive_path = worlds_dir.join(format!("{}.zip", scene.id));
    if !archive_path.is_file() {
        return Err(Error::BenchmarkWorld(format!(
            "official benchmark world is missing at {}",
            archive_path.display()
        )));
    }
    let saves_dir = game_dir.join("saves");
    std::fs::create_dir_all(&saves_dir).map_err(|source| Error::Io {
        path: saves_dir.display().to_string(),
        source,
    })?;
    let dest = saves_dir.join(BENCHMARK_WORLD_FOLDER);
    if dest.exists() {
        if !dest.join(MARKER_FILE).is_file() {
            return Err(Error::BenchmarkWorld(format!(
                "save folder already exists and is not a Vantage benchmark world: {}",
                dest.display()
            )));
        }
        std::fs::remove_dir_all(&dest).map_err(|source| Error::Io {
            path: dest.display().to_string(),
            source,
        })?;
    }
    std::fs::create_dir_all(&dest).map_err(|source| Error::Io {
        path: dest.display().to_string(),
        source,
    })?;

    let file = std::fs::File::open(&archive_path).map_err(|source| Error::Io {
        path: archive_path.display().to_string(),
        source,
    })?;
    let mut archive = zip::ZipArchive::new(file)?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name().map_err(Error::Zip)?.to_string();
        let relative = Path::new(&name);
        if relative.is_absolute()
            || relative
                .components()
                .any(|part| !matches!(part, Component::Normal(_) | Component::CurDir))
        {
            continue;
        }
        let out = dest.join(relative);
        if !out.starts_with(&dest) {
            continue;
        }
        if entry.is_dir() || name.ends_with('/') {
            std::fs::create_dir_all(&out).map_err(|source| Error::Io {
                path: out.display().to_string(),
                source,
            })?;
            continue;
        }
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent).map_err(|source| Error::Io {
                path: parent.display().to_string(),
                source,
            })?;
        }
        let mut target = std::fs::File::create(&out).map_err(|source| Error::Io {
            path: out.display().to_string(),
            source,
        })?;
        std::io::copy(&mut entry, &mut target).map_err(|source| Error::Io {
            path: out.display().to_string(),
            source,
        })?;
    }
    std::fs::write(dest.join(MARKER_FILE), scene.id).map_err(|source| Error::Io {
        path: dest.join(MARKER_FILE).display().to_string(),
        source,
    })?;
    Ok(BENCHMARK_WORLD_FOLDER.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;

    fn temp_root(name: &str) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!(
            "vantage-benchmark-world-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap_or_else(|err| panic!("mkdir: {err}"));
        root
    }

    fn write_template(path: &Path) {
        let file = std::fs::File::create(path).unwrap_or_else(|err| panic!("create: {err}"));
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("level.dat", options)
            .unwrap_or_else(|err| panic!("start: {err}"));
        zip.write_all(b"level")
            .unwrap_or_else(|err| panic!("write: {err}"));
        zip.start_file("region/r.0.0.mca", options)
            .unwrap_or_else(|err| panic!("start: {err}"));
        zip.write_all(b"region")
            .unwrap_or_else(|err| panic!("write: {err}"));
        zip.finish().unwrap_or_else(|err| panic!("finish: {err}"));
    }

    #[test]
    fn installs_fresh_scene_and_replaces_only_marked_benchmark_saves() {
        let root = temp_root("install");
        let worlds = root.join("worlds");
        std::fs::create_dir_all(&worlds).unwrap_or_else(|err| panic!("mkdir: {err}"));
        write_template(&worlds.join("village.zip"));
        let game_dir = root.join("instance");
        let folder = install_benchmark_world(&worlds, &game_dir, "village")
            .unwrap_or_else(|err| panic!("install: {err}"));
        assert_eq!(folder, BENCHMARK_WORLD_FOLDER);
        let saved = game_dir.join("saves").join(BENCHMARK_WORLD_FOLDER);
        assert!(saved.join("level.dat").is_file());
        assert!(saved.join("region").join("r.0.0.mca").is_file());
        assert_eq!(
            std::fs::read_to_string(saved.join(MARKER_FILE)).unwrap_or_default(),
            "village"
        );
        // A second install replaces the marked copy.
        install_benchmark_world(&worlds, &game_dir, "village")
            .unwrap_or_else(|err| panic!("reinstall: {err}"));
        // An unrelated save with the same folder name is protected.
        let custom = temp_root("conflict");
        let custom_save = custom.join("saves").join(BENCHMARK_WORLD_FOLDER);
        std::fs::create_dir_all(&custom_save).unwrap_or_else(|err| panic!("mkdir: {err}"));
        std::fs::write(custom_save.join("level.dat"), b"user world")
            .unwrap_or_else(|err| panic!("write: {err}"));
        assert!(install_benchmark_world(&worlds, &custom, "village").is_err());
        assert_eq!(
            std::fs::read(custom_save.join("level.dat")).unwrap_or_default(),
            b"user world"
        );
        assert!(benchmark_world_supported("1.21.11"));
        assert!(benchmark_world_supported("1.21.4"));
        assert!(benchmark_world_supported("1.20.4"));
        assert!(!benchmark_world_supported("1.8.9"));
        assert!(benchmark_scene("reef").is_some());
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&custom);
    }
}
