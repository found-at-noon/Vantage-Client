#![allow(clippy::missing_errors_doc, clippy::must_use_candidate)]

use std::collections::{BTreeMap, BTreeSet};
use std::io::Read as _;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use thiserror::Error;
use vantage_core::UiError;

/// Default number of automatic Time-Machine snapshots retained per profile.
pub const DEFAULT_RETENTION: u32 = 20;

#[derive(Debug, Error)]
pub enum Error {
    #[error("snapshot not found: {id}")]
    NotFound { id: i64 },
    #[error("snapshot storage I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("snapshot database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("snapshot payload error: {0}")]
    Serde(#[from] serde_json::Error),
    #[error("snapshot storage lock poisoned")]
    LockPoisoned,
}

impl From<Error> for UiError {
    fn from(err: Error) -> Self {
        Self {
            code: "SNAPSHOT_ERROR".to_owned(),
            message: vantage_core::redact(&err.to_string()),
            remediation: Some("Check the Vantage data folder and retry.".to_owned()),
        }
    }
}

/// Snapshot metadata shown in the History timeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub id: i64,
    pub profile_id: String,
    pub reason: String,
    pub created_at: i64,
    pub size_bytes: i64,
}

/// Serializable state captured by a snapshot.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotPayload {
    pub profile: serde_json::Value,
    #[serde(default)]
    pub hud: Option<serde_json::Value>,
    #[serde(default)]
    pub instance: Option<InstanceSnapshot>,
}

/// Captured instance configuration and mod inventory.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceSnapshot {
    /// UTF-8 configuration files (options, `config/`, legacy `OneConfig` folders).
    #[serde(default)]
    pub files: Vec<SnapshotFile>,
    /// Installed mod jars with their enabled/disabled location and hash.
    #[serde(default)]
    pub mods: Vec<SnapshotMod>,
    /// Files skipped because they were binary or over the size budget.
    #[serde(default)]
    pub skipped_files: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotFile {
    pub path: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotMod {
    pub filename: String,
    pub enabled: bool,
    pub size: u64,
    pub sha1: String,
}

/// Outcome of restoring instance files and mods from a snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RestoreReport {
    pub files_written: u32,
    pub mods_enabled: u32,
    pub mods_disabled: u32,
    pub extra_mods_disabled: u32,
    pub missing_mods: Vec<String>,
}

/// Per-file cap for text configuration capture.
pub const CONFIG_FILE_LIMIT: u64 = 512 * 1024;
/// Total text budget per snapshot.
pub const CONFIG_TOTAL_LIMIT: usize = 4 * 1024 * 1024;

pub struct SnapshotStore {
    conn: Mutex<Connection>,
}

