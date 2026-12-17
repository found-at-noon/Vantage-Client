import { AlertTriangle, Check, Download } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useState } from "react";
import { BrandMark } from "./components/BrandMark";
import { TopHeader } from "./components/TopHeader";
import {
  api,
  IS_TAURI,
  onAutoProfile,
  onDownloadProgress,
  onGameDiagnosis,
  onGameState,
} from "./lib/ipc";
import { formatPhase } from "./lib/labels";
import type { AppNotification, NotificationTone } from "./lib/notifications";
import type { Screen } from "./lib/screens";
import type {
  AccountSummary,
  AppInfo,
  DownloadProgress,
  GameDiagnosis,
  GameStateEvent,
  PreflightReport,
  ProfileSummary,
  SessionStats,
  VersionRow,
} from "./lib/types";
import { ConsoleScreen } from "./screens/ConsoleScreen";
import { HomeScreen } from "./screens/HomeScreen";
import { HudStudioScreen } from "./screens/HudStudioScreen";
import { SettingsScreen } from "./screens/SettingsScreen";
import { StatsScreen } from "./screens/StatsScreen";
import { VersionsScreen } from "./screens/VersionsScreen";

interface Toast {
  id: number;
  message: string;
  tone: NotificationTone;
}

interface TaskState {
  percent: number;
  phase: string | null;
  message: string;
}

