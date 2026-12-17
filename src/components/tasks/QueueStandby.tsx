import { Loader2, Pause, Play } from "lucide-react";
import KindBadge from "./KindBadge";
import { useCommand } from "./useDetailCommand";
import { ACTION_LABELS } from "../../lib/board";
import type { BoardView } from "../../lib/board";
import { canDo } from "../../lib/taskActions";
import { STANDBY_HINT } from "../../lib/taskQueue";
import type { StandbyRow } from "../../lib/taskQueue";
import { api } from "../../lib/tauri";
import { cn } from "../../lib/utils";

interface Props {
  workspaceId: string;
  /** Le righe da mostrare (con un filtro attivo, solo alcune). */
  rows: StandbyRow[];
  /** Task in stand-by in tutto, anche quelli nascosti dal filtro. */
  total: number;
  selectedId: string | null;
  onSelect: (taskId: string) => void;
  onBoard: (board: BoardView) => void;
}

const TITLE = "m-0 mb-2.5 text-[11px] font-medium uppercase tracking-[0.08em] text-faint";

/**
 * "In stand-by": i task trattenuti dall'utente, fuori dalla coda numerata (non si riordinano e non partono).
 * "Rilascia" li rimette in coda, in fondo. Niente se non ce n'è.
 */
export default function QueueStandby({ workspaceId, rows, total, selectedId, onSelect, onBoard }: Props) {
  const { run, busy, error } = useCommand(onBoard);
  if (total === 0) return null;
  return (
    <section aria-label="In stand-by" className="min-w-0">
      <h2 className={TITLE}>In stand-by · {total}</h2>
      {error && (
        <p role="alert" className="px-2.5 pb-1 text-xs text-destructive">
          {error}
        </p>
      )}
      {rows.length === 0 && <p className="px-2.5 text-[13px] text-faint">Nessun task in stand-by con questi filtri.</p>}
      <ul className="flex flex-col gap-0.5">
        {rows.map(({ task, hold }) => (
          <li key={task.id} className="flex items-center gap-1.5">
            <button
              type="button"
              aria-pressed={task.id === selectedId}
              onClick={() => onSelect(task.id)}
              className={cn(
                "grid min-w-0 flex-1 grid-cols-[22px_minmax(0,1fr)] items-center gap-2.5 rounded-[7px] px-2.5 py-[9px] text-left transition-colors hover:bg-surface focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring",
                task.id === selectedId && "bg-surface-2",
              )}
            >
              <Pause className="h-3 w-3 justify-self-end text-faint" aria-label="Stand-by" />
              <span className="min-w-0">
                <b className="block truncate text-[13px] font-medium text-text-secondary">{task.title}</b>
                <small className="flex items-center gap-1.5 text-[11.5px] text-faint">
                  <KindBadge task={task} className="text-[10.5px]" />
                  <span className="truncate">{hold ?? STANDBY_HINT}</span>
                </small>
              </span>
            </button>
            {canDo(task, "release") && (
              <button
                type="button"
                disabled={busy}
                title="Torna in coda, in fondo"
                aria-label={`${ACTION_LABELS.release}: ${task.title}`}
                onClick={() => void run(() => api.taskAction(workspaceId, task.id, "release"))}
                className="flex h-7 flex-shrink-0 items-center gap-1 rounded-md border border-border-strong px-2.5 text-xs text-foreground transition-colors hover:bg-surface-2 focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring disabled:pointer-events-none disabled:opacity-50"
              >
                {busy ? (
                  <Loader2 className="h-3 w-3 animate-spin motion-reduce:animate-none" aria-hidden="true" />
                ) : (
                  <Play className="h-3 w-3" aria-hidden="true" />
                )}
                {ACTION_LABELS.release}
              </button>
            )}
          </li>
        ))}
      </ul>
    </section>
  );
}
