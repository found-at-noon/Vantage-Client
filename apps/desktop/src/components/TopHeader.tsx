import { Settings } from "lucide-react";
import type { AppNotification } from "../lib/notifications";
import type { AccountSummary } from "../lib/types";
import type { Screen } from "../lib/screens";
import { AccountsMenu } from "./AccountsMenu";
import { BrandMark } from "./BrandMark";
import { NotificationsMenu } from "./NotificationsMenu";
import { WindowControls } from "./WindowControls";

interface Props {
  screen: Screen;
  onNavigate: (screen: Screen) => void;
  consoleAlert: boolean;
  notifications: AppNotification[];
  onMarkNotificationsRead: () => void;
  onClearNotifications: () => void;
  accounts: AccountSummary[];
  onSelectAccount: (uuid: string) => void;
  onAddAccount: () => void;
  onMicrosoftSignedIn: () => void;
  onNotify: (message: string) => void;
}

const navItems: Array<{ id: Screen; label: string }> = [
  { id: "home", label: "Home" },
  { id: "versions", label: "Versions" },
  { id: "stats", label: "Stats" },
  { id: "hud", label: "HUD" },
  { id: "console", label: "Console" },
];

export function TopHeader({
  screen,
  onNavigate,
  consoleAlert,
  notifications,
  onMarkNotificationsRead,
  onClearNotifications,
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
        <NotificationsMenu
          notifications={notifications}
          consoleAlert={consoleAlert}
          onMarkAllRead={onMarkNotificationsRead}
          onClear={onClearNotifications}
          onOpenConsole={() => onNavigate("console")}
        />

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
