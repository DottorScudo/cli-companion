import { progressLabel, progressPercent } from "../../lib/project";
import type { Progress } from "../../lib/project";
import { cn } from "../../lib/utils";

interface Props {
  progress: Progress;
  /** Cosa avanza, per i lettori di schermo ("Avanzamento di «Login»"). */
  label: string;
  className?: string;
}

/** Barra di avanzamento con "fatti/totali"; senza task c'è solo l'etichetta, perché non c'è niente da misurare. */
export default function ProgressBar({ progress, label, className }: Props) {
  const text = progressLabel(progress);
  if (progress.total === 0) return <span className={cn("text-[11px] text-muted-foreground", className)}>{text}</span>;
  return (
    <div className={cn("flex min-w-0 items-center gap-2", className)}>
      <div
        role="progressbar"
        aria-label={label}
        aria-valuemin={0}
        aria-valuemax={progress.total}
        aria-valuenow={progress.done}
        aria-valuetext={text}
        className="h-1.5 min-w-[3rem] flex-1 overflow-hidden rounded-full bg-surface-2"
      >
        <div className="h-full rounded-full bg-primary" style={{ width: `${progressPercent(progress)}%` }} />
      </div>
      <span className="flex-shrink-0 font-mono text-[11px] text-muted-foreground">{text}</span>
    </div>
  );
}
