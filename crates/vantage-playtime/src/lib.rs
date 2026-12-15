#![allow(
    clippy::missing_errors_doc,
    clippy::must_use_candidate,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

//! Local playtime aggregation and optional singleplayer world-stat scanning.
//!
//! Vantage only records sessions it launched. The frame agent's sampled
//! `seconds` value is treated as active playtime: frames are sampled while the
//! game renders, and stalls longer than one second are excluded by the agent.
//! This crate never performs network I/O; the world scan reads local save files
//! only when the caller explicitly invokes it.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use serde_json::Value;

/// Number of days returned in the recent activity chart.
pub const ACTIVITY_DAYS: usize = 30;
/// Maximum number of recent sessions returned for the timeline.
pub const RECENT_SESSION_LIMIT: usize = 10;

const SECONDS_PER_DAY: i64 = 86_400;
const TICKS_PER_SECOND: f64 = 20.0;
const MAX_STATS_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq)]
pub struct SessionSample {
    pub profile_id: String,
    pub finished_at: i64,
    pub seconds: f64,
    pub frames: u32,
    pub avg_fps: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProfilePlaytime {
    pub profile_id: String,
    pub seconds: f64,
    pub frames: u64,
    pub session_count: u32,
    pub last_session_at: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecentSession {
    pub profile_id: String,
    pub finished_at: i64,
    pub seconds: f64,
    pub frames: u32,
    pub avg_fps: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DailyPlaytime {
    pub day: String,
    pub seconds: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlaytimeSummary {
    pub total_seconds: f64,
    pub total_frames: u64,
    pub session_count: u32,
    pub profile_count: u32,
    pub average_session_seconds: f64,
    pub longest_session_seconds: f64,
    pub most_played_profile_id: Option<String>,
    pub first_session_at: Option<i64>,
    pub last_session_at: Option<i64>,
    pub profiles: Vec<ProfilePlaytime>,
    pub recent_sessions: Vec<RecentSession>,
    pub activity: Vec<DailyPlaytime>,
}

#[derive(Default)]
struct ProfileAggregate {
    seconds: f64,
    frames: u64,
    session_count: u32,
    last_session_at: i64,
}

/// Aggregates the complete local session history into lifetime playtime totals,
/// per-profile breakdown, recent sessions and a 30-day activity series.
pub fn summarize(samples: &[SessionSample], now_unix: i64) -> PlaytimeSummary {
    let mut total_seconds = 0.0_f64;
    let mut total_frames = 0_u64;
    let mut session_count = 0_u32;
    let mut longest_session_seconds = 0.0_f64;
    let mut first_session_at: Option<i64> = None;
    let mut last_session_at: Option<i64> = None;
    let mut profiles_map: BTreeMap<String, ProfileAggregate> = BTreeMap::new();
    let mut recent_sessions = Vec::with_capacity(samples.len());

    let today = now_unix.div_euclid(SECONDS_PER_DAY);
    let activity_days = i64::try_from(ACTIVITY_DAYS).unwrap_or(30);
    let first_day = today - (activity_days - 1);
    let mut daily: BTreeMap<i64, f64> = (first_day..=today).map(|day| (day, 0.0)).collect();

    for sample in samples {
        if !sample.seconds.is_finite() || sample.seconds <= 0.0 {
            continue;
        }
        let seconds = sample.seconds;
        total_seconds += seconds;
        total_frames += u64::from(sample.frames);
        session_count = session_count.saturating_add(1);
        longest_session_seconds = longest_session_seconds.max(seconds);
        first_session_at = Some(first_session_at.map_or(sample.finished_at, |current| {
            current.min(sample.finished_at)
        }));
        last_session_at = Some(last_session_at.map_or(sample.finished_at, |current| {
            current.max(sample.finished_at)
        }));

        let aggregate = profiles_map.entry(sample.profile_id.clone()).or_default();
        aggregate.seconds += seconds;
        aggregate.frames += u64::from(sample.frames);
        aggregate.session_count = aggregate.session_count.saturating_add(1);
        if aggregate.last_session_at == 0 || sample.finished_at > aggregate.last_session_at {
            aggregate.last_session_at = sample.finished_at;
        }

        recent_sessions.push(RecentSession {
            profile_id: sample.profile_id.clone(),
            finished_at: sample.finished_at,
            seconds,
            frames: sample.frames,
            avg_fps: sample.avg_fps,
        });

        let day = sample.finished_at.div_euclid(SECONDS_PER_DAY);
        if let Some(bucket) = daily.get_mut(&day) {
            *bucket += seconds;
        }
    }

    let mut profiles: Vec<ProfilePlaytime> = profiles_map
        .into_iter()
        .map(|(profile_id, aggregate)| ProfilePlaytime {
            profile_id,
            seconds: aggregate.seconds,
            frames: aggregate.frames,
            session_count: aggregate.session_count,
            last_session_at: aggregate.last_session_at,
        })
        .collect();
    profiles.sort_by(|left, right| {
        right
            .seconds
            .partial_cmp(&left.seconds)
            .unwrap_or(Ordering::Equal)
            .then_with(|| right.session_count.cmp(&left.session_count))
            .then_with(|| left.profile_id.cmp(&right.profile_id))
    });

    recent_sessions.sort_by(|left, right| {
        right
            .finished_at
            .cmp(&left.finished_at)
            .then_with(|| left.profile_id.cmp(&right.profile_id))
    });
    recent_sessions.truncate(RECENT_SESSION_LIMIT);

    let activity = daily
        .into_iter()
        .map(|(day, seconds)| DailyPlaytime {
            day: day_key(day),
            seconds,
        })
        .collect();

    let profile_count = u32::try_from(profiles.len()).unwrap_or(u32::MAX);
    let average_session_seconds = if session_count > 0 {
        total_seconds / f64::from(session_count)
    } else {
        0.0
    };

    PlaytimeSummary {
        total_seconds,
        total_frames,
        session_count,
        profile_count,
        average_session_seconds,
        longest_session_seconds,
        most_played_profile_id: profiles.first().map(|profile| profile.profile_id.clone()),
        first_session_at,
        last_session_at,
        profiles,
        recent_sessions,
        activity,
    }
}

/// One directory containing Minecraft worlds (`saves/<world>/stats/*.json`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldRoot {
    pub label: String,
    pub saves_dir: PathBuf,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LocalWorldPlaytime {
    pub name: String,
    pub source: String,
    pub seconds: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LocalWorldScan {
    pub roots_scanned: u32,
    pub worlds_scanned: u32,
    pub stats_files_scanned: u32,
    pub total_seconds: f64,
    pub worlds: Vec<LocalWorldPlaytime>,
}

/// Default singleplayer saves directory for the official Minecraft launcher.
pub fn official_launcher_saves() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA").map(|base| PathBuf::from(base).join(".minecraft").join("saves"))
    }
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME").map(|base| {
            PathBuf::from(base)
                .join("Library")
                .join("Application Support")
                .join("minecraft")
                .join("saves")
        })
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        std::env::var_os("HOME").map(|base| PathBuf::from(base).join(".minecraft").join("saves"))
    }
}

