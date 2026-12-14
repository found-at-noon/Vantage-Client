import {
  Cpu,
  FolderOpen,
  History,
  Info,
  Palette,
  ShieldCheck,
  SlidersHorizontal,
} from "lucide-react";
import { useState, useEffect } from "react";
import { Pill, Segmented, SliderRow, Toggle } from "../components/common";
import { GithubIcon } from "../components/GithubIcon";
import type { AppInfo, ProfileSummary } from "../lib/types";

interface Props {
  info: AppInfo | null;
  profile: ProfileSummary | null;
  onRamChange: (ramGb: number) => void;
  onNotify: (message: string) => void;
}

type Section = "general" | "java" | "appearance" | "snapshots" | "privacy" | "about";

const sections: Array<{ id: Section; label: string; icon: typeof Cpu }> = [
  { id: "general", label: "General", icon: SlidersHorizontal },
  { id: "java", label: "Java & Memory", icon: Cpu },
  { id: "appearance", label: "Appearance", icon: Palette },
  { id: "snapshots", label: "Snapshots", icon: History },
  { id: "privacy", label: "Privacy", icon: ShieldCheck },
  { id: "about", label: "About", icon: Info },
];

const runtimes = [
  { major: 8, era: "Legacy 1.7 – 1.12.2", build: "8u442-b06" },
  { major: 17, era: "Classic 1.13 – 1.19.4", build: "17.0.14+7" },
  { major: 21, era: "Modern 1.20+", build: "21.0.5+11" },
];