export default function App() {
  const [screen, setScreen] = useState<Screen>("home");
  const [profiles, setProfiles] = useState<ProfileSummary[]>([]);
  const [versions, setVersions] = useState<VersionRow[]>([]);
  const [accounts, setAccounts] = useState<AccountSummary[]>([]);
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [activeId, setActiveId] = useState<string | null>(null);
  const [preflight, setPreflight] = useState<PreflightReport | null>(null);
  const [diagnosis, setDiagnosis] = useState<GameDiagnosis | null>(null);
  const [sessionStats, setSessionStats] = useState<SessionStats | null>(null);
  const [statsVersion, setStatsVersion] = useState(0);
  const [task, setTask] = useState<TaskState | null>(null);
  const [runningProfileId, setRunningProfileId] = useState<string | null>(null);
  const [reduceMotion, setReduceMotion] = useState(false);
  const [toasts, setToasts] = useState<Toast[]>([]);
  const [notifications, setNotifications] = useState<AppNotification[]>([]);

  const notify = (message: string, tone: NotificationTone = "info") => {
    const id = Date.now() + Math.random();
    setNotifications((current) =>
      [{ id, message, tone, createdAt: Date.now(), read: false }, ...current].slice(0, 50),
    );
    setToasts((current) => [...current, { id, message, tone }]);
    window.setTimeout(() => {
      setToasts((current) => current.filter((toast) => toast.id !== id));
    }, 3600);
  };

  const markNotificationsRead = () => {
    setNotifications((current) =>
      current.every((notification) => notification.read)
        ? current
        : current.map((notification) => ({ ...notification, read: true })),
    );
  };

  const clearNotifications = () => setNotifications([]);

  useEffect(() => {
    void Promise.all([api.profiles(), api.accounts(), api.appInfo()])
      .then(([nextProfiles, nextAccounts, nextInfo]) => {
        setProfiles(nextProfiles);
        setAccounts(nextAccounts);
        setInfo(nextInfo);
        setActiveId(
          (current) =>
            current ??
            nextProfiles.find((profile) => profile.pinned)?.id ??
            nextProfiles[0]?.id ??
            null,
        );
      })
      .catch(() => notify("Could not load local launcher data", "error"));
    // Offline-first: the backend reads its cached catalogue and never fetches
    // Mojang metadata until the user explicitly refreshes it.
    void api.versions().then(setVersions).catch(() => setVersions([]));
    let alive = true;
    void api
      .appSettings()
      .then((settings) => {
        if (alive) setReduceMotion(settings.reduceMotion);
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, []);

  const activeProfile = profiles.find((profile) => profile.id === activeId) ?? profiles[0] ?? null;

  const refreshProfiles = () => {
    void api.profiles().then(setProfiles).catch(() => {});
  };

  useEffect(() => {
    if (!activeProfile) return;
    let alive = true;
    void api
      .preflight(activeProfile.id)
      .then((report) => {
        if (alive) setPreflight(report);
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [activeProfile]);

  useEffect(() => {
    if (!activeProfile) return;
    let alive = true;
    void api
      .lastSessionStats(activeProfile.id)
      .then((stats) => {
        if (alive) setSessionStats(stats);
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [activeProfile, statsVersion]);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    void onDownloadProgress((progress: DownloadProgress) => {
      const percent =
        progress.total > 0 ? Math.min(100, Math.round((progress.done / progress.total) * 100)) : 0;
      setTask({
        percent,
        phase: progress.phase,
        message: progress.label,
      });
    }).then((fn) => {
      unlisten = fn;
    });
    return () => unlisten?.();
  }, []);

  useEffect(() => {
    let unState: (() => void) | undefined;
    let unDiagnosis: (() => void) | undefined;
    let unAutoProfile: (() => void) | undefined;

    void onAutoProfile((event) => {
      notify(event.message);
    }).then((fn) => {
      unAutoProfile = fn;
    });

    void onGameState((state: GameStateEvent) => {
      if (state.state === "running") {
        setTask(null);
        setDiagnosis(null);
        setRunningProfileId(state.profileId);
        notify(state.message);
        refreshProfiles();
      } else if (state.state === "exited") {
        setTask(null);
        setRunningProfileId((current) => (current === state.profileId ? null : current));
        notify(state.message);
        setStatsVersion((current) => current + 1);
        refreshProfiles();
        if (state.code !== 0) setScreen("console");
      }
    }).then((fn) => {
      unState = fn;
    });

    void onGameDiagnosis((next) => {
      setDiagnosis(next);
    }).then((fn) => {
      unDiagnosis = fn;
    });

    return () => {
      unState?.();
      unDiagnosis?.();
      unAutoProfile?.();
    };
  }, []);

  const handleLaunch = async (profile: ProfileSummary) => {
    setTask({ percent: 0, phase: "preparing", message: `Minecraft ${profile.mcVersion}` });
    try {
      await api.launch(profile.id);
      if (!IS_TAURI) {
        setTask({ percent: 100, phase: "ready", message: "Preview: Minecraft would start" });
        window.setTimeout(() => setTask(null), 1000);
        notify("Preview mode — no JVM spawned");
      }
    } catch (error) {
      setTask(null);
      notify(
        error instanceof Error ? error.message : "Launch failed — open Console for details",
        "error",
      );
    }
  };

  const handleLaunchBenchmark = async (
    profileId: string,
    label: string,
    sceneId: string | null,
  ) => {
    const profile = profiles.find((item) => item.id === profileId);
    if (!profile) {
      notify("Profile not found", "error");
      throw new Error("Profile not found");
    }
    setTask({ percent: 0, phase: "preparing", message: `Benchmark: ${label}` });
    try {
      await api.launchBenchmark(profile.id, label, sceneId);
      if (!IS_TAURI) {
        window.setTimeout(() => setTask(null), 600);
      }
    } catch (error) {
      setTask(null);
      notify(
        error instanceof Error ? error.message : "Could not start benchmark run",
        "error",
      );
      throw error;
    }
  };

  const handleInstall = async (version: string) => {
    setTask({ percent: 0, phase: "preparing", message: `Minecraft ${version}` });
    try {
      const files = await api.installVersion(version, (progress) => {
        const percent =
          progress.total > 0 ? Math.round((progress.done / progress.total) * 100) : 0;
        setTask({ percent, phase: progress.phase, message: progress.label });
      });
      notify(`${version} installed · ${files} files verified`);
    } catch (error) {
      notify(error instanceof Error ? error.message : `Install of ${version} failed`, "error");
    } finally {
      window.setTimeout(() => setTask(null), 600);
    }
  };

  const handleRamChange = (ramGb: number) => {
    if (!activeProfile) return;
    setProfiles((current) =>
      current.map((profile) =>
        profile.id === activeProfile.id ? { ...profile, ramGb } : profile,
      ),
    );
    void api.setProfileRam(activeProfile.id, ramGb).catch(() => {
      notify("Could not persist memory setting");
    });
  };

  const handleReduceMotionChange = (value: boolean) => {
    setReduceMotion(value);
    void api.setReduceMotion(value).catch(() => {
      notify("Could not persist animation preference", "error");
    });
  };

  const selectAccount = (uuid: string) => {
    setAccounts((current) =>
      current.map((account) => ({ ...account, active: account.uuid === uuid })),
    );
    void api.selectAccount(uuid).catch(() => notify("Could not switch account"));
    const account = accounts.find((item) => item.uuid === uuid);
    if (account) notify(`Switched to ${account.name}`);
  };

  const refreshAccounts = () => {
    void api.accounts().then(setAccounts).catch(() => {});
  };

  const addAccount = () => {
    const name = `Vantage${Math.floor(Math.random() * 900 + 100)}`;
    const uuid = crypto.randomUUID();
    const skinHue = Math.floor(Math.random() * 360);
    const account: AccountSummary = {
      uuid,
      name,
      kind: "offline",
      active: true,
      skinHue,
    };
    setAccounts((current) => [account, ...current.map((item) => ({ ...item, active: false }))]);
    void api.createOfflineAccount(uuid, name, skinHue).catch(() => {
      notify("Could not save offline account");
    });
    notify(`Signed in as ${name} — offline account, stored locally`);
  };

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement | null;
      if (target && ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName)) return;
      if (event.key === "Enter" && screen === "home" && activeProfile && !task) {
        event.preventDefault();
        void handleLaunch(activeProfile);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  const consoleAlert =
    (preflight ? !preflight.canLaunch : false) ||
    Boolean(diagnosis && diagnosis.exitCode !== 0);

  const selectProfile = (id: string) => {
    setActiveId(id);
    const profile = profiles.find((item) => item.id === id);
    if (profile) notify(`Active profile: ${profile.name}`);
  };

  const handleProfileDeleted = (profileId: string) => {
    const remaining = profiles.filter((profile) => profile.id !== profileId);
    setProfiles(remaining);
    setActiveId((current) => {
      if (current !== profileId) return current;
      return remaining.find((profile) => profile.pinned)?.id ?? remaining[0]?.id ?? null;
    });
    setDiagnosis((current) => (current?.profileId === profileId ? null : current));
  };

  const renderScreen = () => {
    if (!activeProfile) return null;

    switch (screen) {
      case "home":
        return (
          <HomeScreen
            profiles={profiles}
            activeProfile={activeProfile}
            preflight={preflight}
            diagnosis={diagnosis}
            session={sessionStats}
            launching={Boolean(task)}
            running={runningProfileId === activeProfile.id}
            launchPercent={task?.percent ?? 0}
            launchPhase={task?.phase ?? null}
            onLaunch={() => void handleLaunch(activeProfile)}
            onNavigate={setScreen}
            onSelectProfile={selectProfile}
            onDismissDiagnosis={() => setDiagnosis(null)}
            onProfileFixed={refreshProfiles}
            onNotify={notify}
          />
        );
      case "versions":
        return (
          <VersionsScreen
            versions={versions}
            profiles={profiles}
            activeProfileId={activeProfile.id}
            snapshotRetention={info?.snapshotRetention ?? 20}
            onVersionsRefreshed={setVersions}
            onNotify={notify}
            onInstall={(version) => void handleInstall(version)}
            onLaunch={(profileId) => {
              const profile = profiles.find((item) => item.id === profileId);
              if (!profile) {
                notify("Profile not found");
                return;
              }
              notify(`Launching ${profile.mcVersion} with ${profile.name}`);
              void handleLaunch(profile);
            }}
            onSelectProfile={selectProfile}
            onProfileDeleted={handleProfileDeleted}
            onProfileRestored={refreshProfiles}
            onProfileImported={(profile) => {
              setProfiles((current) => [
                profile,
                ...current.filter((item) => item.id !== profile.id),
              ]);
              setActiveId(profile.id);
              setScreen("home");
            }}
          />
        );
      case "stats":
        return (
          <StatsScreen
            profiles={profiles}
            activeProfileId={activeProfile.id}
            refreshKey={statsVersion}
            reduceMotion={reduceMotion}
            onStartBenchmark={handleLaunchBenchmark}
            onProfileRestored={refreshProfiles}
            onNotify={notify}
          />
        );
      case "hud":
        return <HudStudioScreen onNotify={notify} />;
      case "console":
        return (
          <ConsoleScreen
            diagnosis={diagnosis}
            profileId={diagnosis?.profileId ?? activeProfile.id}
            onProfileFixed={refreshProfiles}
            onNotify={notify}
          />
        );
      case "settings":
        return (
          <SettingsScreen
            info={info}
            profile={activeProfile}
            reduceMotion={reduceMotion}
            onReduceMotionChange={handleReduceMotionChange}
            onRamChange={handleRamChange}
            onNotify={notify}
          />
        );
      default:
        return null;
    }
  };

  return (
    <div className="app-shell" data-reduced-motion={reduceMotion ? "true" : "false"}>
      <TopHeader
        screen={screen}
        onNavigate={setScreen}
        consoleAlert={consoleAlert}
        notifications={notifications}
        onMarkNotificationsRead={markNotificationsRead}
        onClearNotifications={clearNotifications}
        accounts={accounts}
        onSelectAccount={selectAccount}
        onAddAccount={addAccount}
        onMicrosoftSignedIn={refreshAccounts}
        onNotify={notify}
      />

      {activeProfile ? (
        <AnimatePresence mode="wait" initial={false}>
          <motion.div
            key={screen}
            className="screen-viewport"
            initial={reduceMotion ? false : { opacity: 0, y: 4 }}
            animate={{ opacity: 1, y: 0 }}
            exit={reduceMotion ? undefined : { opacity: 0 }}
            transition={{ duration: reduceMotion ? 0 : 0.16, ease: [0.16, 1, 0.3, 1] }}
          >
            {renderScreen()}
          </motion.div>
        </AnimatePresence>
      ) : (
        <div className="screen-viewport grid place-items-center">
          <div className="flex flex-col items-center gap-3">
            <BrandMark size={32} />
            <div className="row-sub">Starting Vantage Client…</div>
          </div>
        </div>
      )}

      <div className="toast-host" aria-live="polite">
        {task ? (
          <button
            type="button"
            className="toast toast--task"
            role="status"
            title={`${task.message} (${task.percent}%)`}
            aria-label={`${formatPhase(task.phase)} ${task.percent}% — open Console`}
            onClick={() => setScreen("console")}
          >
            <span className="toast-task-row">
              <span className="toast-task-icon" aria-hidden="true">
                <Download size={14} />
              </span>
              <span className="min-w-0 flex-1 text-left">
                <span className="toast-task-title block">{formatPhase(task.phase)}</span>
                <span className="toast-task-sub block truncate">{task.message}</span>
              </span>
              <span className="toast-task-pct mono num">{task.percent}%</span>
            </span>
            <span className="toast-task-meter" aria-hidden="true">
              <span
                className="toast-task-fill"
                style={{
                  transform: `scaleX(${Math.max(0, Math.min(100, task.percent)) / 100})`,
                }}
              />
            </span>
          </button>
        ) : null}
        {toasts.map((toast) => (
          <div
            key={toast.id}
            className={toast.tone === "error" ? "toast toast--error" : "toast"}
          >
            {toast.tone === "error" ? (
              <AlertTriangle size={14} className="toast-icon toast-icon--error" />
            ) : (
              <Check size={14} className="toast-icon" />
            )}
            <span>{toast.message}</span>
          </div>
        ))}
      </div>
    </div>
  );
}
