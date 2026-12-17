import { Minus, Plus } from "lucide-react";
import { api } from "../../lib/tauri";
import type { Workspace } from "../../lib/tauri";
import { storeBoard } from "../../app/boards";
import { trackSave, workspaceSaveKey } from "../../app/actions/settingsSave";
import { SERIAL_WORKERS_TEXT, clampToBounds, effectiveDelivery, isParallel } from "../../lib/board";
import { useStore } from "../../hooks/useStore";
import { boardsStore } from "../../stores/boards";
import { SettingRow } from "./shared";

const stepClass =
  "flex h-7 w-7 items-center justify-center rounded text-text-secondary hover:bg-surface-2 hover:text-foreground focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring disabled:pointer-events-none disabled:opacity-40";

/**
 * Automazione › Worker in parallelo: quanti task girano insieme. Il numero vale solo con un worktree per task
 * (Consegna); altrimenti lavora un solo worker per repository.
 */
export default function WorkerCountRow({ workspace }: { workspace: Workspace }) {
  const board = useStore(boardsStore, (s) => s.boards[workspace.id]);
  const parallel = isParallel(effectiveDelivery(workspace));
  const limits = board?.limits.max_parallel;

  // Il passo si somma al numero nello store quando tocca a questo salvataggio: due click ravvicinati danno +2.
  const change = (step: number) =>
    void trackSave(
      "salvataggio dei worker in parallelo",
      async () => {
        const current = boardsStore.getState().boards[workspace.id];
        if (!current) return;
        const maxParallel = clampToBounds(current.max_parallel + step, current.limits.max_parallel);
        storeBoard(await api.boardSet(workspace.id, { maxParallel }));
      },
      workspaceSaveKey(workspace.id),
    );

  return (
    <SettingRow
      title="Worker in parallelo"
      help={
        parallel
          ? "Quanti task lavorano insieme, ognuno nel suo worktree. Lo trovi anche nella barra della coda."
          : "Con “Un worktree per task” (Consegna) più task lavorano insieme. Ora c’è un solo worker per repository."
      }
    >
      {parallel && board && limits ? (
        <span role="group" aria-label="Worker in parallelo" className="flex items-center gap-1">
          <button
            type="button"
            aria-label="Meno worker"
            disabled={board.max_parallel <= limits.min}
            onClick={() => change(-1)}
            className={stepClass}
          >
            <Minus className="h-3.5 w-3.5" />
          </button>
          <span className="w-6 text-center font-mono text-[13px]" aria-live="polite">
            {board.max_parallel}
          </span>
          <button
            type="button"
            aria-label="Più worker"
            disabled={board.max_parallel >= limits.max}
            onClick={() => change(1)}
            className={stepClass}
          >
            <Plus className="h-3.5 w-3.5" />
          </button>
        </span>
      ) : (
        <span className="text-xs text-muted-foreground">{parallel ? "…" : SERIAL_WORKERS_TEXT}</span>
      )}
    </SettingRow>
  );
}
