#![allow(clippy::missing_errors_doc, clippy::must_use_candidate)]

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusqlite::{Connection, params};
use thiserror::Error;
use vantage_core::{LoaderKind, RendererPreference};

/// Stable ID for the ready-made Performance profile (kept across version upgrades).
pub const READY_MADE_SMP_ID: &str = "smp-1214";
/// Current target version for the ready-made Performance profile: the Polydium
/// Vulkan performance stack requires Minecraft 1.21.11+.
pub const READY_MADE_SMP_VERSION: &str = "1.21.11";

/// Launcher-made starter profiles. They can be uninstalled, but never deleted,
/// so players can always come back to a fresh copy.
pub const READY_MADE_PROFILE_IDS: &[&str] = &[
    "hypixel-189",
    READY_MADE_SMP_ID,
    "vanilla-204",
    "ornithe-189",
];

#[must_use]
pub fn is_ready_made_profile(id: &str) -> bool {
    READY_MADE_PROFILE_IDS.contains(&id)
}

#[derive(Debug, Error)]
pub enum Error {
    #[error("storage I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("profile not found: {0}")]
    ProfileNotFound(String),
    #[error("Vantage profiles cannot be deleted")]
    ReadyMadeProfile,
    #[error("at least one profile must remain")]
    LastProfile,
    #[error("storage lock poisoned")]
    LockPoisoned,
}

/// A persisted launcher profile. Mirrors what the UI needs without leaking
/// Tauri types into storage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredProfile {
    pub id: String,
    pub name: String,
    pub mc_version: String,
    pub loader: LoaderKind,
    pub ram_gb: u32,
    pub hud_preset: String,
    pub renderer: RendererPreference,
    pub last_played: String,
    pub last_played_at: i64,
    pub pinned: bool,
}

/// Aggregated server playtime across recorded multiplayer intervals.
#[derive(Debug, Clone, PartialEq)]
pub struct ServerPlaytimeSummary {
    pub server_host: String,
    pub seconds: f64,
    pub session_count: u32,
    pub last_played_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredAccount {
    pub uuid: String,
    pub name: String,
    pub kind: String,
    pub active: bool,
    pub skin_hue: u32,
}

/// One measured game session. Frame values come from the local agent; no
/// session data leaves the machine.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionStats {
    pub profile_id: String,
    pub finished_at: i64,
    pub seconds: f64,
    pub frames: u32,
    pub avg_fps: f64,
    pub p1_low_fps: f64,
    pub peak_fps: f64,
    pub exit_code: i32,
}

/// One labeled Performance Lab run tied to a profile snapshot.
#[derive(Debug, Clone, PartialEq)]
pub struct BenchmarkRun {
    pub id: i64,
    pub profile_id: String,
    pub label: String,
    pub scene_id: Option<String>,
    pub scene_name: Option<String>,
    pub finished_at: i64,
    pub mc_version: String,
    pub loader: LoaderKind,
    pub renderer: RendererPreference,
    pub java_major: u8,
    pub mod_count: u32,
    pub snapshot_id: Option<i64>,
    pub seconds: f64,
    pub frames: u32,
    pub avg_fps: f64,
    pub p1_low_fps: f64,
    pub peak_fps: f64,
    pub p95_frame_ms: Option<f64>,
    pub p99_frame_ms: Option<f64>,
    pub slow_frame_pct: Option<f64>,
    pub exit_code: i32,
}

pub struct Store {
    conn: Mutex<Connection>,
}

