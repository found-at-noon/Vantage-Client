import {
  AlertTriangle,
  ArrowUpRight,
  History,
  LayoutGrid,
  Settings2,
  Share2,
  Wrench,
} from "lucide-react";
import { useState } from "react";
import { HeroBackdrop } from "../components/HeroBackdrop";
import { LaunchButton } from "../components/LaunchButton";
import { Pill, StatTile } from "../components/common";
import { downloadBundle } from "../lib/bundles";
import { api } from "../lib/ipc";
import { eraLabels, eraTone, loaderLabels } from "../lib/labels";
import type { Screen } from "../lib/screens";
import type { GameDiagnosis, PreflightReport, ProfileSummary, SessionStats } from "../lib/types";

interface Props {
  profiles: ProfileSummary[];
  activeProfile: ProfileSummary;
  preflight: PreflightReport | null;
  diagnosis: GameDiagnosis | null;
  session: SessionStats | null;
  launching: boolean;
  running: boolean;
  launchPercent: number;
  launchPhase: string | null;
  onLaunch: () => void;
  onNavigate: (screen: Screen) => void;
  onSelectProfile: (id: string) => void;
  onDismissDiagnosis: () => void;
  onProfileFixed: () => void;
  onNotify: (message: string) => void;
}

const servers = [
  { name: "Hypixel", host: "mc.hypixel.net" },
  { name: "CubeCraft", host: "play.cubecraft.net" },
];

function formatDuration(seconds: number): string {
  const total = Math.max(0, Math.round(seconds));
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const rest = total % 60;
  if (hours > 0) return `${hours}h ${String(minutes).padStart(2, "0")}m`;
  if (minutes > 0) return `${minutes}m ${String(rest).padStart(2, "0")}s`;
  return `${rest}s`;
}

