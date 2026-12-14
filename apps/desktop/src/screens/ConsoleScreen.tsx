import { AlertTriangle, Check, Copy, Filter, ShieldCheck, Upload, Wrench } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { Pill, Toggle } from "../components/common";
import {
  api,
  copyText,
  IS_TAURI,
  onGameDiagnosis,
  onGameLog,
} from "../lib/ipc";
import { logLines } from "../lib/fixtures";
import type { CrashSignature, LogLine } from "../lib/types";

interface Props {
  onNotify: (message: string) => void;
}

type Level = "all" | "info" | "warn" | "error" | "vantage";

const levels: Array<{ value: Level; label: string }> = [
  { value: "all", label: "All" },
  { value: "info", label: "Info" },
  { value: "warn", label: "Warnings" },
  { value: "error", label: "Errors" },
  { value: "vantage", label: "Vantage" },
];

function normalizeLevel(level: string): LogLine["level"] {
  if (level === "warn" || level === "error" || level === "vantage") return level;
  return "info";
}

function clock(): string {
  const now = new Date();
  return [now.getHours(), now.getMinutes(), now.getSeconds()]
    .map((part) => String(part).padStart(2, "0"))
    .join(":");
}

export function ConsoleScreen({ onNotify }: Props) {
  const [level, setLevel] = useState<Level>("all");
  const [query, setQuery] = useState("");
  const [autoScroll, setAutoScroll] = useState(true);
  const [signature, setSignature] = useState<CrashSignature | null>(null);
  const [dismissed, setDismissed] = useState(false);
  const [signatureCount, setSignatureCount] = useState(6);
  const [lines, setLines] = useState<LogLine[]>(IS_TAURI ? [] : logLines);
  const bodyRef = useRef<HTMLDivElement>(null);

  const raw = useMemo(
    () => lines.map((line) => `[${line.time}] ${line.level.toUpperCase()} ${line.message}`).join("\n"),
    [lines],
  );

  useEffect(() => {
    void api.crashSignatures().then((signatures) => setSignatureCount(signatures.length));
    if (!IS_TAURI) {
      void api.analyzeLog(logLines.map((line) => line.message).join("\n")).then(setSignature);
      return;
    }

    let unLog: (() => void) | undefined;
    let unDiagnosis: (() => void) | undefined;

    // Replay whatever the current session already logged before this screen mounted.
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
    void onGameDiagnosis((diagnosis) => {
      if (diagnosis.signature) {
        setSignature(diagnosis.signature);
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

  const filtered = lines.filter((line) => {
    const matchesLevel = level === "all" || line.level === level;
    const needle = query.trim().toLowerCase();
    const matchesQuery = needle.length === 0 || line.message.toLowerCase().includes(needle);
    return matchesLevel && matchesQuery;
  });

  useEffect(() => {
    if (!autoScroll) return;
    const body = bodyRef.current;
    if (body) body.scrollTop = body.scrollHeight;
  }, [autoScroll, level, query, lines]);

  const copyRedacted = async () => {
    const safe = await api.redactLog(raw);
    const ok = await copyText(safe);
    onNotify(ok ? "Copied — usernames, paths and tokens redacted" : "Clipboard unavailable");
  };

  return (
    <div className="screen-inner">
      <div className="screen-head">
        <div>
          <h1 className="screen-title">Console</h1>
          <p className="screen-sub">
            Live JVM stdout/stderr with Crash Doctor signatures · redaction always on
          </p>
        </div>
        <div className="screen-head-actions">
          <Pill tone="ready" dot>
            Redaction on
          </Pill>
          <Pill tone="teal">{signatureCount} signatures loaded</Pill>
        </div>
      </div>

      <section className="card console-shell">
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
                {option.value === "error" ? (
                  <span className="pill-dot" style={{ color: "var(--status-error-fg)" }} />
                ) : null}
              </button>
            ))}
          </div>

          <label className="search" style={{ width: 240 }}>
            <Filter size={13} />
            <input
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder="Filter log output…"
              aria-label="Filter log output"
            />
            <span className="mono text-[10px] text-[var(--text-disabled)]">
              {filtered.length}/{lines.length}
            </span>
          </label>

          <div className="ml-auto flex items-center gap-1.5">
            <span className="row-sub mr-1">Auto-scroll</span>
            <Toggle label="Auto-scroll" checked={autoScroll} onCheckedChange={setAutoScroll} />
            <button type="button" className="btn btn-sm ml-1" onClick={() => void copyRedacted()}>
              <Copy size={12} /> Copy redacted
            </button>
            <button
              type="button"
              className="btn btn-sm"
              onClick={() => onNotify("Upload requires explicit confirmation — zero telemetry")}
            >
              <Upload size={12} /> mclo.gs
            </button>
          </div>
        </div>

        {signature && !dismissed ? (
          <div className="m-3 p-3 rounded-[10px] crash-card">
            <div className="flex items-start gap-2">
              <span className="check-icon error mt-0.5">
                <AlertTriangle size={12} />
              </span>
              <div className="flex-1 min-w-0">
                <div className="flex items-center gap-2">
                  <span className="card-title">Crash Doctor · {signature.title}</span>
                  <Pill tone="error">{signature.severity}</Pill>
                </div>
                <p className="row-sub mt-1">{signature.rootCause}</p>
                <div className="flex items-center gap-2 mt-2">
                  <button
                    type="button"
                    className="btn btn-primary btn-sm"
                    onClick={() => {
                      setDismissed(true);
                      onNotify(`${signature.fixLabel} — snapshot #42 created first`);
                    }}
                  >
                    <Wrench size={12} /> {signature.fixLabel}
                  </button>
                  <button
                    type="button"
                    className="btn btn-sm"
                    onClick={() => onNotify(signature.fixDetail)}
                  >
                    How it works
                  </button>
                  <span className="row-sub ml-1 num">matched 1 signature</span>
                </div>
              </div>
              <button
                type="button"
                className="btn btn-quiet btn-sm"
                onClick={() => setDismissed(true)}
                aria-label="Dismiss crash card"
              >
                Dismiss
              </button>
            </div>
          </div>
        ) : null}

        <div className="console-body" ref={bodyRef}>
          {filtered.map((line, index) => (
            <div key={`${line.time}-${index}`} className="log-line" data-level={line.level}>
              <span className="t">{line.time}</span>
              <span className="lv">{line.level === "vantage" ? "VNTG" : line.level.toUpperCase()}</span>
              <span className="msg">{line.message}</span>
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

        <div className="flex items-center gap-3 px-4 py-2 border-t border-[var(--border-subtle)] text-[11px] text-[var(--text-tertiary)]">
          <span className="flex items-center gap-1.5">
            <Check size={11} className="text-[var(--status-ready-fg)]" />
            {filtered.length} lines
          </span>
          <span className="mono">latest.log</span>
          <span className="ml-auto flex items-center gap-1.5">
            <ShieldCheck size={11} />
            Home paths and tokens are scrubbed before leaving the host
          </span>
        </div>
      </section>
    </div>
  );
}