/// Scans local singleplayer world statistic files. For each world, stats for
/// known account UUIDs are summed; if none match, the longest single player
/// record is used so multi-player households do not double-count.
pub fn scan_local_worlds(roots: &[WorldRoot], known_account_ids: &[String]) -> LocalWorldScan {
    let known: Vec<String> = known_account_ids
        .iter()
        .map(|id| normalize_account_id(id))
        .filter(|id| !id.is_empty())
        .collect();
    let mut worlds = Vec::new();
    let mut roots_scanned = 0_u32;
    let mut worlds_scanned = 0_u32;
    let mut stats_files_scanned = 0_u32;

    for root in roots {
        if !root.saves_dir.is_dir() {
            continue;
        }
        roots_scanned = roots_scanned.saturating_add(1);
        let Ok(entries) = fs::read_dir(&root.saves_dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if !file_type.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let stats_dir = entry.path().join("stats");
            let Some((seconds, files_read)) = world_playtime(&stats_dir, &known) else {
                continue;
            };
            stats_files_scanned = stats_files_scanned.saturating_add(files_read);
            worlds_scanned = worlds_scanned.saturating_add(1);
            worlds.push(LocalWorldPlaytime {
                name,
                source: root.label.clone(),
                seconds,
            });
        }
    }

    worlds.sort_by(|left, right| {
        right
            .seconds
            .partial_cmp(&left.seconds)
            .unwrap_or(Ordering::Equal)
            .then_with(|| left.source.cmp(&right.source))
            .then_with(|| left.name.cmp(&right.name))
    });
    let total_seconds = worlds.iter().map(|world| world.seconds).sum();

    LocalWorldScan {
        roots_scanned,
        worlds_scanned,
        stats_files_scanned,
        total_seconds,
        worlds,
    }
}

