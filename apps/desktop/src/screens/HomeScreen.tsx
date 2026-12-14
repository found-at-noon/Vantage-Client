import {
  ArrowUpRight,
  Gauge,
  History,
  LayoutGrid,
  Plus,
  Settings2,
  Share2,
  Sparkles,
  Star,
} from "lucide-react";
import type { PreflightReport, ProfileSummary } from "../lib/types";
import type { Screen } from "../lib/screens";
import { eraLabels, eraTone, loaderLabels } from "../lib/labels";
import { HeroScene } from "../components/HeroScene";
import { LaunchButton } from "../components/LaunchButton";
import { CheckRow, Pill, StatBlock } from "../components/common";

interface Props {
  profiles: ProfileSummary[];
  activeProfile: ProfileSummary;
  preflight: PreflightReport | null;
  launching: boolean;
  launchPercent: number;
  launchPhase: string | null;
  onLaunch: () => void;
  onNavigate: (screen: Screen) => void;
  onSelectProfile: (id: string) => void;
  onNotify: (message: string) => void;
}

const servers = [
  { name: "Hypixel", host: "mc.hypixel.net", ping: 24, version: "1.8.9" },
  { name: "SMP", host: "play.smp.gg", ping: 18, version: "1.21.4" },
];

export function HomeScreen({
  profiles,
  activeProfile,
  preflight,
  launching,
  launchPercent,
  launchPhase,
  onLaunch,
  onNavigate,
  onSelectProfile,
  onNotify,
}: Props) {
  const recent = profiles.filter((profile) => profile.pinned).slice(0, 3);

  return (
    <div className="screen-inner home-grid">
      <div className="flex flex-col gap-6 min-w-0">
        <section className="hero" aria-label="Active profile">
          <HeroScene />
          <div className="hero-scrim" />
          <div className="hero-content">
            <div className="hero-top">
              <span className="eyebrow">Active profile</span>
              <Pill>Zero telemetry</Pill>
              <Pill
                tone={preflight ? (preflight.canLaunch ? "ready" : "warn") : "neutral"}
                dot
              >
                {preflight
                  ? preflight.canLaunch
                    ? "Preflight ready"
                    : `${preflight.checks.filter((check) => check.state !== "ok").length} check to fix`
                  : "Checking"}
              </Pill>
            </div>

            <h1 className="hero-name">{activeProfile.name}</h1>

            <div className="hero-meta">
              <Pill tone={eraTone(activeProfile.era)}>{eraLabels[activeProfile.era]}</Pill>
              <Pill>{loaderLabels[activeProfile.loader]}</Pill>
              <Pill>
                <span className="num">{activeProfile.modCount}</span> mods
              </Pill>
              <Pill tone="teal">{activeProfile.runtime}</Pill>
            </div>

            <div className="hero-actions">
              <LaunchButton
                mcVersion={activeProfile.mcVersion}
                launching={launching}
                progress={launchPercent}
                phase={launchPhase}
                onLaunch={onLaunch}
                onChoose={() => onNavigate("versions")}
              />

              <div className="hero-quiet-actions">
                <button type="button" className="btn" onClick={() => onNavigate("versions")}>
                  <Settings2 size={14} /> Configure
                </button>
                <button type="button" className="btn" onClick={() => onNavigate("hud")}>
                  <LayoutGrid size={14} /> HUD Editor
                </button>
                <button
                  type="button"
                  className="icon-btn"
                  aria-label="Snapshot history"
                  onClick={() => {
                    onNavigate("versions");
                    onNotify("Snapshot history lives on the Versions inspector");
                  }}
                >
                  <History size={15} />
                </button>
                <button
                  type="button"
                  className="icon-btn"
                  aria-label="Share profile bundle"
                  onClick={() => onNotify("Profile bundle ready: VNT-84K2 (zero JARs)")}
                >
                  <Share2 size={15} />
                </button>
              </div>
            </div>

            <div className="hero-banner-stat">
              <StatBlock label="1% low" value="214" unit="fps" />
              <StatBlock label="Average" value="486" unit="fps" />
              <StatBlock label="Peak RAM" value="6.0" unit="GB" />
            </div>
          </div>
        </section>

        <section aria-label="Recent profiles">
          <div className="section-label">
            <span className="eyebrow">Recent profiles</span>
            <button
              type="button"
              className="btn btn-quiet btn-sm ml-auto"
              onClick={() => onNavigate("versions")}
            >
              Manage all <ArrowUpRight size={12} />
            </button>
          </div>

          <div className="profile-grid">
            {recent.map((profile) => (
              <button
                key={profile.id}
                type="button"
                className="profile-card"
                data-active={profile.id === activeProfile.id}
                onClick={() => onSelectProfile(profile.id)}
              >
                <span className="name">{profile.name}</span>
                {profile.pinned ? (
                  <span className="pin-dot" aria-label="Pinned profile">
                    <Star size={12} />
                  </span>
                ) : null}
                <span className="meta">
                  <span className="mono">{profile.mcVersion}</span>
                  <span className="text-[var(--text-disabled)]">·</span>
                  {loaderLabels[profile.loader]}
                  <span className="text-[var(--text-disabled)]">·</span>
                  {profile.lastPlayed}
                </span>
                <span className="meta" style={{ marginTop: 6 }}>
                  <Pill tone={eraTone(profile.era)}>{eraLabels[profile.era]}</Pill>
                  <Pill tone="teal">{profile.runtime}</Pill>
                </span>
              </button>
            ))}
          </div>
        </section>
      </div>

      <aside className="flex flex-col gap-4 min-w-0">
        <div className="card">
          <div className="card-head">
            <span className="card-title">Preflight</span>
            <span className="ml-auto">
              {preflight ? (
                <Pill tone={preflight.canLaunch ? "ready" : "error"} dot>
                  {preflight.canLaunch ? "Ready" : "Blocked"}
                </Pill>
              ) : (
                <Pill>Checking…</Pill>
              )}
            </span>
          </div>
          <div className="card-body">
            {preflight ? (
              <>
                <div className="flex items-baseline gap-2 mb-1">
                  <span className="num text-[20px] font-semibold">{preflight.score}%</span>
                  <span className="row-sub">
                    {preflight.runtime} · Java {preflight.javaMajor}
                  </span>
                </div>
                {preflight.checks.slice(0, 3).map((check) => (
                  <CheckRow
                    key={check.id}
                    state={check.state}
                    label={check.label}
                    detail={check.detail}
                  />
                ))}
                <button
                  type="button"
                  className="btn w-full mt-3"
                  onClick={() => onNavigate("versions")}
                >
                  Review all checks
                </button>
              </>
            ) : (
              <div className="row-sub">Validating JRE, mods and JVM flags…</div>
            )}
          </div>
        </div>

        <div className="card">
          <div className="card-head">
            <span className="card-title">Last session</span>
            <span className="ml-auto">
              <Pill tone="ready" dot>
                1% low +12%
              </Pill>
            </span>
          </div>
          <div className="card-body">
            <div className="grid grid-cols-3 gap-3">
              <StatBlock label="Avg FPS" value="486" />
              <StatBlock label="1% low" value="214" />
              <StatBlock label="GC spikes" value="0" />
            </div>
            <div className="row-sub mt-3 flex items-center gap-1.5">
              <Sparkles size={12} className="text-[var(--accent-secondary)]" />
              Frame pacing stable · G1GC tuned preset
            </div>
          </div>
        </div>

        <div className="card">
          <div className="card-head">
            <span className="card-title">Quick join</span>
            <button
              type="button"
              className="icon-btn ml-auto"
              aria-label="Add server"
              onClick={() => onNotify("Add server opens in Versions → servers")}
            >
              <Plus size={14} />
            </button>
          </div>
          <div className="card-body flex flex-col gap-2">
            {servers.map((server) => (
              <button
                key={server.host}
                type="button"
                className="server-row"
                onClick={() => onNotify(`Joining ${server.host} with ${activeProfile.name}`)}
              >
                <span className="ping" aria-hidden="true">
                  <span />
                  <span />
                  <span />
                  <span />
                </span>
                <span className="flex-1 min-w-0 text-left">
                  <span className="row-title block truncate">{server.name}</span>
                  <span className="row-sub mono truncate">{server.host}</span>
                </span>
                <span className="num text-[11px] text-[var(--text-tertiary)]">{server.ping} ms</span>
                <Pill tone={server.version.startsWith("1.8") ? "legacy" : "neutral"}>
                  {server.version}
                </Pill>
              </button>
            ))}
            <div className="row-sub flex items-center gap-1.5 mt-1">
              <Gauge size={12} />
              Ping sampled locally — no server list telemetry
            </div>
          </div>
        </div>
      </aside>
    </div>
  );
}
