import * as Popover from "@radix-ui/react-popover";
import { AlertTriangle, ArrowUpRight, Bell, Check, Trash2 } from "lucide-react";
import { useState } from "react";
import type { AppNotification } from "../lib/notifications";

interface Props {
  notifications: AppNotification[];
  consoleAlert: boolean;
  onMarkAllRead: () => void;
  onClear: () => void;
  onOpenConsole: () => void;
}

function formatTime(timestamp: number): string {
  return new Date(timestamp).toLocaleTimeString([], {
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function NotificationsMenu({
  notifications,
  consoleAlert,
  onMarkAllRead,
  onClear,
  onOpenConsole,
}: Props) {
  const [open, setOpen] = useState(false);
  const unread = notifications.filter((notification) => !notification.read).length;

  return (
    <Popover.Root
      open={open}
      onOpenChange={(next) => {
        setOpen(next);
        if (next) onMarkAllRead();
      }}
    >
      <Popover.Trigger asChild>
        <button
          type="button"
          className="chrome-btn"
          aria-label={unread > 0 ? `Notifications (${unread} unread)` : "Notifications"}
          aria-current={open ? "page" : undefined}
        >
          <Bell size={16} />
          {unread > 0 ? (
            <span className="notif-badge" aria-hidden="true">
              {unread > 9 ? "9+" : unread}
            </span>
          ) : consoleAlert ? (
            <span className="chrome-dot" aria-hidden="true" />
          ) : null}
        </button>
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Content className="popover notifications-popover" align="end" sideOffset={8}>
          <div className="notifications-head">
            <div>
              <div className="eyebrow">Notifications</div>
              <div className="row-sub">
                {notifications.length === 0
                  ? "You're all caught up"
                  : `${notifications.length} recent`}
              </div>
            </div>
            {notifications.length > 0 ? (
              <button type="button" className="btn btn--ghost btn--sm" onClick={onClear}>
                <Trash2 size={13} /> Clear
              </button>
            ) : null}
          </div>

          <div className="notifications-list" role="list">
            {notifications.length === 0 ? (
              <div className="notifications-empty">
                <Bell size={18} />
                <span>
                  No notifications yet. Downloads and launch updates will appear here.
                </span>
              </div>
            ) : (
              notifications.map((notification) => (
                <div
                  key={notification.id}
                  className="notification-item"
                  data-tone={notification.tone}
                  role="listitem"
                >
                  <span className="notification-icon" aria-hidden="true">
                    {notification.tone === "error" ? (
                      <AlertTriangle size={13} />
                    ) : (
                      <Check size={13} />
                    )}
                  </span>
                  <div className="min-w-0 flex-1">
                    <div className="notification-message">{notification.message}</div>
                    <div className="notification-time mono">{formatTime(notification.createdAt)}</div>
                  </div>
                </div>
              ))
            )}
          </div>

          <div className="notifications-foot">
            <button
              type="button"
              className="btn btn--ghost btn--sm"
              onClick={() => {
                setOpen(false);
                onOpenConsole();
              }}
            >
              <ArrowUpRight size={13} /> Console &amp; Crash Doctor
            </button>
          </div>
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  );
}
