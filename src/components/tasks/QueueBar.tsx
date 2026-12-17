import { Plus } from "lucide-react";
import ManagerWorkers from "./ManagerWorkers";
import { Button } from "../ui/button";
import SegmentedControl from "../git/SegmentedControl";
import type { BoardView, TaskKind } from "../../lib/board";
import { TASK_KINDS, TASK_KIND_LABELS } from "../../lib/taskBot";
import { isFiltering, queueHeadline } from "../../lib/taskQueue";
import type { QueueFilter } from "../../lib/taskQueue";
import { TASKS_VIEWS } from "../../lib/taskViews";
import type { TasksView } from "../../lib/taskViews";
import { cn } from "../../lib/utils";

interface Props {
  /** Coda corrente; `null` finché `board_get` non ha risposto. */
  board: BoardView | null;
  busy: boolean;
  view: TasksView;
  onView: (view: TasksView) => void;
  onMaxParallel: (n: number) => void;
  onTogglePause: () => void;
  onNewTask: () => void;
  /** Filtri di Coda e Bacheca; `repos` ha più di un repository solo nei workspace multi-repo. */
  filter: QueueFilter;
  onFilter: (filter: QueueFilter) => void;
  repos: readonly string[];
}

const TONE_DOT = {
  active: "bg-status-running",
  paused: "bg-faint",
  outside: "bg-status-attention",
} as const;

const SELECT =
  "h-8 rounded-md border border-input bg-transparent px-2 text-xs text-text-secondary focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring";

/**
 * Barra della sezione Task: stato della coda, pausa e numero di worker (l'unico posto per la pausa), le tre
 * viste, i filtri e "Nuovo task".
 */
export default function QueueBar({
  board,
  busy,
  view,
  onView,
  onMaxParallel,
  onTogglePause,
  onNewTask,
  filter,
  onFilter,
  repos,
}: Props) {
  const headline = board ? queueHeadline(board) : null;
  const filterable = view !== "plan" && board !== null;
  const hasOtherKinds = board?.tasks.some((t) => t.kind !== "work") ?? false;
  return (
    <header className="flex flex-shrink-0 flex-wrap items-center gap-x-3 gap-y-2 border-b px-4 py-2.5">
      <div className="flex min-w-0 items-center gap-2 text-[12.5px] text-text-secondary" role="status">
        {headline ? (
          <>
            <span className={cn("h-2 w-2 flex-shrink-0 rounded-full", TONE_DOT[headline.tone])} aria-hidden="true" />
            <span className="truncate">{headline.text}</span>
          </>
        ) : (
          <span className="text-faint">Caricamento…</span>
        )}
      </div>
      <ManagerWorkers board={board} busy={busy} onMaxParallel={onMaxParallel} onTogglePause={onTogglePause} />
      <div className="ml-auto flex flex-wrap items-center gap-2">
        {filterable && repos.length > 1 && (
          <select
            aria-label="Repository"
            value={filter.repo ?? ""}
            onChange={(e) => onFilter({ ...filter, repo: e.target.value || null })}
            className={SELECT}
          >
            <option value="">Tutti i repository</option>
            {repos.map((r) => (
              <option key={r} value={r}>
                {r === "." ? ". (root)" : r}
              </option>
            ))}
          </select>
        )}
        {filterable && (hasOtherKinds || filter.kind !== null) && (
          <select
            aria-label="Tipo di task"
            value={filter.kind ?? ""}
            onChange={(e) => onFilter({ ...filter, kind: (e.target.value || null) as TaskKind | null })}
            className={SELECT}
          >
            <option value="">Tutti i tipi</option>
            {TASK_KINDS.map((k) => (
              <option key={k} value={k}>
                {TASK_KIND_LABELS[k]}
              </option>
            ))}
          </select>
        )}
        {filterable && isFiltering(filter) && (
          <button
            type="button"
            onClick={() => onFilter({ repo: null, kind: null })}
            className="h-8 rounded px-1.5 text-xs text-primary hover:text-primary/80 focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
          >
            Azzera filtri
          </button>
        )}
        <SegmentedControl<TasksView>
          ariaLabel="Vista dei task"
          items={TASKS_VIEWS}
          value={view}
          onChange={onView}
          className="h-8 w-[210px] items-stretch"
        />
        <Button type="button" size="sm" onClick={onNewTask} className="h-8 gap-1.5 text-[13px] font-semibold">
          <Plus className="!size-3.5" /> Nuovo task
        </Button>
      </div>
    </header>
  );
}
