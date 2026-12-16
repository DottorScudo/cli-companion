import { useCallback, useState } from "react";
import type { DragEvent } from "react";
import { GripVertical } from "lucide-react";
import { canDo } from "../../lib/taskActions";
import { dropSlot } from "../../lib/taskPanel";
import { entryKey, globalMoveBefore, isFirstQueued } from "../../lib/globalQueue";
import type { GlobalQueueEntry, TaskRef } from "../../lib/globalQueue";
import type { Workspace } from "../../lib/tauri";
import { cn } from "@/lib/utils";
import GlobalQueueRow from "./GlobalQueueRow";
import { useGlobalQueueShift } from "./useGlobalQueueShift";

interface GlobalQueueProps {
  /** Task in coda e in stand-by di tutti i progetti, nell'ordine della coda globale. */
  entries: GlobalQueueEntry<Workspace>[];
  /** Apre il task nel suo workspace. */
  onOpen: (ref: TaskRef) => void;
  /** Sposta il task prima di `before` (null = in fondo); false = il comando è fallito. */
  onMove: (task: TaskRef, before: TaskRef | null) => Promise<boolean>;
  /** "In cima" alla coda globale. */
  onToTop: (task: TaskRef) => void;
}

const DRAG_TYPE = "text/plain";

/**
 * Coda globale numerata, riordinabile con il drag & drop HTML5 come la coda di un progetto (`PanelQueue`) o, col
 * focus su una riga, con Alt+↑/↓: si spostano solo i task in coda; quelli in stand-by restano al loro posto finché
 * non si rilasciano.
 */
export default function GlobalQueue({ entries, onOpen, onMove, onToTop }: GlobalQueueProps) {
  const [dragKey, setDragKey] = useState<string | null>(null);
  const [slot, setSlot] = useState<number | null>(null);
  const { onKeyDown, announcement } = useGlobalQueueShift(entries, onMove);

  const reset = useCallback(() => {
    setDragKey(null);
    setSlot(null);
  }, []);

  // Lo slot è valido solo se produce davvero uno spostamento.
  const indicator =
    dragKey !== null && slot !== null && globalMoveBefore(entries, dragKey, slot) !== undefined ? slot : null;

  const onDragOver = (e: DragEvent<HTMLDivElement>, index: number) => {
    if (dragKey === null) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = "move";
    const rect = e.currentTarget.getBoundingClientRect();
    const next = dropSlot(index, e.clientY > rect.top + rect.height / 2);
    if (next !== slot) setSlot(next);
  };

  const onDrop = (e: DragEvent<HTMLDivElement>) => {
    e.preventDefault();
    const dragged = entries.find((x) => entryKey(x) === dragKey);
    if (dragged && dragKey !== null && slot !== null) {
      const before = globalMoveBefore(entries, dragKey, slot);
      if (before !== undefined) void onMove({ workspaceId: dragged.workspace.id, taskId: dragged.task.id }, before);
    }
    reset();
  };

  const line = (edge: "top" | "bottom") => (
    <div
      aria-hidden="true"
      className={cn(
        "pointer-events-none absolute inset-x-0 h-0.5 rounded bg-primary",
        edge === "top" ? "-top-px" : "-bottom-px",
      )}
    />
  );

  return (
    <>
      <ul
        className="flex min-w-0 flex-col"
        onDragLeave={(e) => {
          // Fuori dalla lista: nessuna linea (tra due righe relatedTarget è ancora dentro).
          if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setSlot(null);
        }}
      >
        {entries.map((entry, i) => {
          const key = entryKey(entry);
          const ref = { workspaceId: entry.workspace.id, taskId: entry.task.id };
          const draggable = entry.task.status === "queued";
          return (
            <li key={key} className="relative min-w-0">
              {indicator === i && line("top")}
              <div
                draggable={draggable}
                onKeyDown={draggable ? (e) => onKeyDown(e, key) : undefined}
                onDragStart={(e) => {
                  e.dataTransfer.effectAllowed = "move";
                  e.dataTransfer.setData(DRAG_TYPE, key);
                  setDragKey(key);
                }}
                onDragEnd={reset}
                onDragOver={(e) => onDragOver(e, i)}
                onDrop={onDrop}
                className={cn(
                  "group relative flex min-w-0 items-center gap-2.5 rounded-md px-1.5 py-[7px] transition-colors hover:bg-surface-2",
                  dragKey === key && "opacity-40",
                )}
              >
                <GripVertical
                  className={cn("h-3 w-3 flex-shrink-0 text-faint", draggable ? "cursor-grab" : "invisible")}
                  aria-hidden="true"
                />
                <GlobalQueueRow
                  entry={entry}
                  index={i}
                  canMoveToTop={canDo(entry.task, "to_top") && !isFirstQueued(entries, entry)}
                  onOpen={() => onOpen(ref)}
                  onToTop={() => onToTop(ref)}
                />
              </div>
              {indicator === entries.length && i === entries.length - 1 && line("bottom")}
            </li>
          );
        })}
      </ul>
      {/* Sempre montata: uno screen reader annuncia solo le modifiche di una regione già presente. */}
      <span role="status" aria-live="polite" className="sr-only">
        {announcement}
      </span>
    </>
  );
}
