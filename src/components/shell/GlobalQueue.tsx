import { useCallback, useState } from "react";
import type { DragEvent } from "react";
import { ArrowUpToLine, GripVertical, Pause } from "lucide-react";
import { openManager } from "../../app/actions/view";
import { storeBoard } from "../../app/boards";
import { ACTION_LABELS } from "../../lib/board";
import type { BoardView } from "../../lib/board";
import { entryKey, globalHoldLabel, globalMoveBefore, isFirstQueued } from "../../lib/globalQueue";
import type { GlobalQueueEntry, TaskRef } from "../../lib/globalQueue";
import { QUEUE_SHIFT_SHORTCUTS } from "../../lib/globalQueueKeys";
import { canDo } from "../../lib/taskActions";
import { api } from "../../lib/tauri";
import type { Workspace } from "../../lib/tauri";
import { cn } from "../../lib/utils";
import { useGlobalQueueShift } from "./useGlobalQueueShift";

interface Props {
  /** Task in coda e in stand-by di tutti i workspace, nell'ordine della coda globale. */
  entries: GlobalQueueEntry<Workspace>[];
  /** Task in corso in tutti i workspace. */
  running: number;
  /** Limite globale dei task in corso. */
  limit: number;
}

const TITLE = "mb-2.5 text-[11px] font-medium uppercase tracking-[0.07em] text-faint";

const QUICK =
  "flex h-7 items-center gap-1 rounded-md border border-border-strong bg-base px-2 text-xs text-text-secondary opacity-0 transition-opacity hover:bg-surface-2 hover:text-foreground focus-visible:opacity-100 focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring group-hover:opacity-100";

/**
 * Coda globale nella Home (modalità della coda Globale): i task in coda e in stand-by di tutti i workspace, in
 * un'unica lista numerata nell'ordine in cui partono. Si riordina trascinando, con "In cima" o, col fuoco su
 * una riga, con Alt+↑/↓ (annunciato a chi usa uno screen reader). Gli stand-by si vedono al loro posto ma non
 * si spostano e non partono finché non si rilasciano. Un clic apre il task nel suo workspace.
 */
