import {
  Cpu,
  FolderOpen,
  History,
  Info,
  Palette,
  ShieldCheck,
  SlidersHorizontal,
} from "lucide-react";
import { useEffect, useState } from "react";
import { GithubIcon } from "../components/GithubIcon";
import { Pill, Segmented, SliderRow, Toggle } from "../components/common";
import { api } from "../lib/ipc";
import type { AppInfo, ProfileSummary } from "../lib/types";

interface Props {
  info: AppInfo | null;
  profile: ProfileSummary | null;
  reduceMotion: boolean;
  onReduceMotionChange: (value: boolean) => void;
  onRamChange: (ramGb: number) => void;
  onNotify: (message: string) => void;
}

type Section = "general" | "java" | "appearance" | "snapshots" | "privacy" | "about";

const navGroups: Array<{
  heading: string;
  items: Array<{ id: Section; label: string; icon: typeof Cpu }>;
}> = [
  {
    heading: "Launcher",
    items: [
      { id: "general", label: "General", icon: SlidersHorizontal },
      { id: "appearance", label: "Appearance", icon: Palette },
    ],
  },
  {
    heading: "Runtime",
    items: [
      { id: "java", label: "Java & Memory", icon: Cpu },
      { id: "snapshots", label: "Time-Machine", icon: History },
    ],
  },
  {
    heading: "System",
    items: [
      { id: "privacy", label: "Privacy", icon: ShieldCheck },
      { id: "about", label: "About", icon: Info },
    ],
  },
];

const runtimes = [
  { major: 8, era: "Legacy PvP (1.7 – 1.12.2)", build: "Temurin 8u514" },
  { major: 17, era: "Classic (1.13 – 1.19.4)", build: "Temurin 17.0.14" },
  { major: 21, era: "Modern (1.20+)", build: "Temurin 21.0.5" },
];

