import { Settings } from "lucide-react";
import type { Screen } from "../lib/screens";
import { BrandMark } from "./BrandMark";
import { GithubIcon } from "./GithubIcon";

const items: Array<{ id: Screen; label: string; icon: typeof Settings }> = [];

export function NavRail({
  screen,
  onNavigate,
  consoleAlert,
}: {
  screen: Screen;
  onNavigate: (screen: Screen) => void;
  consoleAlert: boolean;
}) {
  return (
    <nav className="rail" aria-label="Primary">
      <div className="rail-brand" aria-hidden="true">
        <BrandMark size={22} />
      </div>

      <RailButton
        label="Home"
        active={screen === "home"}
        onClick={() => onNavigate("home")}
        icon={
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" aria-hidden="true">
            <path
              d="M4 10.5 12 4l8 6.5V20a1 1 0 0 1-1 1h-4.5v-6h-5v6H5a1 1 0 0 1-1-1v-9.5Z"
              stroke="currentColor"
              strokeWidth="1.6"
              strokeLinejoin="round"
            />
          </svg>
        }
      />

      <RailButton
        label="Versions"
        active={screen === "versions"}
        onClick={() => onNavigate("versions")}
        icon={
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" aria-hidden="true">
            <path d="m12 3 8.5 4.6v8.8L12 21l-8.5-4.6V7.6L12 3Z" stroke="currentColor" strokeWidth="1.5" strokeLinejoin="round" />
            <path d="M3.7 7.8 12 12.3l8.3-4.5M12 12.3V21" stroke="currentColor" strokeWidth="1.5" strokeLinejoin="round" />
          </svg>
        }
      />

      <RailButton
        label="HUD Studio"
        active={screen === "hud"}
        onClick={() => onNavigate("hud")}
        icon={
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" aria-hidden="true">
            <rect x="3.25" y="5.25" width="17.5" height="13.5" rx="2" stroke="currentColor" strokeWidth="1.5" />
            <path d="M7 9.5h4M7 12.5h2.5M15.5 9.5h1.5M14 12.5h3" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" />
          </svg>
        }
      />

      <RailButton
        label="Console"
        active={screen === "console"}
        onClick={() => onNavigate("console")}
        alert={consoleAlert}
        icon={
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" aria-hidden="true">
            <rect x="3.25" y="4.25" width="17.5" height="15.5" rx="2" stroke="currentColor" strokeWidth="1.5" />
            <path d="m7 9.5 3 2.5-3 2.5M12.5 15h4.5" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
          </svg>
        }
      />

      <div className="rail-spacer" />

      <a
        className="rail-item"
        data-label="GitHub · MIT"
        href="https://github.com/vantage-client/vantage"
        target="_blank"
        rel="noreferrer"
        aria-label="Vantage Client on GitHub"
      >
        <GithubIcon size={18} />
      </a>

      <RailButton
        label="Settings"
        active={screen === "settings"}
        onClick={() => onNavigate("settings")}
        icon={<Settings size={18} />}
      />
    </nav>
  );
}

function RailButton({
  label,
  active,
  onClick,
  icon,
  alert,
}: {
  label: string;
  active: boolean;
  onClick: () => void;
  icon: React.ReactNode;
  alert?: boolean;
}) {
  return (
    <button
      type="button"
      className="rail-item"
      data-label={label}
      aria-current={active ? "page" : undefined}
      aria-label={label}
      onClick={onClick}
    >
      {icon}
      {alert ? <i className="rail-dot" /> : null}
    </button>
  );
}

export { items };
