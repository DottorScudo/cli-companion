import { ExternalLink, Play } from "lucide-react";
import { ACTION_LABELS, queueHoldLabel } from "../../lib/board";
import type { Task, TaskAction } from "../../lib/board";
import { canDo } from "../../lib/taskActions";
import { STANDBY_SUBTITLE } from "../../lib/taskViews";
import { isReview } from "../../lib/review";
import { isPlan } from "../../lib/plan";
import type { AgentBot } from "../../bindings/AgentBot";
import { ReviewBadge } from "./ReviewBadges";
import { PlanBadge } from "./PlanBadge";
import BotBadge from "./BotBadge";

interface PanelStandbyProps {
  /** Task in stand-by, nell'ordine della board. */
  tasks: Task[];
  /** Tutti i task della board (per i titoli di "attende X"). */
  allTasks: Task[];
  bots: readonly AgentBot[];
  onOpen: (taskId: string) => void;
  /** Esegue un'azione del task (`task_action`): qui "Rilascia". */
  onAction: (taskId: string, action: TaskAction) => void;
}

const QUICK_BUTTON =
  "flex h-6 w-6 items-center justify-center rounded text-text-secondary hover:bg-border hover:text-foreground focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring";

/**
 * Task in stand-by: non partono finché l'utente non li rilascia. Ogni riga ha
 * il motivo dell'attesa e "Rilascia", che li rimette in fondo alla coda.
 */
export default function PanelStandby({ tasks, allTasks, bots, onOpen, onAction }: PanelStandbyProps) {
  return (
    <ul className="flex min-w-0 flex-col">
      {tasks.map((t) => {
        const sub = queueHoldLabel(t, allTasks) ?? STANDBY_SUBTITLE;
        return (
          <li
            key={t.id}
            className="group relative flex min-w-0 items-center gap-2.5 rounded-md px-1.5 py-[7px] transition-colors hover:bg-surface-2"
          >
            <span className="h-1.5 w-1.5 flex-shrink-0 rounded-full bg-status-standby" aria-hidden="true" />
            <button
              type="button"
              onClick={() => onOpen(t.id)}
              title={`${t.title}\n${sub}`}
              className="flex min-w-0 flex-1 flex-col gap-0.5 rounded text-left focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
            >
              <span className="flex min-w-0 items-center gap-1.5">
                <span className="truncate text-[13px] text-text-secondary">{t.title}</span>
                {isReview(t) && <ReviewBadge className="text-[10px]" />}
                {isPlan(t) && <PlanBadge className="text-[10px]" />}
                <BotBadge bots={bots} id={t.bot} className="text-[10px]" />
              </span>
              <span className="truncate text-[11px] text-muted-foreground">{sub}</span>
            </button>
            <div className="flex flex-shrink-0 items-center gap-0.5">
              {canDo(t, "release") && (
                <button
                  type="button"
                  title="Torna in coda, in fondo"
                  aria-label={`${ACTION_LABELS.release}: ${t.title}`}
                  onClick={() => onAction(t.id, "release")}
                  className="flex h-6 items-center gap-1 rounded-md border border-status-standby/50 px-2 text-[11px] text-status-standby transition-colors hover:bg-status-standby/10 focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
                >
                  <Play className="h-3 w-3" aria-hidden="true" />
                  {ACTION_LABELS.release}
                </button>
              )}
              <button
                type="button"
                title="Apri"
                aria-label={`Apri ${t.title}`}
                onClick={() => onOpen(t.id)}
                className={QUICK_BUTTON}
              >
                <ExternalLink className="h-3 w-3" aria-hidden="true" />
              </button>
            </div>
          </li>
        );
      })}
    </ul>
  );
}
