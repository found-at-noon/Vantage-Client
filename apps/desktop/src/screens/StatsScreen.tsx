import {
  BarChart3,
  ChevronDown,
  Clock3,
  FolderOpen,
  Info,
  RefreshCw,
  Search,
  Server,
} from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useState } from "react";
import { Pill, StatTile } from "../components/common";
import { PerformanceLab } from "../components/PerformanceLab";
import {
  formatDateTime,
  formatDayLabel,
  formatDuration,
  formatMonthDay,
  formatShortDate,
} from "../lib/format";
import { api } from "../lib/ipc";
import type {
  LocalWorldScan,
  PlaytimeStats,
  ProfileSummary,
  ServerPlaytime,
} from "../lib/types";

interface Props {
  profiles: ProfileSummary[];
  activeProfileId: string;
  refreshKey: number;
  reduceMotion: boolean;
  onStartBenchmark: (
    profileId: string,
    label: string,
    sceneId: string | null,
  ) => Promise<void>;
  onProfileRestored: () => void;
  onNotify: (message: string) => void;
}

type StatsView = "playtime" | "lab";

export function StatsScreen({
  profiles,
  activeProfileId,
  refreshKey,
  reduceMotion,
  onStartBenchmark,
  onProfileRestored,
  onNotify,
}: Props) {
  const [view, setView] = useState<StatsView>("playtime");
  const [labReload, setLabReload] = useState(0);
  const [stats, setStats] = useState<PlaytimeStats | null>(null);
  const [loading, setLoading] = useState(true);
  const [scan, setScan] = useState<LocalWorldScan | null>(null);
  const [scanning, setScanning] = useState(false);
  const [moreServersOpen, setMoreServersOpen] = useState(false);
  const [moreSessionsOpen, setMoreSessionsOpen] = useState(false);
  const [moreProfilesOpen, setMoreProfilesOpen] = useState(false);

  const loadStats = () => {
    setLoading(true);
    void api
      .playtimeStats()
      .then(setStats)
      .catch((error: unknown) =>
        onNotify(error instanceof Error ? error.message : "Could not load playtime stats"),
      )
      .finally(() => setLoading(false));
  };

  useEffect(() => {
    let alive = true;
    setLoading(true);
    void api
      .playtimeStats()
      .then((next) => {
        if (alive) setStats(next);
      })
      .catch((error: unknown) => {
        if (alive) {
          onNotify(error instanceof Error ? error.message : "Could not load playtime stats");
        }
      })
      .finally(() => {
        if (alive) setLoading(false);
      });
    return () => {
      alive = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [refreshKey]);

  const handleScan = () => {
    setScanning(true);
    void api
      .scanLocalWorlds()
      .then((result) => {
        setScan(result);
        onNotify(
          result.worldsScanned > 0
            ? `Scanned ${result.worldsScanned} local world${result.worldsScanned === 1 ? "" : "s"}`
            : "No local singleplayer world stats matched",
        );
      })
      .catch((error: unknown) =>
        onNotify(error instanceof Error ? error.message : "Could not scan local worlds"),
      )
      .finally(() => setScanning(false));
  };

  const hasSessions = Boolean(stats && stats.sessionCount > 0);
  const maxProfileSeconds = Math.max(
    1,
    ...(stats?.profiles.map((profile) => profile.seconds) ?? [0]),
  );
  const maxActivitySeconds = Math.max(
    1,
    ...(stats?.activity.map((day) => day.seconds) ?? [0]),
  );
  const maxServerSeconds = Math.max(
    1,
    ...(stats?.servers.map((server) => server.seconds) ?? [0]),
  );
  const sortedProfiles = [...(stats?.profiles ?? [])].sort(
    (left, right) =>
      right.seconds - left.seconds ||
      right.sessionCount - left.sessionCount ||
      left.name.localeCompare(right.name),
  );
  const visibleProfiles = sortedProfiles.slice(0, 3);
  const additionalProfiles = sortedProfiles.slice(3);
  const sortedServers = [...(stats?.servers ?? [])].sort(
    (left, right) =>
      right.lastPlayedAt - left.lastPlayedAt ||
      right.seconds - left.seconds ||
      left.serverHost.localeCompare(right.serverHost),
  );
  const recentServers = sortedServers.slice(0, 3);
  const additionalServers = sortedServers.slice(3);
  const sortedSessions = [...(stats?.recentSessions ?? [])].sort(
    (left, right) =>
      right.finishedAt - left.finishedAt ||
      right.seconds - left.seconds ||
      left.profileId.localeCompare(right.profileId),
  );
  const visibleSessions = sortedSessions.slice(0, 3);
  const additionalSessions = sortedSessions.slice(3);
  const shownSessionCount = moreSessionsOpen
    ? sortedSessions.length
    : Math.min(visibleSessions.length, 3);
  const activityTotal = stats?.activity.reduce((sum, day) => sum + day.seconds, 0) ?? 0;
  const activity = stats?.activity ?? [];
  const firstTrackedYear =
    stats?.firstSessionAt != null ? new Date(stats.firstSessionAt * 1000).getFullYear() : null;

  const profileRow = (profile: PlaytimeStats["profiles"][number]) => {
    const share = (profile.seconds / maxProfileSeconds) * 100;
    return (
      <div className="playtime-row">
        <div className="playtime-row-top">
          <div className="min-w-0">
            <div className="row-title truncate">{profile.name}</div>
            <div className="row-sub mono">
              {profile.mcVersion ? `${profile.mcVersion} · ` : ""}
              {profile.sessionCount} session
              {profile.sessionCount === 1 ? "" : "s"}
              {profile.lastSessionAt > 0
                ? ` · last ${formatShortDate(profile.lastSessionAt)}`
                : ""}
            </div>
          </div>
          <div className="playtime-value mono">{formatDuration(profile.seconds)}</div>
        </div>
        <div className="meter" aria-hidden="true">
          <span style={{ width: `${share}%` }} />
        </div>
      </div>
    );
  };

  const serverRow = (server: ServerPlaytime) => {
    const share = (server.seconds / maxServerSeconds) * 100;
    return (
      <div className="playtime-row">
        <div className="playtime-row-top">
          <div className="min-w-0 flex items-center gap-3">
            <Server size={15} className="world-icon" />
            <div className="min-w-0">
              <div className="row-title mono truncate">{server.serverHost}</div>
              <div className="row-sub">
                <span className="num">{server.sessionCount}</span> session
                {server.sessionCount === 1 ? "" : "s"}
                {server.lastPlayedAt > 0
                  ? ` · last ${formatShortDate(server.lastPlayedAt)}`
                  : ""}
              </div>
            </div>
          </div>
          <div className="playtime-value mono">{formatDuration(server.seconds)}</div>
        </div>
        <div className="meter" aria-hidden="true">
          <span style={{ width: `${share}%` }} />
        </div>
      </div>
    );
  };

  const sessionRow = (session: PlaytimeStats["recentSessions"][number]) => (
    <div className="session-row">
      <span className="session-dot" aria-hidden="true" />
      <div className="min-w-0 flex-1">
        <div className="row-title truncate">{session.profileName}</div>
        <div className="row-sub mono">
          {formatDateTime(session.finishedAt)} · {session.frames.toLocaleString()} frames ·{" "}
          {session.avgFps.toFixed(0)} fps
        </div>
      </div>
      <div className="session-duration mono">{formatDuration(session.seconds)}</div>
    </div>
  );

  return (
    <div className="page-wrap stats-page">
      <div className="page-header">
        <div>
          <h1 className="page-title">Stats</h1>
          <p className="page-sub">
            Frame-sampled playtime and local performance trials · SQLite only · nothing uploaded
          </p>
        </div>
        <div className="chip-row">
          <Pill tone="ready" dot>
            Local only
          </Pill>
          <button
            type="button"
            className="btn btn--sm"
            disabled={view === "playtime" && loading}
            onClick={() => {
              if (view === "lab") {
                setLabReload((current) => current + 1);
              } else {
                loadStats();
              }
            }}
          >
            <RefreshCw size={13} />{" "}
            {view === "playtime" && loading ? "Refreshing…" : "Refresh"}
          </button>
        </div>
      </div>

      <div className="chip-row stats-tabs" role="tablist" aria-label="Stats sections">
        <button
          type="button"
          role="tab"
          className="chip"
          aria-selected={view === "playtime"}
          aria-pressed={view === "playtime"}
          onClick={() => setView("playtime")}
        >
          Playtime
        </button>
        <button
          type="button"
          role="tab"
          className="chip"
          aria-selected={view === "lab"}
          aria-pressed={view === "lab"}
          onClick={() => setView("lab")}
        >
          Performance Lab
        </button>
      </div>

      {view === "lab" ? (
        <PerformanceLab
          profiles={profiles}
          activeProfileId={activeProfileId}
          refreshKey={refreshKey + labReload}
          onStartBenchmark={onStartBenchmark}
          onProfileRestored={onProfileRestored}
          onNotify={onNotify}
        />
      ) : (
        <div className="stats-content">
        <section className="stats-row" aria-label="Lifetime playtime summary">
          <StatTile
            label="Total active playtime"
            value={stats ? formatDuration(stats.totalSeconds) : "—"}
            unit={stats ? "sampled" : undefined}
          />
          <StatTile
            label="Sessions"
            value={stats ? stats.sessionCount.toLocaleString() : "—"}
            unit={stats ? "recorded" : undefined}
          />
          <StatTile
            label="Average session"
            value={hasSessions && stats ? formatDuration(stats.averageSessionSeconds) : "—"}
          />
          <StatTile
            label="Longest session"
            value={hasSessions && stats ? formatDuration(stats.longestSessionSeconds) : "—"}
          />
          <StatTile
            label="Tracked since"
            value={
              stats?.firstSessionAt != null
                ? formatMonthDay(stats.firstSessionAt)
                : "—"
            }
            unit={
              firstTrackedYear != null
                ? String(firstTrackedYear)
                : stats
                  ? "no sessions"
                  : undefined
            }
          />
        </section>
        <p className="row-sub stats-definition">
          Measured by the local frame agent while Minecraft renders frames. Menus and AFK still
          count while frames keep rendering; stalls longer than 1 second (loading, alt-tab pauses)
          and sessions from other launchers are not included.
        </p>

        <section className="flat-card" aria-label="Recent activity">
          <div className="card-head">
            <div>
              <h2 className="section-title">Activity</h2>
              <p className="page-sub">Frame-sampled time by session finish day · last 30 days</p>
            </div>
            <Pill mono>
              {stats ? `${formatDuration(activityTotal)} in range` : "—"}
            </Pill>
          </div>
          <div className="card-body">
            {activity.length > 0 ? (
              <>
                <div
                  className="activity-chart"
                  role="img"
                  aria-label={`Daily active playtime for the last ${activity.length} days`}
                >
                  {activity.map((day) => {
                    const empty = day.seconds <= 0;
                    const height = empty
                      ? "2px"
                      : `${Math.max(3, (day.seconds / maxActivitySeconds) * 100)}%`;
                    return (
                      <div
                        key={day.day}
                        className="activity-col"
                        title={`${formatDayLabel(day.day)} · ${formatDuration(day.seconds)}`}
                      >
                        <span
                          className={empty ? "activity-bar activity-bar--empty" : "activity-bar"}
                          style={{ height }}
                        />
                      </div>
                    );
                  })}
                </div>
                <div className="activity-axis mono" aria-hidden="true">
                  <span>{activity[0] ? formatDayLabel(activity[0].day) : ""}</span>
                  <span>
                    {activity[Math.floor(activity.length / 2)]
                      ? formatDayLabel(activity[Math.floor(activity.length / 2)].day)
                      : ""}
                  </span>
                  <span>
                    {activity[activity.length - 1]
                      ? formatDayLabel(activity[activity.length - 1].day)
                      : ""}
                  </span>
                </div>
              </>
            ) : (
              <div className="row-sub">No activity recorded yet.</div>
            )}
          </div>
        </section>

        <section className="flat-card" aria-label="Multiplayer server playtime">
          <div className="card-head profile-card-head">
            <div>
              <h2 className="section-title">Multiplayer servers</h2>
              <p className="page-sub">
                Active frame-sampled time while connected to a server · detected from Vantage logs
              </p>
            </div>
            <Pill mono>
              {stats && stats.serverCount > 0
                ? `${formatDuration(stats.serverTotalSeconds)} tracked`
                : "No servers"}
            </Pill>
          </div>
          <div className="card-body flex flex-col gap-4">
            {recentServers.length > 0 ? (
              <>
                <div className="profile-playtime-list">
                  {recentServers.map((server) => (
                    <div key={server.serverHost}>{serverRow(server)}</div>
                  ))}
                  <AnimatePresence initial={false}>
                    {moreServersOpen ? (
                      <motion.div
                        key="more-servers"
                        id="more-servers"
                        className="more-rows"
                        initial={reduceMotion ? false : { opacity: 0 }}
                        animate={{ opacity: 1 }}
                        exit={reduceMotion ? undefined : { opacity: 0 }}
                        transition={{
                          duration: reduceMotion ? 0 : 0.16,
                          ease: [0.16, 1, 0.3, 1],
                        }}
                      >
                        {additionalServers.map((server, index) => (
                          <motion.div
                            key={server.serverHost}
                            initial={reduceMotion ? false : { opacity: 0, y: -4 }}
                            animate={{ opacity: 1, y: 0 }}
                            transition={{
                              duration: reduceMotion ? 0 : 0.18,
                              delay: reduceMotion ? 0 : index * 0.035,
                              ease: [0.16, 1, 0.3, 1],
                            }}
                          >
                            {serverRow(server)}
                          </motion.div>
                        ))}
                      </motion.div>
                    ) : null}
                  </AnimatePresence>
                </div>
                {additionalServers.length > 0 ? (
                  <button
                    type="button"
                    className="text-link see-more-link"
                    aria-expanded={moreServersOpen}
                    aria-controls="more-servers"
                    onClick={() => setMoreServersOpen((open) => !open)}
                  >
                    <span>
                      {moreServersOpen ? "See less" : `See more (${additionalServers.length})`}
                    </span>
                    <ChevronDown
                      size={13}
                      className="see-more-chevron"
                      data-open={moreServersOpen}
                      aria-hidden="true"
                    />
                  </button>
                ) : null}
                <div className="row-sub">
                  {additionalServers.length > 0
                    ? "The 3 most recently played servers are shown first; use See more for older ones. "
                    : "Servers are ordered by most recently played. "}
                  Time starts when Minecraft logs a connection to the server and stops when the
                  world stops or the game exits. In-game menus count while frames render; stalls
                  over 1 second do not. Only Vantage launches are included.
                </div>
              </>
            ) : (
              <div className="stats-empty">
                <Server size={18} />
                <div>
                  <div className="row-title">No server sessions tracked yet</div>
                  <div className="row-sub">
                    Join a multiplayer server from a Vantage launch and its playtime appears here
                    after the game exits.
                  </div>
                </div>
              </div>
            )}
          </div>
        </section>

        <div className="stats-grid">
          <section className="flat-card" aria-label="Playtime by profile">
            <div className="card-head profile-card-head">
              <h2 className="section-title">Playtime by profile</h2>
              {stats?.mostPlayedProfileName ? (
                <span className="stats-most-played" title={stats.mostPlayedProfileName}>
                  Most played · <strong>{stats.mostPlayedProfileName}</strong>
                </span>
              ) : (
                <Pill>No sessions</Pill>
              )}
            </div>
            <div className="card-body profile-playtime-list">
              {visibleProfiles.length > 0 ? (
                <>
                  {visibleProfiles.map((profile) => (
                    <div key={profile.profileId}>{profileRow(profile)}</div>
                  ))}
                  <AnimatePresence initial={false}>
                    {moreProfilesOpen ? (
                      <motion.div
                        key="more-profiles"
                        id="more-profiles"
                        className="more-rows"
                        initial={reduceMotion ? false : { opacity: 0 }}
                        animate={{ opacity: 1 }}
                        exit={reduceMotion ? undefined : { opacity: 0 }}
                        transition={{
                          duration: reduceMotion ? 0 : 0.16,
                          ease: [0.16, 1, 0.3, 1],
                        }}
                      >
                        {additionalProfiles.map((profile, index) => (
                          <motion.div
                            key={profile.profileId}
                            initial={reduceMotion ? false : { opacity: 0, y: -4 }}
                            animate={{ opacity: 1, y: 0 }}
                            transition={{
                              duration: reduceMotion ? 0 : 0.18,
                              delay: reduceMotion ? 0 : index * 0.035,
                              ease: [0.16, 1, 0.3, 1],
                            }}
                          >
                            {profileRow(profile)}
                          </motion.div>
                        ))}
                      </motion.div>
                    ) : null}
                  </AnimatePresence>
                  {additionalProfiles.length > 0 ? (
                    <button
                      type="button"
                      className="text-link see-more-link"
                      aria-expanded={moreProfilesOpen}
                      aria-controls="more-profiles"
                      onClick={() => setMoreProfilesOpen((open) => !open)}
                    >
                      <span>
                        {moreProfilesOpen
                          ? "See less"
                          : `See more (${additionalProfiles.length})`}
                      </span>
                      <ChevronDown
                        size={13}
                        className="see-more-chevron"
                        data-open={moreProfilesOpen}
                        aria-hidden="true"
                      />
                    </button>
                  ) : null}
                </>
              ) : (
                <div className="stats-empty">
                  <BarChart3 size={18} />
                  <div>
                    <div className="row-title">No tracked sessions yet</div>
                    <div className="row-sub">
                      Launch a profile to record its first active session.
                    </div>
                  </div>
                </div>
              )}
            </div>
          </section>

          <section className="flat-card" aria-label="Recent sessions">
            <div className="card-head">
              <h2 className="section-title">Recent sessions</h2>
              <Pill mono>{shownSessionCount} shown</Pill>
            </div>
            <div className="card-body recent-session-list">
              {visibleSessions.length > 0 ? (
                <>
                  {visibleSessions.map((session, index) => (
                    <div
                      key={`${session.profileId}-${session.finishedAt}-${index}`}
                    >
                      {sessionRow(session)}
                    </div>
                  ))}
                  <AnimatePresence initial={false}>
                    {moreSessionsOpen ? (
                      <motion.div
                        key="more-sessions"
                        id="more-sessions"
                        className="more-rows"
                        initial={reduceMotion ? false : { opacity: 0 }}
                        animate={{ opacity: 1 }}
                        exit={reduceMotion ? undefined : { opacity: 0 }}
                        transition={{
                          duration: reduceMotion ? 0 : 0.16,
                          ease: [0.16, 1, 0.3, 1],
                        }}
                      >
                        {additionalSessions.map((session, index) => (
                          <motion.div
                            key={`${session.profileId}-${session.finishedAt}-${index}`}
                            initial={reduceMotion ? false : { opacity: 0, y: -4 }}
                            animate={{ opacity: 1, y: 0 }}
                            transition={{
                              duration: reduceMotion ? 0 : 0.18,
                              delay: reduceMotion ? 0 : index * 0.035,
                              ease: [0.16, 1, 0.3, 1],
                            }}
                          >
                            {sessionRow(session)}
                          </motion.div>
                        ))}
                      </motion.div>
                    ) : null}
                  </AnimatePresence>
                  {additionalSessions.length > 0 ? (
                    <button
                      type="button"
                      className="text-link see-more-link"
                      aria-expanded={moreSessionsOpen}
                      aria-controls="more-sessions"
                      onClick={() => setMoreSessionsOpen((open) => !open)}
                    >
                      <span>
                        {moreSessionsOpen
                          ? "See less"
                          : `See more (${additionalSessions.length})`}
                      </span>
                      <ChevronDown
                        size={13}
                        className="see-more-chevron"
                        data-open={moreSessionsOpen}
                        aria-hidden="true"
                      />
                    </button>
                  ) : null}
                </>
              ) : (
                <div className="stats-empty">
                  <Clock3 size={18} />
                  <div>
                    <div className="row-title">No sessions recorded</div>
                    <div className="row-sub">
                      Sessions appear after Minecraft exits and the agent writes its summary.
                    </div>
                  </div>
                </div>
              )}
            </div>
          </section>
        </div>

        <section className="flat-card" aria-label="Local world estimate">
          <div className="card-head profile-card-head">
            <div>
              <h2 className="section-title">Local world estimate</h2>
              <p className="page-sub">
                Singleplayer save stats on this PC · explicit manual scan only
              </p>
            </div>
            <Pill>Not account-wide</Pill>
          </div>
          <div className="card-body flex flex-col gap-4">
            <div className="row-sub">
              Reads <span className="mono">saves/*/stats/*.json</span> from Vantage instances and the
              official <span className="mono">.minecraft</span> folder for your saved account UUIDs.
              This can include old singleplayer sessions from other launchers on this PC, but it
              excludes all multiplayer servers and deleted worlds. Nothing leaves the machine.
            </div>
            <div className="chip-row">
              <button
                type="button"
                className="btn btn--sm"
                disabled={scanning}
                onClick={handleScan}
              >
                <Search size={13} /> {scanning ? "Scanning…" : "Scan local worlds"}
              </button>
              {scan ? (
                <span className="row-sub">
                  <span className="num">{scan.worldsScanned}</span> world
                  {scan.worldsScanned === 1 ? "" : "s"} across{" "}
                  <span className="num">{scan.rootsScanned}</span> save folder
                  {scan.rootsScanned === 1 ? "" : "s"}
                </span>
              ) : (
                <span className="row-sub">No files are read until you click Scan.</span>
              )}
            </div>

            {scan ? (
              scan.worlds.length > 0 ? (
                <>
                  <div className="stats-scan-summary">
                    <div className="stat-tile">
                      <div className="stat-tile-label">Local world estimate</div>
                      <div className="stat-tile-value">{formatDuration(scan.totalSeconds)}</div>
                    </div>
                    <div className="row-sub">
                      <Info size={13} className="inline-icon" /> Tick-based world stats include
                      time from other launchers and are not comparable to Vantage active playtime.
                    </div>
                  </div>
                  <div className="world-list">
                    {scan.worlds.slice(0, 6).map((world, index) => (
                      <div
                        key={`${world.source}-${world.name}-${index}`}
                        className="world-row"
                      >
                        <FolderOpen size={15} className="world-icon" />
                        <div className="min-w-0 flex-1">
                          <div className="row-title truncate">{world.name}</div>
                          <div className="row-sub truncate">{world.source}</div>
                        </div>
                        <div className="session-duration mono">
                          {formatDuration(world.seconds)}
                        </div>
                      </div>
                    ))}
                  </div>
                  {scan.worlds.length > 6 ? (
                    <div className="row-sub">
                      Showing top 6 of {scan.worlds.length} worlds.
                    </div>
                  ) : null}
                </>
              ) : (
                <div className="row-sub">
                  No singleplayer world stats matched the saved accounts in the scanned folders
                  yet.
                </div>
              )
            ) : null}
          </div>
        </section>
        </div>
      )}
    </div>
  );
}
