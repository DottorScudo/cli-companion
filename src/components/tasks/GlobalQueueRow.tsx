import { useEffect, useRef } from "react";
import { ArrowUpToLine, ExternalLink } from "lucide-react";
import { ACTION_LABELS } from "../../lib/board";
import { globalHoldLabel } from "../../lib/globalQueue";
import { QUEUE_SHIFT_SHORTCUTS } from "../../lib/globalQueueKeys";
import type { GlobalQueueEntry } from "../../lib/globalQueue";
import type { Workspace } from "../../lib/tauri";
import { cn } from "@/lib/utils";
import EnvChip from "../EnvChip";

interface GlobalQueueRowProps {
  entry: GlobalQueueEntry<Workspace>;
  /** Posizione nella coda globale (da 0). */
  index: number;
  /** Mostra "In cima" (task in coda che non è già il primo). */
  canMoveToTop: boolean;
  onOpen: () => void;
  onToTop: () => void;
}

const QUICK_BUTTON =
  "flex h-6 w-6 items-center justify-center rounded text-text-secondary hover:bg-border hover:text-foreground focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring";

/**
 * Contenuto di una riga della coda globale (maniglia, drag e tastiera stanno in `GlobalQueue`): numero,
 * progetto, titolo con cosa aspetta e, al passaggio del mouse o col focus, le azioni rapide in cima / apri.
 */
export default function GlobalQueueRow({ entry, index, canMoveToTop, onOpen, onToTop }: GlobalQueueRowProps) {
  const { task, workspace } = entry;
  const hold = globalHoldLabel(entry);
  const standby = task.status === "standby";
  const openButton = useRef<HTMLButtonElement>(null);
  // "In cima" sparisce quando il task arriva primo: il focus passa ad "Apri" della stessa riga.
  const movingToTop = useRef(false);

  useEffect(() => {
    if (canMoveToTop || !movingToTop.current) return;
    movingToTop.current = false;
    if (document.activeElement === null || document.activeElement === document.body) openButton.current?.focus();
  }, [canMoveToTop]);

  return (
    <>
      <span className="w-4 flex-shrink-0 font-mono text-[11px] text-muted-foreground">{index + 1}</span>
      <button
        type="button"
        onClick={onOpen}
        aria-keyshortcuts={standby ? undefined : QUEUE_SHIFT_SHORTCUTS}
        title={[task.title, workspace.name, hold].filter(Boolean).join("\n")}
        className="flex min-w-0 flex-1 flex-col gap-0.5 rounded text-left focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
      >
        <span className={cn("truncate text-[13px]", standby ? "text-status-standby" : "text-text-secondary")}>
          {task.title}
        </span>
        <span className="flex min-w-0 items-center gap-1.5 text-[11px] text-muted-foreground">
          <EnvChip ws={workspace} />
          <span className="min-w-0 flex-shrink truncate">{workspace.name}</span>
          {hold && <span className="min-w-0 flex-1 truncate">· {hold}</span>}
        </span>
      </button>
      <div className="absolute inset-y-0 right-0 flex items-center gap-0.5 rounded-md bg-surface-2 px-1 opacity-0 transition-opacity focus-within:opacity-100 group-hover:opacity-100">
        {canMoveToTop && (
          <button
            type="button"
            title={ACTION_LABELS.to_top}
            aria-label={`${ACTION_LABELS.to_top}: ${task.title}`}
            onClick={() => {
              movingToTop.current = true;
              onToTop();
            }}
            className={QUICK_BUTTON}
          >
            <ArrowUpToLine className="h-3 w-3" aria-hidden="true" />
          </button>
        )}
        <button
          ref={openButton}
          type="button"
          title="Apri"
          aria-label={`Apri ${task.title} (${workspace.name})`}
          onClick={onOpen}
          className={QUICK_BUTTON}
        >
          <ExternalLink className="h-3 w-3" aria-hidden="true" />
        </button>
      </div>
    </>
  );
}