impl SnapshotStore {
    pub fn open(path: &Path) -> Result<Self, Error> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        let store = Self {
            conn: Mutex::new(conn),
        };
        store.migrate()?;
        Ok(store)
    }

    /// `%APPDATA%\Vantage\snapshots.db` (or the platform equivalent).
    pub fn open_default() -> Result<Self, Error> {
        let path = directories::BaseDirs::new().map_or_else(
            || Path::new(".vantage").to_path_buf(),
            |dirs| dirs.data_dir().join("Vantage").join("snapshots.db"),
        );
        Self::open(&path)
    }

    fn conn(&self) -> Result<std::sync::MutexGuard<'_, Connection>, Error> {
        self.conn.lock().map_err(|_| Error::LockPoisoned)
    }

    fn migrate(&self) -> Result<(), Error> {
        let conn = self.conn()?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS snapshots (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                profile_id TEXT NOT NULL,
                reason TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                size_bytes INTEGER NOT NULL,
                payload TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS snapshots_profile
                ON snapshots(profile_id, created_at DESC);
            CREATE TABLE IF NOT EXISTS snapshot_blobs (
                sha1 TEXT PRIMARY KEY,
                bytes BLOB NOT NULL
            );",
        )?;
        Ok(())
    }

    /// Captures a payload and prunes old snapshots for the same profile.
    pub fn create(
        &self,
        profile_id: &str,
        reason: &str,
        payload: &SnapshotPayload,
    ) -> Result<Snapshot, Error> {
        let encoded = serde_json::to_string(payload)?;
        let size = i64::try_from(encoded.len()).unwrap_or(i64::MAX);
        let created_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| i64::try_from(duration.as_secs()).unwrap_or(0));

        let conn = self.conn()?;
        conn.execute(
            "INSERT INTO snapshots (profile_id, reason, created_at, size_bytes, payload)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![profile_id, reason, created_at, size, encoded],
        )?;
        let id = conn.last_insert_rowid();
        drop(conn);

        self.prune(profile_id, DEFAULT_RETENTION)?;

        Ok(Snapshot {
            id,
            profile_id: profile_id.to_owned(),
            reason: reason.to_owned(),
            created_at,
            size_bytes: size,
        })
    }

    /// Captures profile/HUD state plus instance config files and mod jars.
    ///
    /// Jar bytes go into a content-addressed blob table (deduplicated by
    /// SHA-1); config files are stored as text inside the payload. Old
    /// snapshots and unreferenced blobs are pruned automatically.
    pub fn create_with_instance(
        &self,
        profile_id: &str,
        reason: &str,
        payload: &SnapshotPayload,
        instance_dir: &Path,
    ) -> Result<Snapshot, Error> {
        let (instance, mod_sources) = capture_instance(instance_dir);
        let mut full = payload.clone();
        full.instance = Some(instance);
        let encoded = serde_json::to_string(&full)?;
        let mut referenced_blob_bytes = 0i64;
        {
            let mut unique = BTreeSet::new();
            for (sha1, path) in &mod_sources {
                if unique.insert(sha1.as_str()) {
                    referenced_blob_bytes +=
                        i64::try_from(std::fs::metadata(path).map_or(0, |meta| meta.len()))
                            .unwrap_or(0);
                }
            }
        }
        let size = i64::try_from(encoded.len())
            .unwrap_or(i64::MAX)
            .saturating_add(referenced_blob_bytes);
        let created_at = now_epoch_secs();

        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        let mut seen = BTreeSet::new();
        for (sha1, path) in &mod_sources {
            if !seen.insert(sha1.clone()) {
                continue;
            }
            let exists: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM snapshot_blobs WHERE sha1 = ?1)",
                params![sha1],
                |row| row.get(0),
            )?;
            if !exists && let Ok(bytes) = std::fs::read(path) {
                tx.execute(
                    "INSERT OR IGNORE INTO snapshot_blobs (sha1, bytes) VALUES (?1, ?2)",
                    params![sha1, bytes],
                )?;
            }
        }
        tx.execute(
            "INSERT INTO snapshots (profile_id, reason, created_at, size_bytes, payload)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![profile_id, reason, created_at, size, encoded],
        )?;
        let id = tx.last_insert_rowid();
        tx.execute(
            "DELETE FROM snapshots
             WHERE profile_id = ?1 AND id NOT IN (
                 SELECT id FROM snapshots WHERE profile_id = ?1
                 ORDER BY created_at DESC, id DESC LIMIT ?2
             )",
            params![profile_id, DEFAULT_RETENTION],
        )?;
        gc_blobs(&tx)?;
        tx.commit()?;

        Ok(Snapshot {
            id,
            profile_id: profile_id.to_owned(),
            reason: reason.to_owned(),
            created_at,
            size_bytes: size,
        })
    }

    /// Restores captured config files and the mod layout for a snapshot.
    pub fn restore_instance(
        &self,
        snapshot_id: i64,
        instance_dir: &Path,
    ) -> Result<RestoreReport, Error> {
        let payload = self.payload(snapshot_id)?;
        let Some(instance) = payload.instance else {
            return Ok(RestoreReport::default());
        };
        let conn = self.conn()?;
        restore_instance_state(&conn, &instance, instance_dir)
    }

    pub fn list(&self, profile_id: &str) -> Result<Vec<Snapshot>, Error> {
        let conn = self.conn()?;
        let mut statement = conn.prepare(
            "SELECT id, profile_id, reason, created_at, size_bytes
             FROM snapshots WHERE profile_id = ?1 ORDER BY created_at DESC, id DESC",
        )?;
        let rows = statement.query_map(params![profile_id], |row| {
            Ok(Snapshot {
                id: row.get(0)?,
                profile_id: row.get(1)?,
                reason: row.get(2)?,
                created_at: row.get(3)?,
                size_bytes: row.get(4)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn payload(&self, id: i64) -> Result<SnapshotPayload, Error> {
        let conn = self.conn()?;
        let mut statement = conn.prepare("SELECT payload FROM snapshots WHERE id = ?1")?;
        let mut rows = statement.query(params![id])?;
        let Some(row) = rows.next()? else {
            return Err(Error::NotFound { id });
        };
        let encoded: String = row.get(0)?;
        Ok(serde_json::from_str(&encoded)?)
    }

    pub fn snapshot(&self, id: i64) -> Result<Snapshot, Error> {
        let conn = self.conn()?;
        let mut statement = conn.prepare(
            "SELECT id, profile_id, reason, created_at, size_bytes FROM snapshots WHERE id = ?1",
        )?;
        let mut rows = statement.query(params![id])?;
        let Some(row) = rows.next()? else {
            return Err(Error::NotFound { id });
        };
        Ok(Snapshot {
            id: row.get(0)?,
            profile_id: row.get(1)?,
            reason: row.get(2)?,
            created_at: row.get(3)?,
            size_bytes: row.get(4)?,
        })
    }

    /// Removes every snapshot and unreferenced mod blob for a profile.
    /// Returns the number of snapshot rows removed.
    pub fn delete_for_profile(&self, profile_id: &str) -> Result<u32, Error> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        let deleted = tx.execute(
            "DELETE FROM snapshots WHERE profile_id = ?1",
            params![profile_id],
        )?;
        gc_blobs(&tx)?;
        tx.commit()?;
        Ok(u32::try_from(deleted).unwrap_or(u32::MAX))
    }

    /// Keeps the newest `keep` snapshots for a profile.
    pub fn prune(&self, profile_id: &str, keep: u32) -> Result<(), Error> {
        let conn = self.conn()?;
        conn.execute(
            "DELETE FROM snapshots
             WHERE profile_id = ?1 AND id NOT IN (
                 SELECT id FROM snapshots WHERE profile_id = ?1
                 ORDER BY created_at DESC, id DESC LIMIT ?2
             )",
            params![profile_id, keep],
        )?;
        Ok(())
    }
}

fn now_epoch_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| i64::try_from(duration.as_secs()).unwrap_or(0))
}

fn capture_instance(instance_dir: &Path) -> (InstanceSnapshot, Vec<(String, PathBuf)>) {
    let mut snapshot = InstanceSnapshot::default();
    let mut mod_sources = Vec::new();
    if !instance_dir.is_dir() {
        return (snapshot, mod_sources);
    }

    let mut candidates: Vec<(String, PathBuf)> = Vec::new();
    for rel in ["options.txt", "optionsof.txt"] {
        let path = instance_dir.join(rel);
        if path.is_file() {
            candidates.push((rel.to_owned(), path));
        }
    }
    for root in ["config", ".oneconfig", "oneconfig"] {
        collect_text_files(&instance_dir.join(root), root, 0, &mut candidates);
    }
    let manifest = instance_dir.join("mods").join(".vantage-preset.json");
    if manifest.is_file() {
        candidates.push(("mods/.vantage-preset.json".to_owned(), manifest));
    }
    candidates.sort_by(|left, right| left.0.cmp(&right.0));

    let mut total = 0usize;
    for (rel, path) in candidates {
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        if meta.len() > CONFIG_FILE_LIMIT {
            snapshot.skipped_files += 1;
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        if total + bytes.len() > CONFIG_TOTAL_LIMIT {
            snapshot.skipped_files += 1;
            continue;
        }
        let Ok(content) = String::from_utf8(bytes) else {
            snapshot.skipped_files += 1;
            continue;
        };
        total += content.len();
        snapshot.files.push(SnapshotFile { path: rel, content });
    }

    for (subdir, enabled) in [("mods", true), ("mods-disabled", false)] {
        let dir = instance_dir.join(subdir);
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if !name.to_ascii_lowercase().ends_with(".jar") {
                continue;
            }
            let path = entry.path();
            let Ok(meta) = std::fs::metadata(&path) else {
                continue;
            };
            if !meta.is_file() {
                continue;
            }
            let Ok(sha1) = hash_file(&path) else {
                continue;
            };
            snapshot.mods.push(SnapshotMod {
                filename: name,
                enabled,
                size: meta.len(),
                sha1: sha1.clone(),
            });
            mod_sources.push((sha1, path));
        }
    }
    snapshot.mods.sort_by(|left, right| {
        left.filename
            .cmp(&right.filename)
            .then_with(|| right.enabled.cmp(&left.enabled))
    });
    (snapshot, mod_sources)
}

fn collect_text_files(dir: &Path, prefix: &str, depth: u8, out: &mut Vec<(String, PathBuf)>) {
    if depth > 8 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_symlink() {
            continue;
        }
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let rel = format!("{prefix}/{name}");
        if file_type.is_dir() {
            collect_text_files(&entry.path(), &rel, depth + 1, out);
        } else if file_type.is_file() {
            out.push((rel, entry.path()));
        }
    }
}

