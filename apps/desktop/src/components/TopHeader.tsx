import { Bell, Download, Settings } from "lucide-react";
import { formatPhase } from "../lib/labels";
import type { AccountSummary } from "../lib/types";
import type { Screen } from "../lib/screens";
import { AccountsMenu } from "./AccountsMenu";
import { BrandMark } from "./BrandMark";
import { WindowControls } from "./WindowControls";

interface Task {
  phase: string | null;
  message: string;
  percent: number;
}

interface Props {
  screen: Screen;
  onNavigate: (screen: Screen) => void;
  task: Task | null;
  consoleAlert: boolean;
  accounts: AccountSummary[];
  onSelectAccount: (uuid: string) => void;
  onAddAccount: () => void;
  onMicrosoftSignedIn: () => void;
  onNotify: (message: string) => void;
}

const navItems: Array<{ id: Screen; label: string }> = [
  { id: "home", label: "Home" },
  { id: "versions", label: "Versions" },
  { id: "hud", label: "HUD" },
  { id: "console", label: "Console" },
];

export function TopHeader({
  screen,
  onNavigate,
  task,
  consoleAlert,
  accounts,
  onSelectAccount,
  onAddAccount,
  onMicrosoftSignedIn,
  onNotify,
}: Props) {
  const overlay = screen === "home";

  return (
    <header
      className={overlay ? "top-header top-header--overlay" : "top-header"}
      data-tauri-drag-region="deep"
    >
      <button
        type="button"
        className="brand-trigger"
        onClick={() => onNavigate("home")}
        aria-label="Vantage Home"
      >
        <BrandMark size={22} withWordmark />
      </button>

      <nav className="top-nav" aria-label="Primary">
        {navItems.map((item) => (
          <button
            key={item.id}
            type="button"
            className="nav-link"
            aria-current={screen === item.id ? "page" : undefined}
            onClick={() => onNavigate(item.id)}
          >
            <span>{item.label}</span>
            {item.id === "console" && consoleAlert ? (
              <span className="nav-alert-dot" aria-label="Attention required" />
            ) : null}
          </button>
        ))}
      </nav>

      <div className="header-right">
        {task ? (
          <button
            type="button"
            className="task-chip"
            role="status"
            aria-live="polite"
            title={`${task.message} (${task.percent}%)`}
            aria-label={`${formatPhase(task.phase)} ${task.percent}% — open Console`}
            onClick={() => onNavigate("console")}
          >
            <Download size={13} className="task-chip-icon" aria-hidden="true" />
            <span className="task-chip-phase">{formatPhase(task.phase)}</span>
            <span className="task-chip-pct num">{task.percent}%</span>
            <span className="task-chip-meter" aria-hidden="true">
              <span
                className="task-chip-fill"
                style={{
                  transform: `scaleX(${Math.max(0, Math.min(100, task.percent)) / 100})`,
                }}
              />
            </span>
          </button>
        ) : null}

        <button
          type="button"
          className="chrome-btn"
          aria-label="Console & Crash Doctor"
          onClick={() => onNavigate("console")}
        >
          <Bell size={16} />
          {consoleAlert ? <span className="chrome-dot" /> : null}
        </button>

        <button
          type="button"
          className="chrome-btn"
          aria-label="Settings"
          aria-current={screen === "settings" ? "page" : undefined}
          onClick={() => onNavigate("settings")}
        >
          <Settings size={16} />
        </button>

        <AccountsMenu
          accounts={accounts}
          onSelect={onSelectAccount}
          onAdd={onAddAccount}
          onMicrosoftSignedIn={onMicrosoftSignedIn}
          onNotify={onNotify}
        />

        <span className="header-sep" aria-hidden="true" />
        <WindowControls />
      </div>
    </header>
  );
}
