import { Loader2 } from "lucide-react";
import GoalChip from "./GoalChip";
import { useProjectCommand } from "./useProjectCommand";
import { api } from "../../lib/tauri";
import { formatRelative } from "../../lib/board";
import { authorLabel, authorTaskId, backlogKindLabel } from "../../lib/project";
import type { BacklogItem, BacklogKind } from "../../lib/project";
import { cn } from "../../lib/utils";

const KIND_CLASS: Record<BacklogKind, string> = {
  bug: "border-destructive/50 text-destructive",
  feature: "border-primary/50 text-primary",
  debt: "border-status-running/50 text-status-running",
  idea: "border-border-strong text-text-secondary",
};

interface Props {
  workspaceId: string;
  item: BacklogItem;
  now: number;
  /** Il task, se è ancora sulla board: solo allora la provenienza è cliccabile. */
  taskExists: (taskId: string) => boolean;
  onSelectTask: (taskId: string) => void;
}

/** Riga del backlog: tipo, titolo, testo, provenienza (utente, task cliccabile, PM) e "Chiudi". */
export default function BacklogRow({ workspaceId, item, now, taskExists, onSelectTask }: Props) {
  const { run, busy, error } = useProjectCommand();
  const taskId = authorTaskId(item.source);
  const source = authorLabel(item.source);
  return (
    <li className="flex min-w-0 flex-col gap-1 rounded-md border bg-base px-2.5 py-2">
      <div className="flex min-w-0 items-start gap-2">
        <span className={cn("mt-px flex-shrink-0 rounded border px-1.5 py-px text-[11px]", KIND_CLASS[item.kind])}>
          {backlogKindLabel(item.kind)}
        </span>
        <span className="min-w-0 flex-1 break-words text-[13px] font-medium">{item.title}</span>
        <button
          type="button"
          disabled={busy}
          aria-label={`Chiudi «${item.title}»`}
          onClick={() => void run(() => api.projectBacklogClose(workspaceId, item.id))}
          className="flex h-6 flex-shrink-0 items-center gap-1 rounded-md border border-border-strong px-2 text-[11px] text-text-secondary transition-colors hover:bg-surface-2 hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:pointer-events-none disabled:opacity-50"
        >
          {busy && <Loader2 className="h-3 w-3 animate-spin motion-reduce:animate-none" aria-hidden="true" />}
          Chiudi
        </button>
      </div>
      {item.body && (
        <p className="line-clamp-3 whitespace-pre-line break-words text-[11px] text-muted-foreground">{item.body}</p>
      )}
      <div className="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1 text-[11px] text-muted-foreground">
        <span>
          da{" "}
          {taskId !== null && taskExists(taskId) ? (
            <button
              type="button"
              onClick={() => onSelectTask(taskId)}
              title={`Apri il task ${taskId}`}
              className="rounded font-medium text-primary hover:underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
            >
              {source}
            </button>
          ) : (
            source
          )}
        </span>
        <span>{formatRelative(item.created_at, now)}</span>
        <GoalChip goal={item.goal} />
      </div>
      {error && (
        <p role="alert" className="break-words text-[11px] text-destructive">
          {error}
        </p>
      )}
    </li>
  );
}
