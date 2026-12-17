import { AlertTriangle, Check, Copy, Filter, ShieldCheck, Wrench } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { Pill, Toggle } from "../components/common";
import { logLines } from "../lib/fixtures";
import { api, copyText, IS_TAURI, onGameDiagnosis, onGameLog } from "../lib/ipc";
import type { CrashSignature, GameDiagnosis, InstanceMod, LogLine } from "../lib/types";

interface Props {
  diagnosis: GameDiagnosis | null;
  profileId: string;
  onProfileFixed: () => void;
  onNotify: (message: string) => void;
}

type Level = "all" | "info" | "warn" | "error" | "vantage" | "fix";

const levels: Array<{ value: Level; label: string }> = [
  { value: "all", label: "All" },
  { value: "info", label: "Info" },
  { value: "warn", label: "Warnings" },
  { value: "error", label: "Errors" },
  { value: "fix", label: "Solutions" },
  { value: "vantage", label: "Vantage" },
];

function normalizeLevel(level: string): LogLine["level"] {
  if (level === "warn" || level === "error" || level === "vantage" || level === "fix") return level;
  return "info";
}

function clock(): string {
  const now = new Date();
  return [now.getHours(), now.getMinutes(), now.getSeconds()]
    .map((part) => String(part).padStart(2, "0"))
    .join(":");
}