export function HomeScreen({
  profiles,
  activeProfile,
  preflight,
  diagnosis,
  session,
  launching,
  running,
  launchPercent,
  launchPhase,
  onLaunch,
  onNavigate,
  onSelectProfile,
  onDismissDiagnosis,
  onProfileFixed,
  onNotify,
}: Props) {
  const [fixing, setFixing] = useState(false);
  const recent = [activeProfile, ...profiles.filter((profile) => profile.id !== activeProfile.id)].slice(0, 3);
  const warnings = preflight ? preflight.checks.filter((check) => check.state !== "ok").length : 0;
  const preflightState = !preflight
    ? "ok"
    : !preflight.canLaunch
      ? "error"
      : warnings > 0
        ? "warn"
        : "ok";

  const applyDiagnosisFix = async () => {
    const signature = diagnosis?.signature;
    if (!signature) return;
    const profileId = diagnosis?.profileId ?? activeProfile.id;
    setFixing(true);
    try {
      const result = await api.applyCrashFix(profileId, signature.id);
      onNotify(result.message);
      onProfileFixed();
      onDismissDiagnosis();
    } catch (error) {
      onNotify(error instanceof Error ? error.message : "Crash Doctor fix failed");
    } finally {
      setFixing(false);
    }
  };

  return (
    <div>
      {/* Full-bleed atmospheric hero */}
      <section className="hero-bleed" aria-label="Active profile">
        <HeroBackdrop era={activeProfile.era} />

        <div className="hero-inner">
          <div className="chip-row">
            <Pill tone={eraTone(activeProfile.era)}>{eraLabels[activeProfile.era]}</Pill>
            <Pill>{loaderLabels[activeProfile.loader]}</Pill>
            <Pill mono>{activeProfile.runtime}</Pill>
            <Pill tone="accent">HUD preset · {activeProfile.hudPreset}</Pill>
          </div>

          <h1 className="hero-display">{activeProfile.name}</h1>

          {/* Preflight Guard Strip */}
          <div className="preflight-strip" role="status">
            <span className={`preflight-status preflight-status--${preflightState}`}>
              <span className="pill-dot" aria-hidden="true" />
              {!preflight
                ? "Checking Preflight…"
                : !preflight.canLaunch
                  ? "Launch Blocked"
                  : warnings > 0
                    ? `${warnings} Preflight Warning`
                    : "Preflight Ready"}
            </span>
            <span>·</span>
            <span className="mono">Java {activeProfile.javaMajor}</span>
            <span>·</span>
            <span className="mono">{activeProfile.ramGb}.0 GB heap</span>
            <span>·</span>
            <span>
              <span className="num">{activeProfile.modCount}</span> mods
            </span>
            <span>·</span>
            <span>Zero telemetry</span>
          </div>

          <div className="hero-cta-row">
            <LaunchButton
              mcVersion={activeProfile.mcVersion}
              launching={launching}
              running={running}
              progress={launchPercent}
              phase={launchPhase}
              disabled={preflight ? !preflight.canLaunch : false}
              onLaunch={onLaunch}
              onChoose={() => onNavigate("versions")}
            />
            <button
              type="button"
              className="btn btn--hero"
              onClick={() => onNavigate("versions")}
            >
              <Settings2 size={15} /> Configure
            </button>
            <button
              type="button"
              className="btn btn--hero"
              onClick={() => onNavigate("hud")}
            >
              <LayoutGrid size={15} /> HUD Studio
            </button>
            <button
              type="button"
              className="btn btn--ghost btn--sm"
              onClick={() => {
                void api
                  .exportBundle(activeProfile.id)
                  .then(({ code, json }) => {
                    downloadBundle(code, json);
                    onNotify(`Exported ${code}`);
                  })
                  .catch((err: unknown) =>
                    onNotify(err instanceof Error ? err.message : "Bundle export failed"),
                  );
              }}
            >
              <Share2 size={14} /> Share bundle
            </button>
            <button
              type="button"
              className="btn btn--ghost btn--sm"
              onClick={() => onNavigate("versions")}
            >
              <History size={14} /> Snapshots
            </button>
          </div>
        </div>
      </section>

      <main className="home-body">
        {/* Conditional Crash Doctor banner after a failed launch */}
        {diagnosis && diagnosis.exitCode !== 0 ? (
          <section className="crash-surface" aria-label="Crash Doctor diagnosis">
            <div className="flex items-start gap-3">
              <span className="check-icon check-icon--error">
                <AlertTriangle size={12} />
              </span>
              <div className="flex-1 min-w-0">
                <div className="chip-row">
                  <strong className="section-title">
                    Crash Doctor · {diagnosis.signature?.title ?? `Exit code ${diagnosis.exitCode}`}
                  </strong>
                  <Pill tone="error">Exit {diagnosis.exitCode}</Pill>
                </div>
                <p className="row-sub mt-1">
                  {diagnosis.signature?.rootCause ??
                    "The JVM exited unexpectedly. Open Console to inspect the redacted log."}
                </p>
                <div className="chip-row mt-3">
                  {diagnosis.signature?.fixKind === "raise_ram" ? (
                    <button
                      type="button"
                      className="btn btn--primary btn--sm"
                      disabled={fixing}
                      onClick={() => void applyDiagnosisFix()}
                    >
                      <Wrench size={12} />{" "}
                      {fixing ? "Applying…" : diagnosis.signature.fixLabel}
                    </button>
                  ) : diagnosis.signature?.fixKind === "disable_mod" ? (
                    <button
                      type="button"
                      className="btn btn--primary btn--sm"
                      onClick={() => onNavigate("console")}
                    >
                      <Wrench size={12} /> {diagnosis.signature.fixLabel}
                    </button>
                  ) : null}
                  <button
                    type="button"
                    className="btn btn--sm"
                    onClick={() => onNavigate("console")}
                  >
                    Open Console
                  </button>
                  <button
                    type="button"
                    className="btn btn--ghost btn--sm"
                    onClick={onDismissDiagnosis}
                  >
                    Dismiss
                  </button>
                </div>
              </div>
            </div>
          </section>
        ) : null}

        {/* Last-session performance, measured locally by the frame agent */}
        <section className="stats-row" aria-label="Last session performance">
          <StatTile
            label="Average FPS"
            value={session ? session.avgFps.toFixed(0) : "—"}
            unit={session ? "fps" : "no samples"}
          />
          <StatTile
            label="1% Low"
            value={session ? session.p1LowFps.toFixed(0) : "—"}
            unit={session ? "fps" : "no samples"}
          />
          <StatTile
            label="Peak FPS"
            value={session ? session.peakFps.toFixed(0) : "—"}
            unit={session ? "fps" : "no samples"}
          />
          <StatTile
            label="Sampled"
            value={session ? formatDuration(session.seconds) : "—"}
            unit={session ? "active" : undefined}
          />
          <StatTile
            label="Frames"
            value={session ? session.frames.toLocaleString() : "—"}
            unit={session ? "rendered" : undefined}
          />
        </section>
        <p className="row-sub">
          {session
            ? "Last session · measured locally by the Vantage agent — nothing is uploaded."
            : "No session samples yet — launch this profile once to record FPS locally."}
        </p>

        {/* 3-up 16:9 Profile Cards */}
        <section aria-label="Recent profiles">
          <div className="section-bar">
            <h2 className="section-title">Recent Profiles</h2>
            <button
              type="button"
              className="text-link"
              onClick={() => onNavigate("versions")}
            >
              All Versions &amp; Profiles <ArrowUpRight size={13} />
            </button>
          </div>

          <div className="cards-3">
            {recent.map((profile) => {
              const isSelected = profile.id === activeProfile.id;
              return (
                <button
                  key={profile.id}
                  type="button"
                  className="art-card"
                  data-selected={isSelected}
                  onClick={() => onSelectProfile(profile.id)}
                >
                  <div className={`art-card-wash art-card-wash--${profile.era}`} />
                  <div className="art-card-scrim" />
                  <div className="art-card-top">
                    <Pill tone={eraTone(profile.era)} mono>
                      {profile.mcVersion} · {eraLabels[profile.era]}
                    </Pill>
                    {isSelected ? (
                      <Pill tone="ready" dot>
                        Active
                      </Pill>
                    ) : (
                      <Pill mono>{profile.modCount} mods</Pill>
                    )}
                  </div>
                  <div className="art-card-bottom">
                    <h3 className="art-card-title">{profile.name}</h3>
                    <div className="art-card-sub mono">
                      {loaderLabels[profile.loader]} · {profile.runtime} · {profile.lastPlayed}
                    </div>
                  </div>
                </button>
              );
            })}
          </div>
        </section>

        {/* Quick-Join & Crash Doctor Health Strip */}
        <section className="home-footer-strip" aria-label="Quick join and diagnostics">
          <div className="server-inline">
            <span className="eyebrow">Servers · copy address</span>
            {servers.map((server) => (
              <button
                key={server.host}
                type="button"
                className="server-btn"
                onClick={() => {
                  void navigator.clipboard
                    .writeText(server.host)
                    .then(() => onNotify(`Copied ${server.host}`))
                    .catch(() => onNotify("Could not copy the server address"));
                }}
              >
                <strong>{server.name}</strong>
                <span className="mono row-sub">{server.host}</span>
              </button>
            ))}
          </div>
          <button
            type="button"
            className="text-link mono"
            onClick={() => onNavigate("console")}
          >
            Crash Doctor: {diagnosis && diagnosis.exitCode !== 0 ? `exit ${diagnosis.exitCode}` : "no crash recorded"} ·
            Safe log redaction on
          </button>
        </section>
      </main>
    </div>
  );
}