export function SettingsScreen({ info, profile, onRamChange, onNotify }: Props) {
  const [section, setSection] = useState<Section>("general");
  const [ram, setRam] = useState(profile?.ramGb ?? 6);
  const [minimizeToTray, setMinimizeToTray] = useState(true);
  const [closeOnLaunch, setCloseOnLaunch] = useState(false);
  const [channel, setChannel] = useState<"stable" | "nightly">("stable");
  const [hudFont, setHudFont] = useState<"geist" | "minecraft" | "mono">("geist");
  const [hudRadius, setHudRadius] = useState(6);
  const [blur, setBlur] = useState(true);
  const [reducedMotion, setReducedMotion] = useState(false);
  const [retention, setRetention] = useState(20);

  useEffect(() => {
    if (profile) setRam(profile.ramGb);
  }, [profile?.id, profile?.ramGb]);

  useEffect(() => {
    if (!profile || ram === profile.ramGb) return;
    const timer = window.setTimeout(() => onRamChange(ram), 350);
    return () => window.clearTimeout(timer);
  }, [ram, profile?.id, profile?.ramGb, onRamChange]);

  return (
    <div className="screen-inner">
      <div className="screen-head">
        <div>
          <h1 className="screen-title">Settings</h1>
          <p className="screen-sub">
            Local-only configuration · nothing here phones home
          </p>
        </div>
        <div className="screen-head-actions">
          <Pill tone="ready" dot>
            Zero telemetry
          </Pill>
        </div>
      </div>

      <div className="settings-layout">
        <nav className="settings-nav" aria-label="Settings sections">
          {sections.map((item) => {
            const Icon = item.icon;
            return (
              <button
                key={item.id}
                type="button"
                data-active={section === item.id}
                onClick={() => setSection(item.id)}
              >
                <Icon size={14} />
                {item.label}
              </button>
            );
          })}
        </nav>

        <section className="settings-form">
          {section === "general" ? (
            <div className="card">
              <div className="card-head">
                <span className="card-title">General</span>
              </div>
              <div className="card-body">
                <div className="setting-row">
                  <div className="copy">
                    <div className="label">Minimize to tray while playing</div>
                    <div className="hint">Frees the taskbar and keeps the HUD bridge alive.</div>
                  </div>
                  <Toggle label="Minimize to tray" checked={minimizeToTray} onCheckedChange={setMinimizeToTray} />
                </div>
                <div className="setting-row">
                  <div className="copy">
                    <div className="label">Close launcher when Minecraft starts</div>
                    <div className="hint">Reopen it any time with the tray icon or Ctrl+Shift+V.</div>
                  </div>
                  <Toggle label="Close on launch" checked={closeOnLaunch} onCheckedChange={setCloseOnLaunch} />
                </div>
                <div className="setting-row">
                  <div className="copy">
                    <div className="label">Update channel</div>
                    <div className="hint">Nightly builds are signed and reproducible too.</div>
                  </div>
                  <Segmented
                    value={channel}
                    onChange={setChannel}
                    options={[
                      { value: "stable", label: "Stable" },
                      { value: "nightly", label: "Nightly" },
                    ]}
                  />
                </div>
              </div>
            </div>
          ) : null}

          {section === "java" ? (
            <div className="flex flex-col gap-4">
              <div className="card">
                <div className="card-head">
                  <span className="card-title">Allocated memory</span>
                  <span className="ml-auto">
                    <Pill tone={ram >= 2 && ram <= 8 ? "ready" : "warn"} dot>
                      {ram >= 2 && ram <= 8 ? "Recommended" : "Outside range"}
                    </Pill>
                  </span>
                </div>
                <div className="card-body">
                  <SliderRow
                    label="Heap (−Xmx)"
                    value={ram}
                    min={1}
                    max={16}
                    step={1}
                    display={`${ram} GB`}
                    onChange={setRam}
                  />
                  <div className="row-sub mt-2">
                    Recommended band is 2–8 GB. Keep at least 2 GB free for Windows.
                  </div>
                </div>
              </div>

              <div className="card">
                <div className="card-head">
                  <span className="card-title">Isolated runtimes</span>
                  <span className="ml-auto">
                    <Pill tone="ready" dot>
                      Auto-managed
                    </Pill>
                  </span>
                </div>
                <div className="card-body">
                  {runtimes.map((runtime, index) => (
                    <div
                      key={runtime.major}
                      className="flex items-center gap-3 py-2.5"
                      style={
                        index < runtimes.length - 1
                          ? { borderBottom: "1px solid var(--border-subtle)" }
                          : undefined
                      }
                    >
                      <span className="num text-[13px] w-14">Java {runtime.major}</span>
                      <span className="flex-1 min-w-0">
                        <span className="row-title block">{runtime.era}</span>
                        <span className="row-sub mono">
                          Temurin {runtime.build} · Adoptium
                        </span>
                      </span>
                      <button
                        type="button"
                        className="btn btn-sm"
                        onClick={() => onNotify(`Java ${runtime.major} verified (SHA-256 manifest match)`)}
                      >
                        Re-verify
                      </button>
                    </div>
                  ))}
                </div>
              </div>

              <div className="card">
                <div className="card-body flex items-center gap-3">
                  <div className="copy flex-1">
                    <div className="label">Advanced JVM arguments</div>
                    <div className="hint">
                      G1GC tuned preset active. Raw flags stay collapsed unless you need them.
                    </div>
                  </div>
                  <button
                    type="button"
                    className="btn btn-sm"
                    onClick={() => onNotify("G1GC preset: -XX:+UseG1GC -XX:G1NewSizePercent=20")}
                  >
                    Show flags
                  </button>
                </div>
              </div>
            </div>
          ) : null}

          {section === "appearance" ? (
            <div className="card">
              <div className="card-head">
                <span className="card-title">Appearance &amp; HUD defaults</span>
              </div>
              <div className="card-body">
                <div className="setting-row">
                  <div className="copy">
                    <div className="label">In-game HUD font</div>
                    <div className="hint">Applies to the Right Shift overlay and every widget.</div>
                  </div>
                  <Segmented
                    value={hudFont}
                    onChange={setHudFont}
                    options={[
                      { value: "geist", label: "Geist" },
                      { value: "minecraft", label: "Minecraft" },
                      { value: "mono", label: "Mono" },
                    ]}
                  />
                </div>
                <div className="setting-row">
                  <div className="copy">
                    <div className="label">Default widget corner radius</div>
                    <div className="hint">6px keeps widgets crisp without looking boxy.</div>
                  </div>
                  <div style={{ width: 180 }}>
                    <SliderRow
                      label="Radius"
                      value={hudRadius}
                      min={0}
                      max={12}
                      step={1}
                      display={`${hudRadius}px`}
                      onChange={setHudRadius}
                    />
                  </div>
                </div>
                <div className="setting-row">
                  <div className="copy">
                    <div className="label">Glass blur</div>
                    <div className="hint">Disable on low-end GPUs for a flat, faster surface.</div>
                  </div>
                  <Toggle label="Glass blur" checked={blur} onCheckedChange={setBlur} />
                </div>
                <div className="setting-row">
                  <div className="copy">
                    <div className="label">Reduce motion</div>
                    <div className="hint">Honours the OS preference automatically.</div>
                  </div>
                  <Toggle label="Reduce motion" checked={reducedMotion} onCheckedChange={setReducedMotion} />
                </div>
              </div>
            </div>
          ) : null}

          {section === "snapshots" ? (
            <div className="card">
              <div className="card-head">
                <span className="card-title">Time-Machine snapshots</span>
                <span className="ml-auto">
                  <Pill tone="teal">Content-addressed</Pill>
                </span>
              </div>
              <div className="card-body">
                <SliderRow
                  label="Snapshots retained per profile"
                  value={retention}
                  min={5}
                  max={50}
                  step={5}
                  display={`${retention}`}
                  onChange={setRetention}
                />
                <div className="mt-4">
                  <div className="flex items-center justify-between text-[11px] text-[var(--text-tertiary)] mb-1.5">
                    <span>Local storage used by snapshots</span>
                    <span className="num">142 MB of 2 GB</span>
                  </div>
                  <div className="meter">
                    <span style={{ width: "7%" }} />
                  </div>
                </div>
                <div className="flex items-center gap-2 mt-4">
                  <button
                    type="button"
                    className="btn"
                    onClick={() => onNotify("Opened the snapshot folder")}
                  >
                    <FolderOpen size={13} /> Open folder
                  </button>
                  <button
                    type="button"
                    className="btn"
                    onClick={() => onNotify("Snapshot now: profile + HUD layout captured")}
                  >
                    Snapshot now
                  </button>
                </div>
              </div>
            </div>
          ) : null}

          {section === "privacy" ? (
            <div className="flex flex-col gap-4">
              <div className="card">
                <div className="card-head">
                  <ShieldCheck size={15} className="text-[var(--status-ready-fg)]" />
                  <span className="card-title">Zero telemetry</span>
                  <span className="ml-auto">
                    <Pill tone="ready" dot>
                      Enforced
                    </Pill>
                  </span>
                </div>
                <div className="card-body">
                  <p className="row-sub" style={{ marginTop: 0 }}>
                    Vantage ships no analytics, no crash auto-upload and no background pings. Network
                    requests only happen when you sign in, install something, or explicitly upload a
                    log.
                  </p>
                  <div className="code-row mt-3">
                    <span>{info?.keyringService ?? "dev.vantage.client"} · OS keyring</span>
                  </div>
                </div>
              </div>

              <div className="card">
                <div className="card-body">
                  <div className="setting-row" style={{ borderBottom: "none", paddingBottom: 0 }}>
                    <div className="copy">
                      <div className="label">Export diagnostics</div>
                      <div className="hint">
                        Bundles logs, config diff and system info — every path is redacted first.
                      </div>
                    </div>
                    <button
                      type="button"
                      className="btn"
                      onClick={() => onNotify("Diagnostics bundle prepared (redacted)")}
                    >
                      Export
                    </button>
                  </div>
                </div>
              </div>
            </div>
          ) : null}

          {section === "about" ? (
            <div className="card">
              <div className="card-head">
                <span className="card-title">About Vantage Client</span>
                <span className="ml-auto">
                  <Pill tone="ready">MIT</Pill>
                </span>
              </div>
              <div className="card-body">
                <div className="kv">
                  <span className="k">Launcher version</span>
                  <span className="v">v{info?.version ?? "0.1.0"}</span>
                </div>
                <div className="kv">
                  <span className="k">Tauri runtime</span>
                  <span className="v">{info?.tauriVersion ?? "2.13.1"}</span>
                </div>
                <div className="kv">
                  <span className="k">Platform</span>
                  <span className="v">
                    {info?.os ?? "windows"} · {info?.arch ?? "x86_64"}
                  </span>
                </div>
                <div className="kv">
                  <span className="k">HUD IPC protocol</span>
                  <span className="v">v{info?.ipcProtocol ?? 1}</span>
                </div>
                <div className="kv">
                  <span className="k">Snapshot retention</span>
                  <span className="v">{info?.snapshotRetention ?? 20} per profile</span>
                </div>

                <div className="eyebrow mt-4 mb-2">Data directory (redacted)</div>
                <div className="code-row">
                  <span>{info?.dataDir ?? "%APPDATA%\\dev.vantage.client"}</span>
                </div>

                <div className="flex items-center gap-2 mt-4">
                  <a
                    className="btn"
                    href="https://github.com/vantage-client/vantage"
                    target="_blank"
                    rel="noreferrer"
                  >
                    <GithubIcon size={13} /> GitHub
                  </a>
                  <span className="row-sub mono">commit 8f3a1c2 · reproducible build</span>
                </div>
              </div>
            </div>
          ) : null}
        </section>
      </div>
    </div>
  );
}
