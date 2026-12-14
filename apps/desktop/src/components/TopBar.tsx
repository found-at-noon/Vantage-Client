import type { ReactNode } from "react";
import type { AccountSummary } from "../lib/types";
import { AccountsMenu } from "./AccountsMenu";
import { BrandMark } from "./BrandMark";
import { WindowControls } from "./WindowControls";

interface Task {
  message: string;
  percent: number;
}

interface Props {
  section: string;
  task: Task | null;
  accounts: AccountSummary[];
  onSelectAccount: (uuid: string) => void;
  onAddAccount: () => void;
  onNotify: (message: string) => void;
  rightSlot?: ReactNode;
}

export function TopBar({
  section,
  task,
  accounts,
  onSelectAccount,
  onAddAccount,
  onNotify,
  rightSlot,
}: Props) {
  return (
    <header className="topbar" data-tauri-drag-region>
      <div className="crumbs">
        <BrandMark size={14} withWordmark />
        <span className="sep">/</span>
        <strong>{section}</strong>
      </div>

      <div className="topbar-right">
        {task ? (
          <div className="task-pill" role="status" aria-live="polite">
            <span className="live-dot" style={{ background: "var(--status-active-fg)" }} />
            <span>{task.message}</span>
            <span className="track">
              <span style={{ width: `${task.percent}%` }} />
            </span>
            <span className="num">{task.percent}%</span>
          </div>
        ) : null}

        {rightSlot}

        <AccountsMenu
          accounts={accounts}
          onSelect={onSelectAccount}
          onAdd={onAddAccount}
          onNotify={onNotify}
        />

        <div className="w-px h-5 bg-[var(--border-subtle)] mx-1" />
        <WindowControls />
      </div>
    </header>
  );
}