export default function GlobalQueue({ entries, running, limit }: Props) {
  const [error, setError] = useState<string | null>(null);
  const [dragKey, setDragKey] = useState<string | null>(null);
  const [slot, setSlot] = useState<number | null>(null);

  /** Esegue un comando: la board va allo store, l'errore resta in linea; `false` se è fallito. */
  const run = useCallback(async (command: () => Promise<BoardView>) => {
    setError(null);
    try {
      storeBoard(await command());
      return true;
    } catch (e) {
      setError(String(e));
      return false;
    }
  }, []);

  const move = useCallback(
    (task: TaskRef, before: TaskRef | null) => run(() => api.queueMove(task.workspaceId, task.taskId, before)),
    [run],
  );
  const { onKeyDown, announcement } = useGlobalQueueShift(entries, move);

  const reset = () => {
    setDragKey(null);
    setSlot(null);
  };

  // Lo slot conta solo se sposta davvero il task.
  const indicator =
    dragKey !== null && slot !== null && globalMoveBefore(entries, dragKey, slot) !== undefined ? slot : null;

  const onDragOver = (e: DragEvent<HTMLElement>, index: number) => {
    if (dragKey === null) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = "move";
    const r = e.currentTarget.getBoundingClientRect();
    const next = e.clientY > r.top + r.height / 2 ? index + 1 : index;
    if (next !== slot) setSlot(next);
  };

  const onDrop = (e: DragEvent<HTMLElement>) => {
    e.preventDefault();
    const dragged = entries.find((x) => entryKey(x) === dragKey);
    if (dragged && dragKey !== null && slot !== null) {
      const before = globalMoveBefore(entries, dragKey, slot);
      if (before !== undefined) void move({ workspaceId: dragged.workspace.id, taskId: dragged.task.id }, before);
    }
    reset();
  };

  const queued = entries.filter((e) => e.task.status === "queued").length;
  return (
    <section aria-label="Coda globale">
      <h2 className={TITLE}>
        Coda globale · {running}/{limit} in corso · {queued} in coda
      </h2>
      {error && (
        <p role="alert" className="mb-1.5 break-words text-xs text-destructive">
          {error}
        </p>
      )}
      {entries.length === 0 ? (
        <p className="text-[13px] text-faint">Nessun task in coda in nessun workspace.</p>
      ) : (
        <ul
          className="flex flex-col gap-0.5 rounded-[10px] border bg-base p-1.5"
          onDragLeave={(e) => {
            // Fuori dalla lista: nessuna linea (fra due righe relatedTarget è ancora dentro).
            if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setSlot(null);
          }}
        >
          {entries.map((entry, i) => {
            const key = entryKey(entry);
            const { task, workspace } = entry;
            const standby = task.status === "standby";
            const draggable = task.status === "queued";
            const hold = globalHoldLabel(entry);
            const toTop = canDo(task, "to_top") && !isFirstQueued(entries, entry);
            return (
              <li
                key={key}
                draggable={draggable}
                onKeyDown={draggable ? (e) => onKeyDown(e, key) : undefined}
                onDragStart={(e) => {
                  e.dataTransfer.effectAllowed = "move";
                  e.dataTransfer.setData("text/plain", key);
                  setDragKey(key);
                }}
                onDragEnd={reset}
                onDragOver={(e) => onDragOver(e, i)}
                onDrop={onDrop}
                className={cn(
                  "group grid grid-cols-[14px_22px_minmax(0,1fr)_auto] items-center gap-2 rounded-[7px] px-1.5 py-[7px] transition-colors hover:bg-surface",
                  draggable && "cursor-grab active:cursor-grabbing",
                  dragKey === key && "opacity-40",
                  indicator === i && "shadow-[0_-3px_0_0_var(--primary)]",
                  indicator === entries.length && i === entries.length - 1 && "shadow-[0_3px_0_0_var(--primary)]",
                )}
              >
                {draggable ? (
                  <GripVertical className="h-3.5 w-3.5 text-faint" aria-hidden="true" />
                ) : (
                  <Pause className="h-3 w-3 text-faint" aria-label="Stand-by" />
                )}
                <span className="text-right font-mono text-xs font-medium text-faint">{i + 1}</span>
                <button
                  type="button"
                  onClick={() => openManager(workspace.id, { taskId: task.id })}
                  aria-keyshortcuts={draggable ? QUEUE_SHIFT_SHORTCUTS : undefined}
                  title={[task.title, workspace.name, hold].filter(Boolean).join("\n")}
                  className="min-w-0 rounded text-left focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
                >
                  <b className={cn("block truncate text-[13px] font-medium", standby && "text-text-secondary")}>
                    #{task.id} {task.title}
                  </b>
                  <small className="block truncate text-[11.5px] text-faint">
                    {[workspace.name, hold].filter(Boolean).join(" · ")}
                  </small>
                </button>
                {toTop ? (
                  <button
                    type="button"
                    aria-label={`${ACTION_LABELS.to_top}: ${task.title}`}
                    title={ACTION_LABELS.to_top}
                    onClick={(e) => {
                      // Arrivato primo il pulsante sparisce: il fuoco passa al titolo della riga.
                      const title = e.currentTarget.parentElement?.querySelector("button");
                      void run(() => api.taskAction(workspace.id, task.id, "to_top")).then(
                        (ok) => ok && title?.focus(),
                      );
                    }}
                    className={QUICK}
                  >
                    <ArrowUpToLine className="h-3 w-3" aria-hidden="true" />
                    In cima
                  </button>
                ) : (
                  <span />
                )}
              </li>
            );
          })}
        </ul>
      )}
      <p className="mt-1.5 text-xs text-faint">
        {queued > 1
          ? "Partono in quest'ordine, fino al limite e saltando i workspace fermi. Trascina o usa Alt+↑/↓ per cambiarlo."
          : "Partono in quest'ordine, fino al limite e saltando i workspace fermi."}
      </p>
      {/* Sempre montata: uno screen reader annuncia solo le modifiche di una regione già presente. */}
      <span role="status" aria-live="polite" className="sr-only">
        {announcement}
      </span>
    </section>
  );
}