export function ConsoleScreen({ diagnosis, profileId, onProfileFixed, onNotify }: Props) {
  const [level, setLevel] = useState<Level>("all");
  const [query, setQuery] = useState("");
  const [autoScroll, setAutoScroll] = useState(true);
  const [signature, setSignature] = useState<CrashSignature | null>(diagnosis?.signature ?? null);
  const [dismissed, setDismissed] = useState(false);
  const [signatureCount, setSignatureCount] = useState(6);
  const [lines, setLines] = useState<LogLine[]>(IS_TAURI ? [] : logLines);
  const [fixing, setFixing] = useState(false);
  const [fixMods, setFixMods] = useState<InstanceMod[]>([]);
  const [selectedMod, setSelectedMod] = useState("");
  const bodyRef = useRef<HTMLDivElement>(null);

  const raw = useMemo(
    () =>
      lines
        .map((line) => `[${line.time}] ${line.level.toUpperCase()} ${line.message}`)
        .join("\n"),
    [lines],
  );

  useEffect(() => {
    if (diagnosis?.signature) {
      setSignature(diagnosis.signature);
      setDismissed(false);
    }
  }, [diagnosis]);

  useEffect(() => {
    if (signature?.fixKind !== "disable_mod") return;
    let alive = true;
    void api.listMods(profileId).then((mods) => {
      if (!alive) return;
      const candidates = mods.filter((mod) => mod.enabled && !mod.managed);
      setFixMods(candidates);
      setSelectedMod(candidates[0]?.filename ?? "");
    });
    return () => {
      alive = false;
    };
  }, [signature, profileId]);

  useEffect(() => {
    void api.crashSignatures().then((signatures) => setSignatureCount(signatures.length));
    if (!IS_TAURI) {
      void api.analyzeLog(logLines.map((line) => line.message).join("\n")).then(setSignature);
      return;
    }

    let unLog: (() => void) | undefined;
    let unDiagnosis: (() => void) | undefined;

    void api.recentLogs().then((existing) => {
      if (existing.length === 0) return;
      setLines((current) =>
        current.length > 0
          ? current
          : existing.map((line) => ({
              time: "",
              level: normalizeLevel(line.level),
              message: line.line,
            })),
      );
    });

    void onGameLog((line) => {
      setLines((current) => [
        ...current.slice(-1999),
        { time: clock(), level: normalizeLevel(line.level), message: line.line },
      ]);
    }).then((fn) => {
      unLog = fn;
    });

    void onGameDiagnosis((next) => {
      if (next.signature) {
        setSignature(next.signature);
        setDismissed(false);
      }
    }).then((fn) => {
      unDiagnosis = fn;
    });

    return () => {
      unLog?.();
      unDiagnosis?.();
    };
  }, []);

  const matched = lines.filter((line) => {
    const matchesLevel = level === "all" || line.level === level;
    const needle = query.trim().toLowerCase();
    const matchesQuery = needle.length === 0 || line.message.toLowerCase().includes(needle);
    return matchesLevel && matchesQuery;
  });
  // Keep potential-solution lines at the newest end of the console so they sit
  // in view with auto-scroll instead of being buried inside the error block.
  const filtered = [
    ...matched.filter((line) => line.level !== "fix"),
    ...matched.filter((line) => line.level === "fix"),
  ];

  useEffect(() => {
    if (!autoScroll) return;
    const body = bodyRef.current;
    if (body) body.scrollTop = body.scrollHeight;
  }, [autoScroll, level, query, lines]);

  const copyRedacted = async () => {
    const safe = await api.redactLog(raw);
    const ok = await copyText(safe);
    onNotify(ok ? "Copied redacted log — usernames, paths and tokens scrubbed" : "Clipboard unavailable");
  };

  const applySignatureFix = async (modFile?: string) => {
    if (!signature) return;
    setFixing(true);
    try {
      const result = await api.applyCrashFix(profileId, signature.id, modFile);
      onNotify(result.message);
      onProfileFixed();
      if (modFile) {
        setFixMods((current) => current.filter((mod) => mod.filename !== modFile));
      }
      setDismissed(true);
    } catch (error) {
      onNotify(error instanceof Error ? error.message : "Crash Doctor fix failed");
    } finally {
      setFixing(false);
    }
  };

  return (
    <div className="page-wrap">
      <div className="page-header">
        <div>
          <h1 className="page-title">Console &amp; Crash Doctor</h1>
          <p className="page-sub">
            Live JVM stdout/stderr · automatic failure signatures · safe redaction enabled by default
          </p>
        </div>
        <div className="chip-row">
          <Pill tone="ready" dot>
            Safe Redaction Default
          </Pill>
          <Pill mono>{signatureCount} signatures</Pill>
        </div>
      </div>

      <section className="flat-card console-shell">
        <div className="console-toolbar">
          <div className="chip-row">
            {levels.map((option) => (
              <button
                key={option.value}
                type="button"
                className="chip"
                aria-pressed={level === option.value}
                onClick={() => setLevel(option.value)}
              >
                {option.label}
              </button>
            ))}
          </div>

          <label className="search-field w-56">
            <Filter size={13} />
            <input
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder="Filter log lines…"
              aria-label="Filter log output"
            />
            <span className="mono row-sub">
              {filtered.length}/{lines.length}
            </span>
          </label>

          <div className="ml-auto chip-row">
            <span className="row-sub">Auto-scroll</span>
            <Toggle label="Auto-scroll" checked={autoScroll} onCheckedChange={setAutoScroll} />
            <button type="button" className="btn btn--primary btn--sm" onClick={() => void copyRedacted()}>
              <Copy size={12} /> Copy Redacted
            </button>
          </div>
        </div>

        {/* Dedicated Crash Doctor diagnostic surface */}
        {signature && !dismissed ? (
          <div className="crash-surface" role="alert">
            <div className="flex items-start gap-3">
              <span className="check-icon check-icon--error">
                <AlertTriangle size={12} />
              </span>
              <div className="flex-1 min-w-0">
                <div className="chip-row">
                  <strong className="section-title">Crash Doctor · {signature.title}</strong>
                  <Pill tone="error">{signature.severity}</Pill>
                </div>
                <p className="row-sub mt-1">{signature.rootCause}</p>
                <div className="chip-row mt-3">
                  {signature.fixKind === "raise_ram" ||
                  signature.fixKind === "resolve_deps" ||
                  signature.fixKind === "use_vulkan" ? (
                    <button
                      type="button"
                      className="btn btn--primary btn--sm"
                      disabled={fixing}
                      onClick={() => void applySignatureFix()}
                    >
                      <Wrench size={12} /> {fixing ? "Applying…" : signature.fixLabel}
                    </button>
                  ) : signature.fixKind === "disable_mod" ? (
                    <>
                      <select
                        className="select"
                        aria-label="Mod to disable"
                        value={selectedMod}
                        disabled={fixing || fixMods.length === 0}
                        onChange={(event) => setSelectedMod(event.target.value)}
                      >
                        {fixMods.length === 0 ? (
                          <option value="">No enabled mods</option>
                        ) : (
                          fixMods.map((mod) => (
                            <option key={mod.filename} value={mod.filename}>
                              {mod.filename}
                            </option>
                          ))
                        )}
                      </select>
                      <button
                        type="button"
                        className="btn btn--primary btn--sm"
                        disabled={fixing || !selectedMod}
                        onClick={() => void applySignatureFix(selectedMod)}
                      >
                        <Wrench size={12} /> {fixing ? "Applying…" : signature.fixLabel}
                      </button>
                    </>
                  ) : (
                    <span className="row-sub">No automatic repair — see the guidance.</span>
                  )}
                  <button
                    type="button"
                    className="btn btn--sm"
                    onClick={() => onNotify(signature.fixDetail)}
                  >
                    Why this happened
                  </button>
                </div>
              </div>
              <button
                type="button"
                className="btn btn--ghost btn--sm"
                onClick={() => setDismissed(true)}
              >
                Dismiss
              </button>
            </div>
          </div>
        ) : null}

        <div className="console-body" ref={bodyRef}>
          {filtered.map((line, index) => (
            <div key={`${line.time}-${index}`} className="log-line" data-level={line.level}>
              <span className="log-t">{line.time}</span>
              <span className="log-lv">
                {line.level === "vantage"
                  ? "VNTG"
                  : line.level === "fix"
                    ? "FIX"
                    : line.level.toUpperCase()}
              </span>
              <span className="log-msg">{line.message}</span>
            </div>
          ))}
          {lines.length === 0 ? (
            <div className="flex flex-col items-center justify-center gap-2 py-16 text-center">
              <span className="row-title">No session yet</span>
              <span className="row-sub">
                Launch a profile from Home — JVM stdout and stderr stream here in real time.
              </span>
            </div>
          ) : filtered.length === 0 ? (
            <div className="px-4 py-6 row-sub">No lines match the current filter.</div>
          ) : null}
        </div>

        <div className="flex items-center justify-between gap-3 px-4 py-2 border-t border-[var(--border-hairline)] row-sub">
          <span className="inline-flex items-center gap-1.5 mono">
            <Check size={12} className="text-[var(--state-ready-fg)]" />
            {filtered.length} lines · latest.log
          </span>
          <span className="inline-flex items-center gap-1.5">
            <ShieldCheck size={12} />
            Home paths, usernames, and tokens are scrubbed before export
          </span>
        </div>
      </section>
    </div>
  );
}
