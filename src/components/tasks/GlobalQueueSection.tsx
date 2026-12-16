import { useCallback, useState } from "react";
import { api } from "../../lib/tauri";
import type { BoardView } from "../../lib/board";
import type { GlobalQueueEntry, TaskRef } from "../../lib/globalQueue";
import type { Workspace } from "../../lib/tauri";
import GlobalQueue from "./GlobalQueue";
import PanelSection from "./PanelSection";

interface GlobalQueueSectionProps {
  /** Task in coda e in stand-by di tutti i progetti, nell'ordine della coda globale. */
  entries: GlobalQueueEntry<Workspace>[];
  /** Task in corso in tutti i progetti e limite globale. */
  running: number;
  limit: number;
  /** Board aggiornata da un comando (va allo store). */
  onBoard: (board: BoardView) => void;
  /** Apre il task nel suo workspace. */
  onOpenTask: (ref: TaskRef) => void;
}

/** Sezione "CODA GLOBALE" del pannello Task della vista Globale (modalità coda Globale). */
export default function GlobalQueueSection({ entries, running, limit, onBoard, onOpenTask }: GlobalQueueSectionProps) {
  const [error, setError] = useState<string | null>(null);

  /** Esegue un comando sulla board: la risposta va allo store, un errore resta in linea (e ritorna false). */
  const run = useCallback(
    async (command: () => Promise<BoardView>) => {
      setError(null);
      try {
        onBoard(await command());
        return true;
      } catch (e) {
        setError(String(e));
        return false;
      }
    },
    [onBoard],
  );

  const queued = entries.filter((e) => e.task.status === "queued").length;

  return (
    <PanelSection
      title="CODA GLOBALE"
      sectionKey="queue"
      count={`${running}/${limit} in corso`}
      hint={queued > 1 ? "trascina per riordinare" : undefined}
    >
      {error && (
        <p role="alert" className="break-words px-1.5 text-xs text-destructive">
          {error}
        </p>
      )}
      {entries.length === 0 ? (
        <p className="px-1.5 text-xs text-muted-foreground">Nessun task in coda.</p>
      ) : (
        <GlobalQueue
          entries={entries}
          onOpen={onOpenTask}
          onMove={(task, before) => run(() => api.queueMove(task.workspaceId, task.taskId, before))}
          onToTop={(task) => void run(() => api.taskAction(task.workspaceId, task.taskId, "to_top"))}
        />
      )}
    </PanelSection>
  );
}