fn world_playtime(stats_dir: &std::path::Path, known: &[String]) -> Option<(f64, u32)> {
    if !stats_dir.is_dir() {
        return None;
    }
    let entries = fs::read_dir(stats_dir).ok()?;
    let mut files_read = 0_u32;
    let mut known_sum = 0.0_f64;
    let mut known_found = false;
    let mut longest = 0.0_f64;

    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if !file_type.is_file() {
            continue;
        }
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if metadata.len() > MAX_STATS_BYTES {
            continue;
        }
        let Ok(bytes) = fs::read(&path) else {
            continue;
        };
        let Ok(value) = serde_json::from_slice::<Value>(&bytes) else {
            continue;
        };
        let Some(ticks) = extract_play_ticks(&value) else {
            continue;
        };
        files_read = files_read.saturating_add(1);
        let seconds = ticks as f64 / TICKS_PER_SECOND;
        let stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .map(normalize_account_id)
            .unwrap_or_default();
        if !stem.is_empty() && known.iter().any(|id| id == &stem) {
            known_sum += seconds;
            known_found = true;
        }
        if seconds > longest {
            longest = seconds;
        }
    }

    if files_read == 0 {
        return None;
    }
    Some((if known_found { known_sum } else { longest }, files_read))
}

fn normalize_account_id(id: &str) -> String {
    id.chars()
        .filter(|ch| *ch != '-')
        .flat_map(char::to_lowercase)
        .collect()
}

fn extract_play_ticks(value: &Value) -> Option<u64> {
    const KEYS: [&str; 6] = [
        "minecraft:play_time",
        "minecraft:play_one_minute",
        "play_time",
        "play_one_minute",
        "stat.playOneMinute",
        "stat.play_time",
    ];
    for key in KEYS {
        if let Some(ticks) = find_key(value, key) {
            return Some(ticks);
        }
    }
    None
}

