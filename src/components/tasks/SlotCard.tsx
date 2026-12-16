import { memo } from "react";
import { Inbox } from "lucide-react";
import AgentBadge from "./AgentBadge";
import KindBadge from "./KindBadge";
import PhaseBars from "./PhaseBars";
import { formatTaskDuration } from "../../lib/board";
import type { Task } from "../../lib/board";
import { agentBadge } from "../../lib/taskAgent";
import type { TaskAgents } from "../../lib/taskAgent";
import { activityLine, phaseSteps, waitsForUser } from "../../lib/taskQueue";
import { cn } from "../../lib/utils";

interface Props {
  /** Posizione dello slot da 0 ("Worker 1"). */
  index: number;
  /** Il task che lo occupa; `null` = slot libero (tratteggiato). */
  task: Task | null;
  paused: boolean;
  agents: TaskAgents;
  now: number;
  selected: boolean;
  onSelect: (taskId: string) => void;
}

const HEAD = "flex items-center gap-2 text-[11px] font-medium uppercase tracking-[0.07em] text-faint";

/** Scheda di un worker nella Coda: task, agente e branch, fasi, cosa fa adesso, "Aspetta te" se serve l'utente. */
function SlotCard({ index, task, paused, agents, now, selected, onSelect }: Props) {
  if (!task) {
    return (
      <div className="flex min-h-[150px] flex-col justify-center gap-2 rounded-[10px] border border-dashed px-[13px] py-3 text-[13px] text-faint">
        <span className={HEAD}>Worker {index + 1}</span>
        <span>{paused ? "Coda in pausa" : "Libero"}</span>
        <small className="text-xs">
          {paused ? "Riprendi la coda per avviare il prossimo task." : "Prende il prossimo task pronto."}
        </small>
      </div>
    );
  }
  const waiting = waitsForUser(task);
  const steps = phaseSteps(task);
  const branch = task.worktree?.branch;
  const stoppedIn = steps.find((s) => s.state === "current")?.label;
  return (
    <button
      type="button"
      aria-pressed={selected}
      onClick={() => onSelect(task.id)}
      className={cn(
        "flex w-full flex-col gap-[9px] rounded-[10px] border bg-surface px-[13px] py-3 text-left transition-colors hover:border-border-strong focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring",
        waiting && "border-status-attention/45",
        selected && "ring-1 ring-primary",
      )}
    >
      <span className={HEAD}>
        <span
          className={cn("h-2 w-2 flex-shrink-0 rounded-full", waiting ? "bg-status-attention" : "bg-status-running")}
          aria-hidden="true"
        />
        Worker {index + 1}
        {waiting && (
          <span className="rounded-full border border-status-attention/50 px-2 py-px text-[11px] font-normal normal-case tracking-normal text-status-attention">
            Aspetta te
          </span>
        )}
        <span className="ml-auto font-mono text-[11.5px] font-normal normal-case tracking-normal">
          {formatTaskDuration(task, now)}
        </span>
      </span>
      <b className="line-clamp-2 break-words text-[13.5px] font-medium leading-snug">{task.title}</b>
      <span className="flex min-w-0 flex-wrap items-center gap-x-1.5 gap-y-1 text-xs text-muted-foreground">
        <KindBadge task={task} className="text-[11px]" />
        <AgentBadge name={agentBadge(agents, task.agent)} className="text-[11px]" />
        {task.model && <span className="truncate">{task.model}</span>}
        {branch && <span className="min-w-0 max-w-full truncate font-mono text-[11px]">{branch}</span>}
      </span>
      <PhaseBars steps={steps} waiting={waiting} />
      <span
        className={cn(
          "flex min-w-0 items-center gap-1.5 text-xs",
          waiting ? "text-status-attention" : "font-mono text-[11.5px] text-text-secondary",
        )}
      >
        {waiting ? (
          <Inbox className="h-3.5 w-3.5 flex-shrink-0" aria-hidden="true" />
        ) : (
          <span className="flex-shrink-0 text-status-running" aria-hidden="true">
            ▸
          </span>
        )}
        <span className="truncate">
          {waiting && stoppedIn ? `Fermo in ${stoppedIn} · ` : ""}
          {activityLine(task)}
        </span>
      </span>
    </button>
  );
}

export default memo(SlotCard);
