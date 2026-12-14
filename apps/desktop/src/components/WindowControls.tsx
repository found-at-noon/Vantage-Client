import { getCurrentWindow } from "@tauri-apps/api/window";
import { Minus, Square, X } from "lucide-react";
import { IS_TAURI } from "../lib/ipc";

async function invokeWindow(action: "minimize" | "maximize" | "close"): Promise<void> {
  if (!IS_TAURI) return;
  const win = getCurrentWindow();
  if (action === "minimize") await win.minimize();
  if (action === "maximize") await win.toggleMaximize();
  if (action === "close") await win.close();
}

export function WindowControls() {
  return (
    <div className="window-controls">
      <button
        type="button"
        className="win-btn"
        aria-label="Minimize"
        onClick={() => void invokeWindow("minimize")}
      >
        <Minus size={14} />
      </button>
      <button
        type="button"
        className="win-btn"
        aria-label="Maximize"
        onClick={() => void invokeWindow("maximize")}
      >
        <Square size={11} />
      </button>
      <button
        type="button"
        className="win-btn win-btn--close"
        aria-label="Close Vantage Client"
        onClick={() => void invokeWindow("close")}
      >
        <X size={14} />
      </button>
    </div>
  );
}