export function SettingsScreen({
  info,
  profile,
  reduceMotion,
  onReduceMotionChange,
  onRamChange,
  onNotify,
}: Props) {
  const [section, setSection] = useState<Section>("general");
  const [ram, setRam] = useState(profile?.ramGb ?? 4);
  const [minimizeToTray, setMinimizeToTray] = useState(true);
  const [closeOnLaunch, setCloseOnLaunch] = useState(false);
  const [channel, setChannel] = useState<"stable" | "nightly">("stable");
  const [hudFont, setHudFont] = useState<"geist" | "minecraft" | "mono">("geist");
  const [hudRadius, setHudRadius] = useState(6);
  useEffect(() => {
    if (profile) setRam(profile.ramGb);
  }, [profile]);

  const saveRam = () => {
    onRamChange(ram);
    onNotify(`Saved ${ram}.0 GB heap allocation for ${profile?.name ?? "active profile"}`);
  };

  return (
    <div className="page-wrap">
      <div className="page-header">
        <div>
          <h1 className="page-title">Settings</h1>
          <p className="page-sub">Local-only configuration · persisted in SQLite · zero telemetry</p>
        </div>
        <Pill tone="ready" dot>
          Zero telemetry
        </Pill>
      </div>

      <div className="settings-layout">
        <nav className="settings-nav" aria-label="Settings categories">
          {navGroups.map((group) => (
            <div key={group.heading} className="settings-group">
              <div className="eyebrow settings-group-label">{group.heading}</div>
              {group.items.map((item) => {
                const Icon = item.icon;
                return (
                  <button
                    key={item.id}
                    type="button"
                    className="settings-nav-btn"
                    data-active={section === item.id}
                    onClick={() => setSection(item.id)}
                  >
                    <Icon size={15} />
                    <span>{item.label}</span>
                  </button>
                );
              })}
            </div>
          ))}
        </nav>

        <section className="settings-form">
          {section === "general" ? (
            <div className="flat-card">
              <div className="card-head">
                <h2 className="section-title">General</h2>
              </div>
              <div className="card-body">
                <div className="setting-row">
                  <div>
                    <div className="row-title">Minimize to tray while playing</div>
                    <div className="row-sub">Frees the taskbar and keeps the HUD IPC bridge alive.</div>
                  </div>
                  <Toggle
                    label="Minimize to tray"
                    checked={minimizeToTray}
                    onCheckedChange={setMinimizeToTray}
                  />
                </div>
                <div className="setting-row">
                  <div>
                    <div className="row-title">Close launcher when Minecraft starts</div>
                    <div className="row-sub">Reopen any time from the tray icon.</div>
                  </div>
                  <Toggle
                    label="Close on launch"
                    checked={closeOnLaunch}
                    onCheckedChange={setCloseOnLaunch}
                  />
                </div>
                <div className="setting-row">
                  <div>
                    <div className="row-title">Release channel</div>
                    <div className="row-sub">Both channels ship signed, reproducible builds.</div>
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
            <>
              <div className="flat-card">
                <div className="card-head">
                  <h2 className="section-title">Memory Allocation</h2>
                  <Pill tone={ram >= 2 && ram <= 8 ? "ready" : "warn"} dot>
                    {ram >= 2 && ram <= 8 ? "Recommended" : "Outside range"}
                  </Pill>
                </div>
                <div className="card-body flex flex-col gap-4">
                  <SliderRow
                    label={`Heap (−Xmx) for ${profile?.name ?? "Active Profile"}`}
                    value={ram}
                    min={1}
                    max={16}
                    step={1}
                    display={`${ram}.0 GB`}
                    onChange={setRam}
                  />
                  <div className="flex items-center justify-between gap-3">
                    <span className="row-sub">
                      Recommended band is 2–8 GB. Keep at least 2 GB free for the OS.
                    </span>
                    <button type="button" className="btn btn--primary btn--sm" onClick={saveRam}>
                      Save
                    </button>
                  </div>
                </div>
              </div>

              <div className="flat-card">
                <div className="card-head">
                  <h2 className="section-title">Isolated Temurin Runtimes</h2>
                  <Pill tone="ready" dot>
                    Auto-managed
                  </Pill>
                </div>
                <div className="card-body">
                  {runtimes.map((runtime) => (
                    <div key={runtime.major} className="setting-row">
                      <div>
                        <div className="row-title mono">Java {runtime.major}</div>
                        <div className="row-sub">
                          {runtime.era} · <span className="mono">{runtime.build}</span>
                        </div>
                      </div>
                      <button
                        type="button"
                        className="btn btn--sm"
                        onClick={() => {
                          void api
                            .verifyJava(runtime.major)
                            .then((installed) =>
                              onNotify(
                                installed
                                  ? `Java ${runtime.major} is installed and ready`
                                  : `Java ${runtime.major} is not installed yet`,
                              ),
                            )
                            .catch(() => onNotify(`Could not check Java ${runtime.major}`));
                        }}
                      >
                        Re-verify
                      </button>
                    </div>
                  ))}
                </div>
              </div>
            </>
          ) : null}

          {section === "appearance" ? (
            <div className="flat-card">
              <div className="card-head">
                <h2 className="section-title">Appearance &amp; Motion</h2>
              </div>
              <div className="card-body">
                <div className="setting-row">
                  <div>
                    <div className="row-title">In-game HUD font</div>
                    <div className="row-sub">Applies to the Right Shift overlay and every widget.</div>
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
                  <div>
                    <div className="row-title">HUD widget corner radius</div>
                    <div className="row-sub">Shared between HUD Studio and the in-game renderer.</div>
                  </div>
                  <div className="w-44">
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
                  <div>
                    <div className="row-title">Reduce animations</div>
                    <div className="row-sub">Disables transitions and honors prefers-reduced-motion.</div>
                  </div>
                  <Toggle
                    label="Reduce animations"
                    checked={reduceMotion}
                    onCheckedChange={onReduceMotionChange}
                  />
                </div>
              </div>
            </div>
          ) : null}

          {section === "snapshots" ? (
            <div className="flat-card">
              <div className="card-head">
                <h2 className="section-title">Time-Machine Snapshots</h2>
                <Pill tone="guide">Content-addressed</Pill>
              </div>
              <div className="card-body flex flex-col gap-4">
                <div className="row-sub">
                  Vantage keeps the newest 20 snapshots per profile in
                  <span className="mono"> %APPDATA%\Vantage\snapshots.db</span>.
                </div>
                <div className="chip-row">
                  <button
                    type="button"
                    className="btn btn--sm"
                    onClick={() => {
                      void api
                        .openSnapshotsFolder()
                        .then(() => onNotify("Opened the Vantage data folder"))
                        .catch((err: unknown) =>
                          onNotify(
                            err instanceof Error ? err.message : "Could not open the folder",
                          ),
                        );
                    }}
                  >
                    <FolderOpen size={13} /> Open folder
                  </button>
                  <button
                    type="button"
                    className="btn btn--primary btn--sm"
                    onClick={() => {
                      if (!profile) {
                        onNotify("No active profile to snapshot");
                        return;
                      }
                      void api
                        .createSnapshot(profile.id, "Manual snapshot")
                        .then((snapshot) => onNotify(`Snapshot #${snapshot.id} captured`))
                        .catch((err: unknown) =>
                          onNotify(err instanceof Error ? err.message : "Snapshot failed"),
                        );
                    }}
                  >
                    Snapshot now
                  </button>
                </div>
              </div>
            </div>
          ) : null}

          {section === "privacy" ? (
            <div className="flat-card">
              <div className="card-head">
                <h2 className="section-title">Privacy &amp; Credentials</h2>
                <Pill tone="ready" dot>
                  Zero telemetry
                </Pill>
              </div>
              <div className="card-body flex flex-col gap-3">
                <p className="row-sub">
                  Vantage ships zero analytics, zero remote fonts or CDN images, and zero background
                  telemetry. Credentials stay in the OS keyring and logs are redacted before export.
                </p>
                <div className="code-strip">
                  {info?.keyringService ?? "dev.vantage.client"} · OS Keyring
                </div>
              </div>
            </div>
          ) : null}

          {section === "about" ? (
            <div className="flat-card">
              <div className="card-head">
                <h2 className="section-title">About Vantage Client</h2>
                <Pill tone="ready">MIT</Pill>
              </div>
              <div className="card-body flex flex-col gap-3">
                <div>
                  <div className="kv-row">
                    <span className="kv-k">Launcher version</span>
                    <span className="kv-v mono">v{info?.version ?? "0.1.0"}</span>
                  </div>
                  <div className="kv-row">
                    <span className="kv-k">Tauri runtime</span>
                    <span className="kv-v mono">{info?.tauriVersion ?? "2.13.1"}</span>
                  </div>
                  <div className="kv-row">
                    <span className="kv-k">Platform</span>
                    <span className="kv-v mono">
                      {info?.os ?? "windows"} · {info?.arch ?? "x86_64"}
                    </span>
                  </div>
                  <div className="kv-row">
                    <span className="kv-k">HUD IPC protocol</span>
                    <span className="kv-v mono">v{info?.ipcProtocol ?? 1}</span>
                  </div>
                </div>
                <div className="eyebrow">Data Directory (Redacted)</div>
                <div className="code-strip">{info?.dataDir ?? "~/.vantage"}</div>
                <div className="chip-row mt-1">
                  <a
                    className="btn btn--sm"
                    href="https://github.com/vantage-client/vantage"
                    target="_blank"
                    rel="noreferrer"
                  >
                    <GithubIcon size={13} /> GitHub
                  </a>
                  <span className="row-sub mono">MIT · reproducible build</span>
                </div>
              </div>
            </div>
          ) : null}
        </section>
      </div>
    </div>
  );
}