fn hash_file(path: &Path) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha1::new();
    let mut buffer = [0u8; 16 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn gc_blobs(conn: &Connection) -> Result<(), Error> {
    let mut referenced = BTreeSet::new();
    {
        let mut statement = conn.prepare("SELECT payload FROM snapshots")?;
        let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
        for row in rows {
            let encoded = row?;
            if let Ok(payload) = serde_json::from_str::<SnapshotPayload>(&encoded)
                && let Some(instance) = payload.instance
            {
                for item in instance.mods {
                    referenced.insert(item.sha1);
                }
            }
        }
    }
    let existing: Vec<String> = {
        let mut statement = conn.prepare("SELECT sha1 FROM snapshot_blobs")?;
        statement
            .query_map([], |row| row.get::<_, String>(0))?
            .filter_map(Result::ok)
            .collect()
    };
    for sha1 in existing {
        if !referenced.contains(&sha1) {
            conn.execute("DELETE FROM snapshot_blobs WHERE sha1 = ?1", params![sha1])?;
        }
    }
    Ok(())
}

fn safe_instance_path(relative: &str) -> Option<PathBuf> {
    if relative.is_empty() || relative.contains('\\') || relative.contains('\0') {
        return None;
    }
    let path = Path::new(relative);
    if path.is_absolute() {
        return None;
    }
    let mut parts = Vec::new();
    for component in path.components() {
        let Component::Normal(part) = component else {
            return None;
        };
        parts.push(part.to_str()?.to_owned());
    }
    let allowed = match parts.first().map(String::as_str) {
        Some("options.txt" | "optionsof.txt") => parts.len() == 1,
        Some("config" | ".oneconfig" | "oneconfig") => parts.len() >= 2,
        Some("mods") => parts.len() == 2 && parts[1] == ".vantage-preset.json",
        _ => false,
    };
    allowed.then(|| parts.into_iter().collect())
}

fn plain_mod_name(name: &str) -> bool {
    !name.is_empty()
        && !name.contains(['/', '\\', '\0'])
        && name != "."
        && name != ".."
        && name.to_ascii_lowercase().ends_with(".jar")
}

fn restore_instance_state(
    conn: &Connection,
    instance: &InstanceSnapshot,
    instance_dir: &Path,
) -> Result<RestoreReport, Error> {
    let mut report = RestoreReport::default();
    std::fs::create_dir_all(instance_dir)?;

    for file in &instance.files {
        let Some(relative) = safe_instance_path(&file.path) else {
            continue;
        };
        let target = instance_dir.join(relative);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&target, file.content.as_bytes())?;
        report.files_written += 1;
    }

    let mods_dir = instance_dir.join("mods");
    let disabled_dir = instance_dir.join("mods-disabled");
    let mut expected: BTreeMap<String, (bool, String)> = BTreeMap::new();
    for item in &instance.mods {
        if !plain_mod_name(&item.filename) {
            continue;
        }
        expected
            .entry(item.filename.clone())
            .and_modify(|(enabled, _)| *enabled |= item.enabled)
            .or_insert_with(|| (item.enabled, item.sha1.clone()));
    }

    for (filename, (enabled, sha1)) in &expected {
        let (target_dir, other_dir) = if *enabled {
            (&mods_dir, &disabled_dir)
        } else {
            (&disabled_dir, &mods_dir)
        };
        let target = target_dir.join(filename);
        let other = other_dir.join(filename);
        let blob = conn
            .query_row(
                "SELECT bytes FROM snapshot_blobs WHERE sha1 = ?1",
                params![sha1],
                |row| row.get::<_, Vec<u8>>(0),
            )
            .optional()?;
        if let Some(bytes) = blob {
            let matches =
                target.is_file() && hash_file(&target).ok().as_deref() == Some(sha1.as_str());
            if !matches {
                std::fs::create_dir_all(target_dir)?;
                std::fs::write(&target, bytes)?;
            }
            if other.exists() {
                let _ = std::fs::remove_file(&other);
            }
        } else if target.is_file() {
            if other.exists() {
                let _ = std::fs::remove_file(&other);
            }
        } else if other.is_file() {
            std::fs::create_dir_all(target_dir)?;
            std::fs::rename(&other, &target)?;
        } else {
            report.missing_mods.push(filename.clone());
            continue;
        }
        if *enabled {
            report.mods_enabled += 1;
        } else {
            report.mods_disabled += 1;
        }
    }

    // Jars installed after the snapshot are moved out of `mods`, not deleted.
    if let Ok(entries) = std::fs::read_dir(&mods_dir) {
        for entry in entries.filter_map(Result::ok) {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if !name.to_ascii_lowercase().ends_with(".jar") || expected.contains_key(&name) {
                continue;
            }
            let destination = disabled_dir.join(&name);
            if std::fs::create_dir_all(&disabled_dir).is_err() {
                continue;
            }
            let _ = std::fs::remove_file(&destination);
            if std::fs::rename(entry.path(), &destination).is_ok() {
                report.extra_mods_disabled += 1;
            }
        }
    }

    Ok(report)
}