impl Store {
    /// Opens (and migrates) the database at `path`, seeding defaults on first run.
    pub fn open(path: &Path) -> Result<Self, Error> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        let store = Self {
            conn: Mutex::new(conn),
        };
        store.migrate()?;
        store.seed()?;
        Ok(store)
    }

    /// `%APPDATA%\Vantage\vantage.db` (or the platform equivalent).
    pub fn default_path() -> PathBuf {
        directories::BaseDirs::new().map_or_else(
            || PathBuf::from(".vantage"),
            |dirs| dirs.data_dir().join("Vantage").join("vantage.db"),
        )
    }

    pub fn open_default() -> Result<Self, Error> {
        Self::open(&Self::default_path())
    }

    fn conn(&self) -> Result<std::sync::MutexGuard<'_, Connection>, Error> {
        self.conn.lock().map_err(|_| Error::LockPoisoned)
    }

    fn migrate(&self) -> Result<(), Error> {
        let conn = self.conn()?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS profiles (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                mc_version TEXT NOT NULL,
                loader TEXT NOT NULL,
                ram_gb INTEGER NOT NULL DEFAULT 4,
                hud_preset TEXT NOT NULL DEFAULT 'Minimal PvP',
                renderer TEXT NOT NULL DEFAULT 'auto',
                last_played TEXT NOT NULL DEFAULT 'Never',
                last_played_at INTEGER NOT NULL DEFAULT 0,
                pinned INTEGER NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS accounts (
                uuid TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                kind TEXT NOT NULL DEFAULT 'offline',
                active INTEGER NOT NULL DEFAULT 0,
                skin_hue INTEGER NOT NULL DEFAULT 212
            );
            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS session_stats (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                profile_id TEXT NOT NULL,
                finished_at INTEGER NOT NULL,
                seconds REAL NOT NULL,
                frames INTEGER NOT NULL,
                avg_fps REAL NOT NULL,
                p1_low_fps REAL NOT NULL,
                peak_fps REAL NOT NULL,
                exit_code INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS session_stats_profile
                ON session_stats(profile_id, id DESC);
            CREATE TABLE IF NOT EXISTS server_playtime (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                profile_id TEXT NOT NULL,
                finished_at INTEGER NOT NULL,
                server_host TEXT NOT NULL,
                seconds REAL NOT NULL
            );
            CREATE INDEX IF NOT EXISTS server_playtime_host
                ON server_playtime(server_host);
            CREATE INDEX IF NOT EXISTS server_playtime_profile
                ON server_playtime(profile_id);
            CREATE TABLE IF NOT EXISTS benchmark_runs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                profile_id TEXT NOT NULL,
                label TEXT NOT NULL,
                scene_id TEXT,
                scene_name TEXT,
                finished_at INTEGER NOT NULL,
                mc_version TEXT NOT NULL,
                loader TEXT NOT NULL,
                renderer TEXT NOT NULL,
                java_major INTEGER NOT NULL,
                mod_count INTEGER NOT NULL,
                snapshot_id INTEGER,
                seconds REAL NOT NULL,
                frames INTEGER NOT NULL,
                avg_fps REAL NOT NULL,
                p1_low_fps REAL NOT NULL,
                peak_fps REAL NOT NULL,
                p95_frame_ms REAL,
                p99_frame_ms REAL,
                slow_frame_pct REAL,
                exit_code INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS benchmark_runs_profile
                ON benchmark_runs(profile_id, finished_at DESC);",
        )?;

        ensure_schema_columns(&conn)?;
        Ok(())
    }

    fn seed(&self) -> Result<(), Error> {
        let conn = self.conn()?;
        let profile_count: i64 =
            conn.query_row("SELECT COUNT(*) FROM profiles", [], |row| row.get(0))?;
        if profile_count == 0 {
            let seeds = [
                (
                    "hypixel-189",
                    "Hypixel 1.8.9 PvP",
                    "1.8.9",
                    "vantage_core",
                    2,
                    "Minimal PvP",
                    "auto",
                    "2h ago",
                    1,
                    7_200_i64,
                ),
                (
                    READY_MADE_SMP_ID,
                    "Performance 1.21.11 Fabric",
                    READY_MADE_SMP_VERSION,
                    "fabric",
                    6,
                    "Survival Focus",
                    "opengl",
                    "Yesterday",
                    1,
                    86_400_i64,
                ),
                (
                    "vanilla-204",
                    "Vanilla+ 1.20.4",
                    "1.20.4",
                    "vanilla",
                    4,
                    "Clean",
                    "auto",
                    "Last week",
                    0,
                    604_800_i64,
                ),
            ];
            for (id, name, version, loader, ram, hud, renderer, played, pinned, ago) in seeds {
                conn.execute(
                    "INSERT INTO profiles (id, name, mc_version, loader, ram_gb, hud_preset, renderer, last_played, last_played_at, pinned, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, unixepoch() - ?9, ?10, unixepoch())",
                    params![
                        id, name, version, loader, ram, hud, renderer, played, ago, pinned
                    ],
                )?;
            }
        }

        // Upgrade the original 1.21.4 ready-made SMP seed in place to the
        // highest-performance Performance profile (1.21.11 Polydium target) and
        // rename earlier names in place. The profile ID stays stable; existing
        // instance files are not deleted here.
        conn.execute(
            "UPDATE profiles
             SET name = 'Performance 1.21.11 Fabric', mc_version = ?1, loader = 'fabric', renderer = 'opengl'
             WHERE id = ?2 AND mc_version = '1.21.4' AND name = 'SMP 1.21.4 Fabric'",
            params![READY_MADE_SMP_VERSION, READY_MADE_SMP_ID],
        )?;
        conn.execute(
            "UPDATE profiles
             SET name = 'Performance 1.21.11 Fabric'
             WHERE id = ?1 AND name IN ('SMP 1.21.11 Fabric', 'Performance')",
            params![READY_MADE_SMP_ID],
        )?;
        conn.execute(
            "UPDATE profiles SET renderer = 'opengl'
             WHERE id = ?1 AND mc_version = ?2 AND renderer = 'auto'",
            params![READY_MADE_SMP_ID, READY_MADE_SMP_VERSION],
        )?;

        let account_count: i64 =
            conn.query_row("SELECT COUNT(*) FROM accounts", [], |row| row.get(0))?;
        if account_count == 0 {
            conn.execute(
                "INSERT INTO accounts (uuid, name, kind, active, skin_hue)
                 VALUES ('00000000-0000-0000-0000-000000000001', 'Player', 'offline', 1, 212)",
                [],
            )?;
        }
        Ok(())
    }

    pub fn list_profiles(&self) -> Result<Vec<StoredProfile>, Error> {
        let conn = self.conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, name, mc_version, loader, ram_gb, hud_preset, renderer, last_played, pinned, last_played_at
             FROM profiles ORDER BY last_played_at DESC, pinned DESC, created_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(StoredProfile {
                id: row.get(0)?,
                name: row.get(1)?,
                mc_version: row.get(2)?,
                loader: parse_loader(&row.get::<_, String>(3)?),
                ram_gb: row.get(4)?,
                hud_preset: row.get(5)?,
                renderer: parse_renderer(&row.get::<_, String>(6)?),
                last_played: row.get(7)?,
                pinned: row.get::<_, i64>(8)? != 0,
                last_played_at: row.get(9)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn profile(&self, id: &str) -> Result<StoredProfile, Error> {
        self.list_profiles()?
            .into_iter()
            .find(|profile| profile.id == id)
            .ok_or_else(|| Error::ProfileNotFound(id.to_owned()))
    }

    /// Inserts a new profile (used by the Ornithe/Argentum profile action).
    pub fn insert_profile(&self, profile: &StoredProfile) -> Result<(), Error> {
        let conn = self.conn()?;
        conn.execute(
            "INSERT INTO profiles (id, name, mc_version, loader, ram_gb, hud_preset, renderer, last_played, last_played_at, pinned, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, unixepoch())",
            params![
                profile.id,
                profile.name,
                profile.mc_version,
                loader_key(profile.loader),
                profile.ram_gb,
                profile.hud_preset,
                renderer_key(profile.renderer),
                profile.last_played,
                profile.last_played_at,
                i64::from(profile.pinned)
            ],
        )?;
        Ok(())
    }

    /// Removes a profile and its measured session history, keeping at least one
    /// profile available for the launcher. Ready-made Vantage profiles are
    /// protected and must be uninstalled instead.
    pub fn delete_profile(&self, id: &str) -> Result<(), Error> {
        if is_ready_made_profile(id) {
            return Err(Error::ReadyMadeProfile);
        }
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        let exists: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM profiles WHERE id = ?1)",
            params![id],
            |row| row.get(0),
        )?;
        if !exists {
            return Err(Error::ProfileNotFound(id.to_owned()));
        }
        let count: i64 = tx.query_row("SELECT COUNT(*) FROM profiles", [], |row| row.get(0))?;
        if count <= 1 {
            return Err(Error::LastProfile);
        }
        tx.execute(
            "DELETE FROM session_stats WHERE profile_id = ?1",
            params![id],
        )?;
        tx.execute(
            "DELETE FROM server_playtime WHERE profile_id = ?1",
            params![id],
        )?;
        tx.execute(
            "DELETE FROM benchmark_runs WHERE profile_id = ?1",
            params![id],
        )?;
        tx.execute("DELETE FROM profiles WHERE id = ?1", params![id])?;
        tx.commit()?;
        Ok(())
    }

    pub fn set_ram_gb(&self, id: &str, ram_gb: u32) -> Result<(), Error> {
        let conn = self.conn()?;
        let changed = conn.execute(
            "UPDATE profiles SET ram_gb = ?1 WHERE id = ?2",
            params![ram_gb, id],
        )?;
        if changed == 0 {
            return Err(Error::ProfileNotFound(id.to_owned()));
        }
        Ok(())
    }

    pub fn touch_profile(&self, id: &str, last_played: &str) -> Result<(), Error> {
        let conn = self.conn()?;
        conn.execute(
            "UPDATE profiles
             SET last_played = ?1,
                 last_played_at = CASE WHEN ?1 = 'Never' THEN 0 ELSE unixepoch() END
             WHERE id = ?2",
            params![last_played, id],
        )?;
        Ok(())
    }

    /// Replaces the mutable profile fields during a Time-Machine restore.
    pub fn replace_profile(&self, profile: &StoredProfile) -> Result<(), Error> {
        let conn = self.conn()?;
        let changed = conn.execute(
            "UPDATE profiles
             SET name = ?1, mc_version = ?2, loader = ?3, ram_gb = ?4,
                 hud_preset = ?5, renderer = ?6, last_played = ?7, pinned = ?8,
                 last_played_at = ?9
             WHERE id = ?10",
            params![
                profile.name,
                profile.mc_version,
                loader_key(profile.loader),
                profile.ram_gb,
                profile.hud_preset,
                renderer_key(profile.renderer),
                profile.last_played,
                i64::from(profile.pinned),
                profile.last_played_at,
                profile.id
            ],
        )?;
        if changed == 0 {
            return Err(Error::ProfileNotFound(profile.id.clone()));
        }
        Ok(())
    }

    pub fn set_renderer(&self, id: &str, renderer: RendererPreference) -> Result<(), Error> {
        let conn = self.conn()?;
        let changed = conn.execute(
            "UPDATE profiles SET renderer = ?1 WHERE id = ?2",
            params![renderer_key(renderer), id],
        )?;
        if changed == 0 {
            return Err(Error::ProfileNotFound(id.to_owned()));
        }
        Ok(())
    }

    pub fn set_hud_layout(&self, json: &str) -> Result<(), Error> {
        self.set_setting("hud_layout", json)
    }

    pub fn hud_layout(&self) -> Result<Option<String>, Error> {
        self.setting("hud_layout")
    }

    /// Stores a measured session. History is retained for lifetime playtime
    /// totals instead of pruning older sessions.
    pub fn insert_session_stats(&self, stats: &SessionStats) -> Result<(), Error> {
        let conn = self.conn()?;
        conn.execute(
            "INSERT INTO session_stats
                (profile_id, finished_at, seconds, frames, avg_fps, p1_low_fps, peak_fps, exit_code)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                stats.profile_id,
                stats.finished_at,
                stats.seconds,
                stats.frames,
                stats.avg_fps,
                stats.p1_low_fps,
                stats.peak_fps,
                stats.exit_code,
            ],
        )?;
        Ok(())
    }

    /// Complete measured session history, newest first.
    pub fn list_session_stats(&self) -> Result<Vec<SessionStats>, Error> {
        let conn = self.conn()?;
        let mut statement = conn.prepare(
            "SELECT profile_id, finished_at, seconds, frames, avg_fps, p1_low_fps, peak_fps, exit_code
             FROM session_stats ORDER BY finished_at DESC, id DESC",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(SessionStats {
                profile_id: row.get(0)?,
                finished_at: row.get(1)?,
                seconds: row.get(2)?,
                frames: u32::try_from(row.get::<_, i64>(3)?).unwrap_or(0),
                avg_fps: row.get(4)?,
                p1_low_fps: row.get(5)?,
                peak_fps: row.get(6)?,
                exit_code: row.get(7)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Stores one Performance Lab run. Runs are linked to the snapshot captured
    /// before the benchmark launch when available.
    pub fn insert_benchmark_run(&self, run: &BenchmarkRun) -> Result<i64, Error> {
        let conn = self.conn()?;
        conn.execute(
            "INSERT INTO benchmark_runs
                (profile_id, label, scene_id, scene_name, finished_at, mc_version,
                 loader, renderer, java_major, mod_count, snapshot_id, seconds,
                 frames, avg_fps, p1_low_fps, peak_fps, p95_frame_ms, p99_frame_ms,
                 slow_frame_pct, exit_code)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14,
                     ?15, ?16, ?17, ?18, ?19, ?20)",
            params![
                run.profile_id,
                run.label,
                run.scene_id,
                run.scene_name,
                run.finished_at,
                run.mc_version,
                loader_key(run.loader),
                renderer_key(run.renderer),
                i64::from(run.java_major),
                i64::from(run.mod_count),
                run.snapshot_id,
                run.seconds,
                i64::from(run.frames),
                run.avg_fps,
                run.p1_low_fps,
                run.peak_fps,
                run.p95_frame_ms,
                run.p99_frame_ms,
                run.slow_frame_pct,
                run.exit_code,
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    /// Complete Performance Lab history, newest first.
    pub fn list_benchmark_runs(&self) -> Result<Vec<BenchmarkRun>, Error> {
        let conn = self.conn()?;
        let mut statement = conn.prepare(
            "SELECT id, profile_id, label, scene_id, scene_name, finished_at,
                    mc_version, loader, renderer, java_major, mod_count, snapshot_id,
                    seconds, frames, avg_fps, p1_low_fps, peak_fps, p95_frame_ms,
                    p99_frame_ms, slow_frame_pct, exit_code
             FROM benchmark_runs ORDER BY finished_at DESC, id DESC",
        )?;
        let rows = statement.query_map([], |row| {
            let loader: String = row.get(7)?;
            let renderer: String = row.get(8)?;
            let java_major: i64 = row.get(9)?;
            let mod_count: i64 = row.get(10)?;
            Ok(BenchmarkRun {
                id: row.get(0)?,
                profile_id: row.get(1)?,
                label: row.get(2)?,
                scene_id: row.get(3)?,
                scene_name: row.get(4)?,
                finished_at: row.get(5)?,
                mc_version: row.get(6)?,
                loader: parse_loader(&loader),
                renderer: parse_renderer(&renderer),
                java_major: u8::try_from(java_major).unwrap_or(0),
                mod_count: u32::try_from(mod_count).unwrap_or(0),
                snapshot_id: row.get(11)?,
                seconds: row.get(12)?,
                frames: u32::try_from(row.get::<_, i64>(13)?).unwrap_or(0),
                avg_fps: row.get(14)?,
                p1_low_fps: row.get(15)?,
                peak_fps: row.get(16)?,
                p95_frame_ms: row.get(17)?,
                p99_frame_ms: row.get(18)?,
                slow_frame_pct: row.get(19)?,
                exit_code: row.get(20)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Stores one detected multiplayer server interval for a session.
    pub fn insert_server_playtime(
        &self,
        profile_id: &str,
        finished_at: i64,
        server_host: &str,
        seconds: f64,
    ) -> Result<(), Error> {
        if !seconds.is_finite() || seconds < 1.0 || server_host.is_empty() {
            return Ok(());
        }
        let conn = self.conn()?;
        conn.execute(
            "INSERT INTO server_playtime (profile_id, finished_at, server_host, seconds)
             VALUES (?1, ?2, ?3, ?4)",
            params![profile_id, finished_at, server_host, seconds],
        )?;
        Ok(())
    }

    /// Aggregated multiplayer playtime per server, most played first.
    pub fn server_playtime_summary(&self) -> Result<Vec<ServerPlaytimeSummary>, Error> {
        let conn = self.conn()?;
        let mut statement = conn.prepare(
            "SELECT server_host, SUM(seconds), COUNT(*), MAX(finished_at)
             FROM server_playtime
             GROUP BY server_host
             ORDER BY SUM(seconds) DESC, server_host ASC",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(ServerPlaytimeSummary {
                server_host: row.get(0)?,
                seconds: row.get(1)?,
                session_count: u32::try_from(row.get::<_, i64>(2)?).unwrap_or(u32::MAX),
                last_played_at: row.get(3)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Removes measured session history for a profile without removing the
    /// profile itself (used for explicit resets and custom profile deletion).
    pub fn clear_session_stats(&self, profile_id: &str) -> Result<(), Error> {
        let conn = self.conn()?;
        conn.execute(
            "DELETE FROM session_stats WHERE profile_id = ?1",
            params![profile_id],
        )?;
        conn.execute(
            "DELETE FROM server_playtime WHERE profile_id = ?1",
            params![profile_id],
        )?;
        Ok(())
    }

    /// Last measured session for a profile, newest first.
    pub fn latest_session_stats(&self, profile_id: &str) -> Result<Option<SessionStats>, Error> {
        let conn = self.conn()?;
        let mut statement = conn.prepare(
            "SELECT profile_id, finished_at, seconds, frames, avg_fps, p1_low_fps, peak_fps, exit_code
             FROM session_stats WHERE profile_id = ?1 ORDER BY id DESC LIMIT 1",
        )?;
        let mut rows = statement.query(params![profile_id])?;
        let Some(row) = rows.next()? else {
            return Ok(None);
        };
        Ok(Some(SessionStats {
            profile_id: row.get(0)?,
            finished_at: row.get(1)?,
            seconds: row.get(2)?,
            frames: u32::try_from(row.get::<_, i64>(3)?).unwrap_or(0),
            avg_fps: row.get(4)?,
            p1_low_fps: row.get(5)?,
            peak_fps: row.get(6)?,
            exit_code: row.get(7)?,
        }))
    }

    pub fn list_accounts(&self) -> Result<Vec<StoredAccount>, Error> {
        let conn = self.conn()?;
        let mut stmt =
            conn.prepare("SELECT uuid, name, kind, active, skin_hue FROM accounts ORDER BY active DESC, name ASC")?;
        let rows = stmt.query_map([], |row| {
            Ok(StoredAccount {
                uuid: row.get(0)?,
                name: row.get(1)?,
                kind: row.get(2)?,
                active: row.get::<_, i64>(3)? != 0,
                skin_hue: row.get(4)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn set_active_account(&self, uuid: &str) -> Result<(), Error> {
        let conn = self.conn()?;
        conn.execute(
            "UPDATE accounts SET active = CASE WHEN uuid = ?1 THEN 1 ELSE 0 END",
            params![uuid],
        )?;
        Ok(())
    }

    /// Inserts or updates an account; an active account becomes the only active one.
    pub fn upsert_account(&self, account: &StoredAccount) -> Result<(), Error> {
        let conn = self.conn()?;
        if account.active {
            conn.execute("UPDATE accounts SET active = 0", [])?;
        }
        conn.execute(
            "INSERT INTO accounts (uuid, name, kind, active, skin_hue)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(uuid) DO UPDATE SET
                name = excluded.name,
                kind = excluded.kind,
                active = excluded.active,
                skin_hue = excluded.skin_hue",
            params![
                account.uuid,
                account.name,
                account.kind,
                i64::from(account.active),
                account.skin_hue,
            ],
        )?;
        Ok(())
    }

    pub fn active_account(&self) -> Result<Option<StoredAccount>, Error> {
        Ok(self
            .list_accounts()?
            .into_iter()
            .find(|account| account.active))
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), Error> {
        let conn = self.conn()?;
        conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn setting(&self, key: &str) -> Result<Option<String>, Error> {
        let conn = self.conn()?;
        let mut stmt = conn.prepare("SELECT value FROM settings WHERE key = ?1")?;
        let mut rows = stmt.query(params![key])?;
        if let Some(row) = rows.next()? {
            return Ok(Some(row.get(0)?));
        }
        Ok(None)
    }
}

fn parse_loader(value: &str) -> LoaderKind {
    match value {
        "vantage_core" => LoaderKind::VantageCore,
        "fabric" => LoaderKind::Fabric,
        "ornithe" => LoaderKind::Ornithe,
        "neo_forge" => LoaderKind::NeoForge,
        "forge" => LoaderKind::Forge,
        "quilt" => LoaderKind::Quilt,
        _ => LoaderKind::Vanilla,
    }
}

fn loader_key(loader: LoaderKind) -> &'static str {
    match loader {
        LoaderKind::VantageCore => "vantage_core",
        LoaderKind::Fabric => "fabric",
        LoaderKind::Ornithe => "ornithe",
        LoaderKind::NeoForge => "neo_forge",
        LoaderKind::Forge => "forge",
        LoaderKind::Quilt => "quilt",
        LoaderKind::Vanilla => "vanilla",
    }
}

fn parse_renderer(value: &str) -> RendererPreference {
    match value {
        "vulkan" => RendererPreference::Vulkan,
        "opengl" => RendererPreference::Opengl,
        _ => RendererPreference::Auto,
    }
}

fn renderer_key(renderer: RendererPreference) -> &'static str {
    renderer.as_str()
}

fn table_columns(conn: &Connection, table: &str) -> Result<Vec<String>, Error> {
    let mut statement = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let names = statement
        .query_map([], |row| row.get::<_, String>(1))?
        .filter_map(Result::ok)
        .collect();
    Ok(names)
}

fn ensure_schema_columns(conn: &Connection) -> Result<(), Error> {
    let columns = table_columns(conn, "profiles")?;
    if !columns.iter().any(|column| column == "renderer") {
        conn.execute(
            "ALTER TABLE profiles ADD COLUMN renderer TEXT NOT NULL DEFAULT 'auto'",
            [],
        )?;
    }
    if !columns.iter().any(|column| column == "last_played_at") {
        backfill_profile_recency(conn)?;
    }
    let benchmark_names = table_columns(conn, "benchmark_runs")?;
    if !benchmark_names.iter().any(|column| column == "scene_id") {
        conn.execute("ALTER TABLE benchmark_runs ADD COLUMN scene_id TEXT", [])?;
    }
    if !benchmark_names.iter().any(|column| column == "scene_name") {
        conn.execute("ALTER TABLE benchmark_runs ADD COLUMN scene_name TEXT", [])?;
    }
    Ok(())
}

/// Adds `last_played_at` and backfills it from session history when available,
/// falling back to legacy seed labels for untouched starter profiles.
fn backfill_profile_recency(conn: &Connection) -> Result<(), Error> {
    conn.execute(
        "ALTER TABLE profiles ADD COLUMN last_played_at INTEGER NOT NULL DEFAULT 0",
        [],
    )?;
    conn.execute(
        "UPDATE profiles SET last_played_at = COALESCE(
            (SELECT MAX(finished_at) FROM session_stats
             WHERE session_stats.profile_id = profiles.id),
            CASE last_played
                WHEN 'just now' THEN unixepoch()
                WHEN '2h ago' THEN unixepoch() - 7200
                WHEN 'Yesterday' THEN unixepoch() - 86400
                WHEN 'Last week' THEN unixepoch() - 604800
                ELSE 0
            END
        ) WHERE last_played_at = 0 AND last_played <> 'Never'",
        [],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_benchmark_runs_and_removes_them_with_custom_profile() {
        let dir = std::env::temp_dir().join(format!("vantage-bench-store-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::open(&dir.join("v.db")).unwrap_or_else(|err| panic!("open: {err}"));
        let custom = StoredProfile {
            id: "bench-custom".to_owned(),
            name: "Benchmark profile".to_owned(),
            mc_version: "1.21.11".to_owned(),
            loader: LoaderKind::Fabric,
            ram_gb: 6,
            hud_preset: "Clean".to_owned(),
            renderer: RendererPreference::Opengl,
            last_played: "Never".to_owned(),
            last_played_at: 0,
            pinned: false,
        };
        store
            .insert_profile(&custom)
            .unwrap_or_else(|err| panic!("insert profile: {err}"));
        let run = BenchmarkRun {
            id: 0,
            profile_id: "bench-custom".to_owned(),
            label: "Baseline".to_owned(),
            scene_id: Some("village".to_owned()),
            scene_name: Some("Plains Village".to_owned()),
            finished_at: 1_700_000_000,
            mc_version: "1.21.11".to_owned(),
            loader: LoaderKind::Fabric,
            renderer: RendererPreference::Opengl,
            java_major: 25,
            mod_count: 14,
            snapshot_id: Some(3),
            seconds: 90.0,
            frames: 21_000,
            avg_fps: 233.3,
            p1_low_fps: 148.2,
            peak_fps: 390.0,
            p95_frame_ms: Some(9.8),
            p99_frame_ms: Some(13.1),
            slow_frame_pct: Some(0.8),
            exit_code: 0,
        };
        store
            .insert_benchmark_run(&run)
            .unwrap_or_else(|err| panic!("insert run: {err}"));
        let runs = store
            .list_benchmark_runs()
            .unwrap_or_else(|err| panic!("list runs: {err}"));
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].label, "Baseline");
        assert_eq!(runs[0].scene_id.as_deref(), Some("village"));
        assert_eq!(runs[0].scene_name.as_deref(), Some("Plains Village"));
        assert_eq!(runs[0].renderer, RendererPreference::Opengl);
        assert_eq!(runs[0].p95_frame_ms, Some(9.8));
        store
            .delete_profile("bench-custom")
            .unwrap_or_else(|err| panic!("delete profile: {err}"));
        assert_eq!(store.list_benchmark_runs().unwrap_or_default().len(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn seeds_once_and_persists_ram() {
        let dir = std::env::temp_dir().join(format!("vantage-store-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("v.db");
        let store = Store::open(&path).unwrap_or_else(|err| panic!("open: {err}"));
        let profiles = store.list_profiles().unwrap_or_default();
        assert_eq!(profiles.len(), 3);
        store
            .set_ram_gb("hypixel-189", 3)
            .unwrap_or_else(|err| panic!("ram: {err}"));
        drop(store);

        let reopened = Store::open(&path).unwrap_or_else(|err| panic!("reopen: {err}"));
        let profile = reopened
            .profile("hypixel-189")
            .unwrap_or_else(|err| panic!("profile: {err}"));
        assert_eq!(profile.ram_gb, 3);
        assert_eq!(reopened.list_profiles().unwrap_or_default().len(), 3);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn delete_profile_removes_stats_and_protects_ready_made_profiles() {
        let dir = std::env::temp_dir().join(format!("vantage-delete-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::open(&dir.join("v.db")).unwrap_or_else(|err| panic!("open: {err}"));
        let custom = StoredProfile {
            id: "custom-1".to_owned(),
            name: "My profile".to_owned(),
            mc_version: "1.21.4".to_owned(),
            loader: LoaderKind::Fabric,
            ram_gb: 4,
            hud_preset: "Clean".to_owned(),
            renderer: RendererPreference::Auto,
            last_played: "Never".to_owned(),
            last_played_at: 0,
            pinned: false,
        };
        store
            .insert_profile(&custom)
            .unwrap_or_else(|err| panic!("insert profile: {err}"));
        let stats = SessionStats {
            profile_id: "custom-1".to_owned(),
            finished_at: 1_700_000_000,
            seconds: 60.0,
            frames: 1200,
            avg_fps: 120.0,
            p1_low_fps: 80.0,
            peak_fps: 200.0,
            exit_code: 0,
        };
        store
            .insert_session_stats(&stats)
            .unwrap_or_else(|err| panic!("insert stats: {err}"));
        store
            .delete_profile("custom-1")
            .unwrap_or_else(|err| panic!("delete profile: {err}"));
        assert!(matches!(
            store.profile("custom-1"),
            Err(Error::ProfileNotFound(_))
        ));
        assert_eq!(
            store
                .latest_session_stats("custom-1")
                .unwrap_or_else(|err| panic!("stats: {err}")),
            None
        );

        assert!(matches!(
            store.delete_profile("hypixel-189"),
            Err(Error::ReadyMadeProfile)
        ));
        assert!(store.profile("hypixel-189").is_ok());

        store
            .clear_session_stats("hypixel-189")
            .unwrap_or_else(|err| panic!("clear stats: {err}"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn upgrades_legacy_smp_profile_to_12111() {
        let dir = std::env::temp_dir().join(format!("vantage-smp-upgrade-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("v.db");
        let store = Store::open(&path).unwrap_or_else(|err| panic!("open: {err}"));
        {
            let conn = store.conn().unwrap_or_else(|err| panic!("conn: {err}"));
            conn.execute(
                "UPDATE profiles
                 SET name = 'SMP 1.21.4 Fabric', mc_version = '1.21.4', renderer = 'auto'
                 WHERE id = 'smp-1214'",
                [],
            )
            .unwrap_or_else(|err| panic!("reset legacy row: {err}"));
        }
        drop(store);
        let reopened = Store::open(&path).unwrap_or_else(|err| panic!("reopen: {err}"));
        let profile = reopened
            .profile("smp-1214")
            .unwrap_or_else(|err| panic!("smp: {err}"));
        assert_eq!(profile.name, "Performance 1.21.11 Fabric");
        assert_eq!(profile.mc_version, "1.21.11");
        assert_eq!(profile.loader, LoaderKind::Fabric);
        assert_eq!(profile.renderer, RendererPreference::Opengl);
        {
            let conn = reopened.conn().unwrap_or_else(|err| panic!("conn: {err}"));
            conn.execute(
                "UPDATE profiles SET name = 'SMP 1.21.11 Fabric' WHERE id = 'smp-1214'",
                [],
            )
            .unwrap_or_else(|err| panic!("reset old name: {err}"));
        }
        drop(reopened);
        let renamed = Store::open(&path).unwrap_or_else(|err| panic!("reopen renamed: {err}"));
        assert_eq!(
            renamed
                .profile("smp-1214")
                .unwrap_or_else(|err| panic!("smp renamed: {err}"))
                .name,
            "Performance 1.21.11 Fabric"
        );
        {
            let conn = renamed.conn().unwrap_or_else(|err| panic!("conn: {err}"));
            conn.execute(
                "UPDATE profiles SET name = 'Performance' WHERE id = 'smp-1214'",
                [],
            )
            .unwrap_or_else(|err| panic!("reset short name: {err}"));
        }
        drop(renamed);
        let renamed_again =
            Store::open(&path).unwrap_or_else(|err| panic!("reopen short name: {err}"));
        assert_eq!(
            renamed_again
                .profile("smp-1214")
                .unwrap_or_else(|err| panic!("smp renamed again: {err}"))
                .name,
            "Performance 1.21.11 Fabric"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn aggregates_server_playtime_and_clears_with_profile() {
        let dir = std::env::temp_dir().join(format!("vantage-server-stats-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::open(&dir.join("v.db")).unwrap_or_else(|err| panic!("open: {err}"));
        let custom = StoredProfile {
            id: "srv-1".to_owned(),
            name: "Server profile".to_owned(),
            mc_version: "1.21.4".to_owned(),
            loader: LoaderKind::Fabric,
            ram_gb: 4,
            hud_preset: "Clean".to_owned(),
            renderer: RendererPreference::Auto,
            last_played: "Never".to_owned(),
            last_played_at: 0,
            pinned: false,
        };
        store
            .insert_profile(&custom)
            .unwrap_or_else(|err| panic!("insert profile: {err}"));
        store
            .insert_server_playtime("srv-1", 1_700_000_100, "mc.hypixel.net", 300.0)
            .unwrap_or_else(|err| panic!("server 1: {err}"));
        store
            .insert_server_playtime("srv-1", 1_700_000_200, "mc.hypixel.net", 200.0)
            .unwrap_or_else(|err| panic!("server 2: {err}"));
        store
            .insert_server_playtime("srv-1", 1_700_000_300, "play.example.net", 50.0)
            .unwrap_or_else(|err| panic!("server 3: {err}"));
        // Sub-second blips and invalid hosts are ignored.
        store
            .insert_server_playtime("srv-1", 1_700_000_400, "short.example", 0.4)
            .unwrap_or_else(|err| panic!("short: {err}"));
        store
            .insert_server_playtime("srv-1", 1_700_000_500, "", 50.0)
            .unwrap_or_else(|err| panic!("empty host: {err}"));
        let summary = store
            .server_playtime_summary()
            .unwrap_or_else(|err| panic!("summary: {err}"));
        assert_eq!(summary.len(), 2);
        assert_eq!(summary[0].server_host, "mc.hypixel.net");
        assert!((summary[0].seconds - 500.0).abs() < f64::EPSILON);
        assert_eq!(summary[0].session_count, 2);
        assert_eq!(summary[0].last_played_at, 1_700_000_200);
        assert_eq!(summary[1].server_host, "play.example.net");
        store
            .delete_profile("srv-1")
            .unwrap_or_else(|err| panic!("delete: {err}"));
        let after_delete = store
            .server_playtime_summary()
            .unwrap_or_else(|err| panic!("summary after delete: {err}"));
        assert_eq!(after_delete.len(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn backfills_profile_recency_from_sessions_and_touch_updates_it() {
        let dir = std::env::temp_dir().join(format!("vantage-recency-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_else(|err| panic!("mkdir: {err}"));
        let path = dir.join("v.db");
        {
            let conn = Connection::open(&path).unwrap_or_else(|err| panic!("raw open: {err}"));
            conn.execute_batch(
                "CREATE TABLE profiles (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    mc_version TEXT NOT NULL,
                    loader TEXT NOT NULL,
                    ram_gb INTEGER NOT NULL DEFAULT 4,
                    hud_preset TEXT NOT NULL DEFAULT 'Minimal PvP',
                    last_played TEXT NOT NULL DEFAULT 'Never',
                    pinned INTEGER NOT NULL DEFAULT 0,
                    created_at INTEGER NOT NULL DEFAULT 0
                );
                CREATE TABLE session_stats (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    profile_id TEXT NOT NULL,
                    finished_at INTEGER NOT NULL,
                    seconds REAL NOT NULL,
                    frames INTEGER NOT NULL,
                    avg_fps REAL NOT NULL,
                    p1_low_fps REAL NOT NULL,
                    peak_fps REAL NOT NULL,
                    exit_code INTEGER NOT NULL
                );
                INSERT INTO profiles (id, name, mc_version, loader, last_played, pinned)
                VALUES ('older', 'Older', '1.8.9', 'vanilla', 'just now', 1),
                       ('newer', 'Newer', '1.21.4', 'vanilla', 'just now', 0),
                       ('never', 'Never', '1.20.4', 'vanilla', 'Never', 0);
                INSERT INTO session_stats
                    (profile_id, finished_at, seconds, frames, avg_fps, p1_low_fps, peak_fps, exit_code)
                VALUES ('older', 1700000100, 60, 100, 100, 80, 120, 0),
                       ('newer', 1700000200, 60, 100, 100, 80, 120, 0);",
            )
            .unwrap_or_else(|err| panic!("seed old schema: {err}"));
        }
        let store = Store::open(&path).unwrap_or_else(|err| panic!("open migrated: {err}"));
        let ordered = store.list_profiles().unwrap_or_default();
        assert_eq!(
            ordered
                .iter()
                .map(|profile| profile.id.as_str())
                .collect::<Vec<_>>(),
            vec!["newer", "older", "never"]
        );
        assert_eq!(ordered[0].last_played_at, 1_700_000_200);
        assert_eq!(ordered[1].last_played_at, 1_700_000_100);
        assert_eq!(ordered[2].last_played_at, 0);

        store
            .touch_profile("never", "just now")
            .unwrap_or_else(|err| panic!("touch: {err}"));
        let touched = store.list_profiles().unwrap_or_default();
        assert_eq!(touched[0].id, "never");
        assert!(touched[0].last_played_at > 1_700_000_200);
        store
            .touch_profile("never", "Never")
            .unwrap_or_else(|err| panic!("reset: {err}"));
        let reset = store
            .profile("never")
            .unwrap_or_else(|err| panic!("profile: {err}"));
        assert_eq!(reset.last_played_at, 0);
        assert_eq!(reset.last_played, "Never");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn keeps_full_session_history_for_playtime_totals() {
        let dir = std::env::temp_dir().join(format!("vantage-stats-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::open(&dir.join("v.db")).unwrap_or_else(|err| panic!("open: {err}"));
        for index in 0..25_u32 {
            let stats = SessionStats {
                profile_id: "hypixel-189".to_owned(),
                finished_at: 1_700_000_000 + i64::from(index),
                seconds: 60.0 + f64::from(index),
                frames: 240_000,
                avg_fps: 295.4,
                p1_low_fps: 188.2,
                peak_fps: 612.0,
                exit_code: 0,
            };
            store
                .insert_session_stats(&stats)
                .unwrap_or_else(|err| panic!("insert: {err}"));
        }
        let history = store
            .list_session_stats()
            .unwrap_or_else(|err| panic!("history: {err}"));
        assert_eq!(history.len(), 25);
        assert_eq!(history[0].finished_at, 1_700_000_024);
        assert_eq!(history[24].finished_at, 1_700_000_000);
        let latest = store
            .latest_session_stats("hypixel-189")
            .unwrap_or_else(|err| panic!("latest: {err}"));
        assert_eq!(latest.map(|stats| stats.seconds), Some(84.0));
        assert_eq!(
            store.latest_session_stats("missing").unwrap_or_default(),
            None
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
