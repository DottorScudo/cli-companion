import type { PhaseStep } from "../../lib/taskQueue";
import { cn } from "../../lib/utils";

interface Props {
  steps: readonly PhaseStep[];
  /** Il worker aspetta l'utente: la fase in cui si è fermato diventa ambra. */
  waiting: boolean;
  /** Solo le barre, senza i nomi delle fasi (schede dell'overlay). */
  compact?: boolean;
  className?: string;
}

const BAR = {
  done: "bg-faint",
  todo: "bg-surface-2",
  current: "bg-status-running",
  waiting: "bg-status-attention",
} as const;

const LABEL = {
  done: "text-text-secondary",
  todo: "text-faint",
  current: "text-foreground",
  waiting: "text-status-attention",
} as const;

/**
 * Le fasi di un task in corso come barre: Prepara · Lavora · Verifica (solo con gli E2E) · Consegna. Le fatte sono
 * piene, quella attuale colorata (ambra se il worker aspetta l'utente), le altre spente.
 */
export default function PhaseBars({ steps, waiting, compact = false, className }: Props) {
  if (steps.length === 0) return null;
  return (
    <ol
      aria-label="Fasi del task"
      className={cn("m-0 grid list-none auto-cols-fr grid-flow-col gap-[3px] p-0", className)}
    >
      {steps.map((step) => {
        const tone = step.state === "current" && waiting ? "waiting" : step.state;
        return (
          <li
            key={step.phase}
            title={step.label}
            aria-current={step.state === "current" ? "step" : undefined}
            className="flex min-w-0 flex-col gap-1"
          >
            <span className={cn("h-[3px] rounded-sm", BAR[tone])} />
            {compact ? (
              <span className="sr-only">{step.label}</span>
            ) : (
              <span className={cn("truncate text-[10.5px]", LABEL[tone])}>{step.label}</span>
            )}
          </li>
        );
      })}
    </ol>
  );
}
