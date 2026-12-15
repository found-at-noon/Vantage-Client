import { ChevronDown, Play } from "lucide-react";
import { formatPhase } from "../lib/labels";

interface Props {
  mcVersion: string;
  launching: boolean;
  running?: boolean;
  progress: number;
  phase: string | null;
  disabled?: boolean;
  onLaunch: () => void;
  onChoose: () => void;
}

export function LaunchButton({
  mcVersion,
  launching,
  running = false,
  progress,
  phase,
  disabled,
  onLaunch,
  onChoose,
}: Props) {
  return (
    <div
      className="launch-split"
      data-disabled={Boolean(disabled || launching || running)}
      data-running={running ? "true" : "false"}
    >
      <span className="launch-fill" style={{ width: `${launching ? progress : 0}%` }} />
      <button
        type="button"
        className="launch-main"
        onClick={onLaunch}
        disabled={disabled || launching || running}
        aria-label={
          running
            ? `Minecraft ${mcVersion} is running`
            : launching
              ? `Launching Minecraft ${mcVersion}`
              : `Launch Minecraft ${mcVersion}`
        }
      >
        <Play size={14} fill="currentColor" strokeWidth={0} />
        {running ? (
          <span>Running</span>
        ) : launching ? (
          <span className="num">
            {formatPhase(phase)} · {progress}%
          </span>
        ) : (
          <span>Launch {mcVersion}</span>
        )}
      </button>
      <button
        type="button"
        className="launch-chevron"
        aria-label="Choose another profile"
        onClick={onChoose}
        disabled={launching}
      >
        <ChevronDown size={15} />
      </button>
    </div>
  );
}
