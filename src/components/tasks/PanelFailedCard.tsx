import { useState } from "react";
import { Loader2, Pause, XCircle } from "lucide-react";
import { ACTION_LABELS } from "../../lib/board";
import type { Task } from "../../lib/board";
import { canDo } from "../../lib/taskActions";

interface PanelFailedCardProps {
  task: Task;
  /** Motivo del fallimento su una riga ("" se non noto). */
  reason: string;
  /** Titoli dei task in coda che questo fallimento blocca. */
  blocking: string[];
  /** Riprova: rimette il task in coda (con `standby`, in stand-by). Rigetta con l'errore del comando. */
  onRetry: (taskId: string, standby?: boolean) => Promise<void>;
  /** Apre il dettaglio del task nel Tasks Manager. */
  onOpen: (taskId: string) => void;
}

const BUTTON =
  "flex h-[26px] flex-shrink-0 items-center gap-1 rounded-md border border-border-strong px-2.5 text-xs transition-colors hover:bg-surface-2 focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring disabled:pointer-events-none disabled:opacity-50";

/** Card di un task fallito: motivo su una riga, task bloccati, "Riprova" e "Riprova in stand-by". */
export default function PanelFailedCard({ task, reason, blocking, onRetry, onOpen }: PanelFailedCardProps) {
  const [retrying, setRetrying] = useState<"queue" | "standby" | null>(null);
  const retry = async (standby: boolean) => {
    setRetrying(standby ? "standby" : "queue");
    try {
      await onRetry(task.id, standby);
    } finally {
      setRetrying(null);
    }
  };
  return (
    <div className="flex min-w-0 items-start gap-2.5 rounded-lg border border-destructive/35 px-2.5 py-[9px]">
      <XCircle className="mt-px h-[15px] w-[15px] flex-shrink-0 text-destructive" aria-hidden="true" />
      <button
        type="button"
        onClick={() => onOpen(task.id)}
        title={reason ? `${task.title}\n${reason}` : task.title}
        className="flex min-w-0 flex-1 flex-col gap-[3px] rounded text-left focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
      >
        <span className="line-clamp-2 break-words text-[13px] font-medium">{task.title}</span>
        {reason && <span className="truncate text-[11px] text-muted-foreground">{reason}</span>}
        {blocking.length > 0 && (
          <span className="truncate text-[11px] text-muted-foreground">Blocca: {blocking.join(", ")}</span>
        )}
      </button>
      <div className="flex flex-shrink-0 items-center gap-1">
        <button type="button" disabled={retrying !== null} onClick={() => void retry(false)} className={BUTTON}>
          {retrying === "queue" && (
            <Loader2 className="h-3 w-3 animate-spin motion-reduce:animate-none" aria-hidden="true" />
          )}
          {ACTION_LABELS.retry}
        </button>
        {canDo(task, "retry_standby") && (
          <button
            type="button"
            disabled={retrying !== null}
            title={`${ACTION_LABELS.retry_standby}: torna da fare ma non parte finché non lo rilasci`}
            aria-label={`${ACTION_LABELS.retry_standby}: ${task.title}`}
            onClick={() => void retry(true)}
            className={`${BUTTON} px-1.5 text-status-standby`}
          >
            {retrying === "standby" ? (
              <Loader2 className="h-3 w-3 animate-spin motion-reduce:animate-none" aria-hidden="true" />
            ) : (
              <Pause className="h-3 w-3" aria-hidden="true" />
            )}
          </button>
        )}
      </div>
    </div>
  );
}
