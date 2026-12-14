#![allow(clippy::missing_errors_doc, clippy::must_use_candidate)]

use std::path::Path;
use std::sync::Mutex;

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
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
}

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
                ON snapshots(profile_id, created_at DESC);",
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
}
