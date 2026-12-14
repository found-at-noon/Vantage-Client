import { ChevronDown, Play } from "lucide-react";

interface Props {
  mcVersion: string;
  launching: boolean;
  progress: number;
  phase: string | null;
  disabled?: boolean;
  onLaunch: () => void;
  onChoose: () => void;
}

export function LaunchButton({
  mcVersion,
  launching,
  progress,
  phase,
  disabled,
  onLaunch,
  onChoose,
}: Props) {
  return (
    <div className="launch" data-launching={launching}>
      <button
        type="button"
        className="launch-main"
        onClick={onLaunch}
        disabled={disabled || launching}
        aria-label={launching ? `Launching Minecraft ${mcVersion}` : `Launch Minecraft ${mcVersion}`}
      >
        <span className="fill" style={{ width: `${launching ? progress : 0}%` }} />
        <span className="launch-label flex items-center gap-2">
          <Play size={14} fill="currentColor" strokeWidth={0} />
          {launching ? (
            <span className="num">
              {phase ?? "Starting"} · {progress}%
            </span>
          ) : (
            <span>Launch {mcVersion}</span>
          )}
        </span>
        {!launching ? <span className="launch-hint">Enter</span> : null}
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
