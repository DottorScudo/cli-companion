import { useCallback, useState } from "react";
import type { DragEvent } from "react";
import KindBadge from "./KindBadge";
import { useCommand } from "./useDetailCommand";
import type { BoardView, Task } from "../../lib/board";
import { api } from "../../lib/tauri";
import { firstReadyLabel, queueNote } from "../../lib/taskQueue";
import type { QueueRow } from "../../lib/taskQueue";
import { reorderTarget } from "../../lib/taskViews";
import { cn } from "../../lib/utils";

interface Props {
  workspaceId: string;
  /** Le righe da mostrare (con un filtro attivo, solo alcune); la posizione è sempre quella nella coda intera. */
  rows: QueueRow[];
  /** Tutta la coda nell'ordine di partenza: serve al riordino. */
  queueIds: string[];
  selectedId: string | null;
  onSelect: (taskId: string) => void;
  onBoard: (board: BoardView) => void;
  freeWorker: boolean;
  paused: boolean;
  outsideSchedule: boolean;
  onNewTask: () => void;
}

interface Hover {
  id: string;
  after: boolean;
}

/** "Dopo": i task in coda numerati, il primo pronto in evidenza, i bloccati attenuati; si riordinano trascinando. */
export default function QueueNext({
  workspaceId,
  rows,
  queueIds,
  selectedId,
  onSelect,
  onBoard,
  freeWorker,
  paused,
  outsideSchedule,
  onNewTask,
}: Props) {
  const { run, error, clearError } = useCommand(onBoard);
  const [dragId, setDragId] = useState<string | null>(null);
  const [hover, setHover] = useState<Hover | null>(null);

  const endDrag = useCallback(() => {
    setDragId(null);
    setHover(null);
  }, []);

  const onDragStart = (e: DragEvent<HTMLButtonElement>, task: Task) => {
    e.dataTransfer.setData("text/plain", task.id);
    e.dataTransfer.effectAllowed = "move";
    clearError();
    setDragId(task.id);
  };

  const onRowDragOver = (e: DragEvent<HTMLButtonElement>, task: Task) => {
    if (dragId === null || !task.can_reorder) return;
    e.preventDefault();
    e.stopPropagation();
    e.dataTransfer.dropEffect = "move";
    if (task.id === dragId) {
      setHover(null);
      return;
    }
    const r = e.currentTarget.getBoundingClientRect();
    const after = e.clientY > r.top + r.height / 2;
    setHover((prev) => (prev && prev.id === task.id && prev.after === after ? prev : { id: task.id, after }));
  };

  const onDrop = (e: DragEvent<HTMLElement>) => {
    e.preventDefault();
    const id = dragId;
    const h = hover;
    endDrag();
    if (id === null) return;
    const target = reorderTarget(queueIds, id, h?.id ?? null, h?.after ?? true);
    if (target) void run(() => api.taskMove(workspaceId, id, target.beforeId));
  };

  if (queueIds.length === 0) {
    return (
      <div className="flex items-center gap-2 text-[13px] text-faint">
        Coda vuota.
        <button
          type="button"
          onClick={onNewTask}
          className="h-7 rounded-md border border-border-strong px-2.5 text-xs text-foreground hover:bg-surface-2 focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
        >
          Nuovo task
        </button>
      </div>
    );
  }

  const pill = firstReadyLabel({ paused, freeWorker, outsideSchedule });
  return (
    <div
      onDragOver={(e) => {
        if (dragId === null) return;
        e.preventDefault();
        e.dataTransfer.dropEffect = "move";
        if (hover) setHover(null);
      }}
      onDrop={onDrop}
      className="flex flex-col gap-0.5"
    >
      {error && (
        <p role="alert" className="px-2.5 pb-1 text-xs text-destructive">
          {error}
        </p>
      )}
      {rows.length === 0 && <p className="px-2.5 text-[13px] text-faint">Nessun task in coda con questi filtri.</p>}
      {rows.map(({ task, position, first, hold }) => {
        const draggable = task.can_reorder;
        const edge = hover?.id === task.id ? (hover.after ? "after" : "before") : null;
        return (
          <button
            key={task.id}
            type="button"
            draggable={draggable}
            aria-pressed={task.id === selectedId}
            onClick={() => onSelect(task.id)}
            onDragStart={draggable ? (e) => onDragStart(e, task) : undefined}
            onDragEnd={draggable ? endDrag : undefined}
            onDragOver={(e) => onRowDragOver(e, task)}
            className={cn(
              "grid w-full grid-cols-[22px_minmax(0,1fr)_auto] items-center gap-2.5 rounded-[7px] border border-transparent px-2.5 py-[9px] text-left transition-colors hover:bg-surface focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring",
              first && "border-border bg-surface",
              hold && "opacity-60",
              task.id === selectedId && "bg-surface-2",
              draggable && "cursor-grab active:cursor-grabbing",
              dragId === task.id && "opacity-40",
              edge === "before" && "shadow-[0_-3px_0_0_var(--primary)]",
              edge === "after" && "shadow-[0_3px_0_0_var(--primary)]",
            )}
          >
            <span className="text-right font-mono text-xs font-medium text-faint">{position}</span>
            <span className="min-w-0">
              <b className="block truncate text-[13px] font-medium">{task.title}</b>
              <small className="flex items-center gap-1.5 text-[11.5px] text-faint">
                <KindBadge task={task} className="text-[10.5px]" />
                {task.model && <span className="truncate">{task.model}</span>}
                {hold && (
                  <span className="truncate">
                    {task.model ? "· " : ""}
                    {hold}
                  </span>
                )}
              </small>
            </span>
            <span className="flex items-center gap-1.5">
              {first && (
                <span
                  className={cn(
                    "rounded-full border px-2 py-px text-[11px]",
                    pill.starting
                      ? "border-status-running/50 text-status-running"
                      : "border-border-strong text-text-secondary",
                  )}
                >
                  {pill.text}
                </span>
              )}
            </span>
          </button>
        );
      })}
      <p className="px-2.5 pt-2 text-xs text-faint">{queueNote(freeWorker, paused)}</p>
    </div>
  );
}