fn find_key(value: &Value, key: &str) -> Option<u64> {
    match value {
        Value::Object(map) => {
            if let Some(found) = map.get(key).and_then(as_ticks) {
                return Some(found);
            }
            for child in map.values() {
                if let Some(found) = find_key(child, key) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(items) => items.iter().find_map(|item| find_key(item, key)),
        _ => None,
    }
}

fn as_ticks(value: &Value) -> Option<u64> {
    match value {
        Value::Number(number) => number
            .as_u64()
            .or_else(|| number.as_i64().and_then(|v| u64::try_from(v).ok()))
            .or_else(|| {
                number
                    .as_f64()
                    .filter(|v| v.is_finite() && *v >= 0.0)
                    .map(|v| v.round() as u64)
            }),
        _ => None,
    }
}

fn day_key(day: i64) -> String {
    let (year, month, day_of_month) = civil_from_days(day);
    format!("{year:04}-{month:02}-{day_of_month:02}")
}

/// Converts days since 1970-01-01 into a proleptic Gregorian date.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { year + 1 } else { year };
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(profile_id: &str, finished_at: i64, seconds: f64) -> SessionSample {
        SessionSample {
            profile_id: profile_id.to_owned(),
            finished_at,
            seconds,
            frames: 1200,
            avg_fps: 120.0,
        }
    }

    #[test]
    fn aggregates_lifetime_playtime_and_activity() {
        let now = 1_700_000_000_i64;
        let samples = vec![
            sample("p1", now - 60, 3600.0),
            sample("p1", now - 200_000, 1800.0),
            sample("p2", now - 600, 7200.0),
            sample("p2", now - 900, 0.0),
        ];
        let summary = summarize(&samples, now);
        assert_eq!(summary.session_count, 3);
        assert!((summary.total_seconds - 12_600.0).abs() < f64::EPSILON);
        assert!((summary.average_session_seconds - 4200.0).abs() < f64::EPSILON);
        assert!((summary.longest_session_seconds - 7200.0).abs() < f64::EPSILON);
        assert_eq!(summary.profiles.len(), 2);
        assert_eq!(summary.profiles[0].profile_id, "p2");
        assert_eq!(summary.profiles[1].profile_id, "p1");
        assert_eq!(summary.most_played_profile_id.as_deref(), Some("p2"));
        assert_eq!(summary.activity.len(), ACTIVITY_DAYS);
        assert_eq!(
            summary.activity.last().map(|day| day.day.as_str()),
            Some("2023-11-14")
        );
        assert!(
            summary
                .activity
                .last()
                .is_some_and(|day| (day.seconds - 10_800.0).abs() < f64::EPSILON)
        );
        assert!(summary.recent_sessions.len() <= RECENT_SESSION_LIMIT);
        assert_eq!(summary.recent_sessions[0].profile_id, "p1");
    }

    #[test]
    fn empty_history_reports_zeroes() {
        let summary = summarize(&[], 1_700_000_000);
        assert_eq!(summary.session_count, 0);
        assert_eq!(summary.total_seconds, 0.0);
        assert_eq!(summary.most_played_profile_id, None);
        assert_eq!(summary.first_session_at, None);
        assert_eq!(summary.activity.len(), ACTIVITY_DAYS);
    }

    #[test]
    fn formats_utc_day_keys() {
        assert_eq!(day_key(0), "1970-01-01");
        assert_eq!(day_key(19_723), "2024-01-01");
    }

    #[test]
    fn scans_worlds_with_known_accounts_and_fallback() {
        let root =
            std::env::temp_dir().join(format!("vantage-playtime-worlds-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let saves = root.join("saves");
        let known = "0f1c2d3e-4a5b-6c7d-8e9f-0a1b2c3d4e5f";
        let other = "9a8b7c6d-5e4f-3a2b-1c0d-9e8f7a6b5c4d";

        let world = saves.join("Survival");
        let stats = world.join("stats");
        ok(fs::create_dir_all(&stats));
        ok(fs::write(
            stats.join(format!("{known}.json")),
            br#"{"stats":{"minecraft:custom":{"minecraft:play_time":24000}}}"#,
        ));
        ok(fs::write(
            stats.join(format!("{other}.json")),
            br#"{"stats":{"minecraft:custom":{"minecraft:play_time":48000}}}"#,
        ));

        let old_world = saves.join("Legacy");
        let old_stats = old_world.join("stats");
        ok(fs::create_dir_all(&old_stats));
        ok(fs::write(
            old_stats.join(format!("{other}.json")),
            br#"{"stat.playOneMinute":1200}"#,
        ));

        let scan = scan_local_worlds(
            &[WorldRoot {
                label: "Test root".to_owned(),
                saves_dir: saves,
            }],
            &[known.to_owned()],
        );
        assert_eq!(scan.roots_scanned, 1);
        assert_eq!(scan.worlds_scanned, 2);
        assert_eq!(scan.stats_files_scanned, 3);
        assert!((scan.total_seconds - (1200.0 + 60.0)).abs() < f64::EPSILON);
        assert_eq!(scan.worlds[0].name, "Survival");
        assert!((scan.worlds[0].seconds - 1200.0).abs() < f64::EPSILON);
        assert_eq!(scan.worlds[1].name, "Legacy");
        assert!((scan.worlds[1].seconds - 60.0).abs() < f64::EPSILON);

        let _ = fs::remove_dir_all(&root);
    }

    #[allow(clippy::needless_pass_by_value)]
    fn ok(result: std::io::Result<()>) {
        assert!(result.is_ok());
    }
}
