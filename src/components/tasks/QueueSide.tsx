import { goInbox } from "../../app/actions/view";
import { useInbox } from "../../hooks/useInbox";
import { filterInbox } from "../../lib/inbox";
import type { BoardView, Task } from "../../lib/board";
import { deliveryOutcome } from "../../lib/taskQueue";
import type { Finished } from "../../lib/taskQueue";
import KindBadge from "./KindBadge";
import { cn } from "../../lib/utils";

const ROW =
  "flex w-full items-center gap-2 rounded-md px-2 py-[7px] text-left text-[12.5px] text-text-secondary transition-colors hover:bg-surface focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring";

const TITLE = "m-0 mb-2.5 text-[11px] font-medium uppercase tracking-[0.08em]";

const LINK =
  "mt-1.5 rounded px-2 py-1 text-xs text-primary hover:text-primary/80 focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring";

/** Quante voci di "Aspetta te" si mostrano: il resto si legge in In attesa di te. */
const SHOWN = 5;

/**
 * "Aspetta te": il riassunto di ciò che in questo workspace aspetta una decisione, con il rimando a In attesa di
 * te (si decide lì, non qui). Niente se non aspetta nulla.
 */
export function NeedsYou({ workspaceId }: { workspaceId: string }) {
  const items = filterInbox(useInbox(), workspaceId).filter((i) => i.kind !== "session");
  if (items.length === 0) return null;
  return (
    <div>
      <h2 className={cn(TITLE, "text-status-attention")}>Aspetta te · {items.length}</h2>
      <div className="flex flex-col gap-0.5">
        {items.slice(0, SHOWN).map((item) => (
          <button key={item.id} type="button" onClick={() => goInbox(workspaceId)} className={ROW}>
            <span
              className={cn(
                "h-2 w-2 flex-shrink-0 rounded-full",
                item.tone === "err" ? "bg-destructive" : "bg-status-attention",
              )}
              aria-hidden="true"
            />
            <span className="min-w-0 flex-1 truncate">{item.title}</span>
            <span className="flex-shrink-0 text-[11px] text-faint">{item.label}</span>
          </button>
        ))}
      </div>
      <button type="button" onClick={() => goInbox(workspaceId)} className={LINK}>
        {items.length > SHOWN ? `Vedi tutti (${items.length}) in In attesa di te →` : "Apri In attesa di te →"}
      </button>
    </div>
  );
}

interface RowProps {
  task: Task;
  tone: "ok" | "err";
  selected: boolean;
  trailing: string;
  onSelect: (taskId: string) => void;
}

function FinishedRow({ task, tone, selected, trailing, onSelect }: RowProps) {
  return (
    <button
      type="button"
      aria-pressed={selected}
      onClick={() => onSelect(task.id)}
      className={cn(ROW, selected && "bg-surface-2")}
    >
      <span
        className={cn("h-2 w-2 flex-shrink-0 rounded-full", tone === "err" ? "bg-destructive" : "bg-status-finished")}
        aria-hidden="true"
      />
      <span className="min-w-0 flex-1 truncate">{task.title}</span>
      <KindBadge task={task} className="text-[10.5px]" />
      <span className={cn("flex-shrink-0 font-mono text-[11px]", tone === "err" ? "text-destructive" : "text-faint")}>
        {trailing}
      </span>
    </button>
  );
}

interface FinishedProps {
  finished: Finished;
  board: Pick<BoardView, "delivery">;
  selectedId: string | null;
  onSelect: (taskId: string) => void;
  /** "Altri N" porta alla Bacheca, dove i fatti stanno nella loro colonna. */
  onShowBoard: () => void;
}

/** "Finiti di recente": gli ultimi fatti con l'esito della consegna, poi i falliti. */
export function RecentlyFinished({ finished, board, selectedId, onSelect, onShowBoard }: FinishedProps) {
  const { done, doneMore, failed } = finished;
  return (
    <div>
      <h2 className={cn(TITLE, "text-faint")}>Finiti di recente</h2>
      <div className="flex flex-col gap-0.5">
        {done.length === 0 && failed.length === 0 && <p className="m-0 px-2 text-[13px] text-faint">Ancora nessuno.</p>}
        {done.map((t) => (
          <FinishedRow
            key={t.id}
            task={t}
            tone="ok"
            selected={t.id === selectedId}
            trailing={deliveryOutcome(t, board.delivery.mode)?.label ?? "fatto"}
            onSelect={onSelect}
          />
        ))}
        {failed.map((t) => (
          <FinishedRow
            key={t.id}
            task={t}
            tone="err"
            selected={t.id === selectedId}
            trailing="fallito"
            onSelect={onSelect}
          />
        ))}
      </div>
      {doneMore > 0 && (
        <button type="button" onClick={onShowBoard} className={LINK}>
          Altri {doneMore} nella Bacheca →
        </button>
      )}
    </div>
  );
}
