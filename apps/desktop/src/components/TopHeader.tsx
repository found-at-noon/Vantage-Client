import { Bell, Settings } from "lucide-react";
import type { AccountSummary } from "../lib/types";
import type { Screen } from "../lib/screens";
import { AccountsMenu } from "./AccountsMenu";
import { BrandMark } from "./BrandMark";
import { WindowControls } from "./WindowControls";

interface Task {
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
  onNotify,
}: Props) {
  const overlay = screen === "home";

  return (
    <header
      className={overlay ? "top-header top-header--overlay" : "top-header"}
      data-tauri-drag-region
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
          <div className="task-pill" role="status" aria-live="polite">
            <span className="task-pill-label">{task.message}</span>
            <span className="num">{task.percent}%</span>
          </div>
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
          onNotify={onNotify}
        />

        <span className="header-sep" aria-hidden="true" />
        <WindowControls />
      </div>
    </header>
  );
}