/// Human label for a snapshot reason, used by the History timeline.
#[must_use]
pub const fn reason_label(reason: &str) -> &str {
    match reason.as_bytes() {
        b"mod-update" => "Before mod update",
        b"loader-change" => "Before loader change",
        b"hud-edit" => "Before HUD edit",
        b"bundle-import" => "Before bundle import",
        _ => "Manual snapshot",
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

    fn temp_store() -> SnapshotStore {
        let dir = std::env::temp_dir().join(format!(
            "vantage-snapshots-test-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos()),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        SnapshotStore::open(&dir.join("snapshots.db")).unwrap_or_else(|err| panic!("open: {err}"))
    }

    fn payload(ram: u32) -> SnapshotPayload {
        SnapshotPayload {
            profile: serde_json::json!({ "id": "p1", "ramGb": ram }),
            hud: Some(serde_json::json!([{ "id": "fps" }])),
            instance: None,
        }
    }

    #[test]
    fn create_list_and_restore_payload() {
        let store = temp_store();
        let first = store
            .create("p1", "Manual snapshot", &payload(4))
            .unwrap_or_else(|err| panic!("create: {err}"));
        let second = store
            .create("p1", "Before install", &payload(6))
            .unwrap_or_else(|err| panic!("create: {err}"));

        let list = store.list("p1").unwrap_or_default();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].id, second.id);

        let restored = store
            .payload(first.id)
            .unwrap_or_else(|err| panic!("payload: {err}"));
        assert_eq!(restored.profile["ramGb"], 4);
        assert!(restored.hud.is_some());
    }

    #[test]
    fn prune_keeps_newest() {
        let store = temp_store();
        for ram in 0..5 {
            store
                .create("p1", "Manual", &payload(ram))
                .unwrap_or_else(|err| panic!("create: {err}"));
        }
        store
            .prune("p1", 2)
            .unwrap_or_else(|err| panic!("prune: {err}"));
        assert_eq!(store.list("p1").unwrap_or_default().len(), 2);
    }

    fn must<T, E: std::fmt::Debug>(result: Result<T, E>) -> T {
        result.unwrap_or_else(|err| panic!("{err:?}"))
    }

    fn blob_count(store: &SnapshotStore) -> i64 {
        let conn = must(store.conn());
        must(conn.query_row("SELECT COUNT(*) FROM snapshot_blobs", [], |row| row.get(0)))
    }

    #[test]
    fn delete_for_profile_removes_snapshots_and_unreferenced_blobs() {
        let root = std::env::temp_dir().join(format!(
            "vantage-snapshots-delete-{}-{}",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        let instance = root.join("instance");
        let store = must(SnapshotStore::open(&root.join("snapshots.db")));
        must(std::fs::create_dir_all(instance.join("mods")));
        must(std::fs::write(instance.join("mods").join("a.jar"), b"JAR"));

        must(store.create_with_instance("p1", "Manual", &payload(4), &instance));
        must(store.create_with_instance("p2", "Manual", &payload(4), &instance));
        assert_eq!(blob_count(&store), 1);

        assert_eq!(must(store.delete_for_profile("p1")), 1);
        assert_eq!(must(store.list("p1")).len(), 0);
        assert_eq!(must(store.list("p2")).len(), 1);
        assert_eq!(blob_count(&store), 1);

        assert_eq!(must(store.delete_for_profile("p2")), 1);
        assert_eq!(blob_count(&store), 0);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn restores_instance_files_and_mods() {
        let root = std::env::temp_dir().join(format!(
            "vantage-snapshots-instance-{}-{}",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        let instance = root.join("instance");
        let store = SnapshotStore::open(&root.join("snapshots.db"));
        let store = must(store);
        must(std::fs::create_dir_all(instance.join("config")));
        must(std::fs::create_dir_all(instance.join("mods")));
        must(std::fs::create_dir_all(instance.join("mods-disabled")));
        let options = instance.join("options.txt");
        must(std::fs::write(&options, "fov:90\n"));
        must(std::fs::write(
            instance.join("config").join("sodium.json"),
            "{}",
        ));
        must(std::fs::write(
            instance.join("mods").join(".vantage-preset.json"),
            "{\"schema\":1}",
        ));
        must(std::fs::write(
            instance.join("mods").join("enabled.jar"),
            b"ENABLED",
        ));
        must(std::fs::write(
            instance.join("mods-disabled").join("off.jar"),
            b"DISABLED",
        ));

        let snapshot =
            must(store.create_with_instance("p1", "Before crash", &payload(4), &instance));
        let saved = must(store.payload(snapshot.id));
        let instance_payload = saved.instance.clone().unwrap_or_else(|| panic!("instance"));
        assert_eq!(instance_payload.files.len(), 3);
        assert_eq!(instance_payload.mods.len(), 2);

        // Mutate the instance: change config, remove a mod, add a new one.
        must(std::fs::write(&options, "fov:70\n"));
        must(std::fs::remove_file(
            instance.join("config").join("sodium.json"),
        ));
        must(std::fs::rename(
            instance.join("mods").join("enabled.jar"),
            instance.join("mods-disabled").join("enabled.jar"),
        ));
        must(std::fs::remove_file(
            instance.join("mods-disabled").join("off.jar"),
        ));
        must(std::fs::write(
            instance.join("mods").join("new.jar"),
            b"NEW",
        ));

        let report = must(store.restore_instance(snapshot.id, &instance));
        assert_eq!(report.files_written, 3);
        assert_eq!(report.mods_enabled, 1);
        assert_eq!(report.mods_disabled, 1);
        assert_eq!(report.extra_mods_disabled, 1);
        assert_eq!(report.missing_mods, Vec::<String>::new());
        assert_eq!(must(std::fs::read_to_string(&options)), "fov:90\n");
        assert!(instance.join("config").join("sodium.json").is_file());
        assert_eq!(
            must(std::fs::read(instance.join("mods").join("enabled.jar"))),
            b"ENABLED"
        );
        assert_eq!(
            must(std::fs::read(
                instance.join("mods-disabled").join("off.jar")
            )),
            b"DISABLED"
        );
        assert!(instance.join("mods-disabled").join("new.jar").is_file());
        let _ = std::fs::remove_dir_all(&root);
    }
}
