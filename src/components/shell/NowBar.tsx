import { memo } from "react";
import { ListChecks } from "lucide-react";
import { goHome, goInbox, openWorkspace } from "../../app/actions/view";
import { useInboxCounts } from "../../hooks/useInbox";
import { useAllSessions } from "../../hooks/useSessions";
import { useStore } from "../../hooks/useStore";
import { nowBar } from "../../lib/overview";
import type { Workspace } from "../../lib/tauri";
import { cn } from "../../lib/utils";
import { boardsStore } from "../../stores/boards";
import { queueStore } from "../../stores/queue";
import StatusDot, { sessionTone } from "../StatusDot";

const ITEM =
  "inline-flex h-6 items-center gap-1.5 whitespace-nowrap rounded-md px-2 text-text-secondary transition-colors hover:bg-surface hover:text-foreground focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring";

/** Apre la Coda del workspace (Task › Coda). */
function openQueue(id: string): void {
  queueStore.setView("queue");
  openWorkspace(id, "tasks");
}

/**
 * "Adesso", a destra del percorso: quanti agenti lavorano (porta alla Home), quante cose aspettano l'utente
 * (porta a "In attesa di te") e a che punto è la coda del workspace corrente (porta a Task › Coda).
 */
function NowBar({ ws }: { ws: Workspace | undefined }) {
  const sessions = useAllSessions();
  const { total } = useInboxCounts();
  const board = useStore(boardsStore, (s) => (ws ? s.boards[ws.id] : undefined));
  const now = nowBar({
    sessions: sessions.map((s) => ({ workspaceId: s.workspaceId, tone: sessionTone(s.status) })),
    waiting: total,
    workspaceName: ws?.name ?? null,
    board,
  });
  const queue = now.queue;

  return (
    <div role="group" aria-label="Adesso" className="ml-auto flex flex-wrap items-center gap-x-0.5">
      <span className="mr-1.5 text-[10.5px] font-medium uppercase tracking-[0.07em] text-faint max-sm:hidden">
        Adesso
      </span>
      <button type="button" onClick={goHome} title="Agenti al lavoro in tutti i workspace" className={ITEM}>
        <StatusDot tone={now.running > 0 ? "run" : "idle"} label="Al lavoro" />
        <b className={cn("font-semibold tabular-nums", now.running > 0 ? "text-foreground" : "text-faint")}>
          {now.running}
        </b>{" "}
        al lavoro
      </button>
      <button type="button" onClick={() => goInbox(null)} title="Apri In attesa di te" className={ITEM}>
        <StatusDot tone={now.waiting > 0 ? "wait" : "idle"} label="Aspetta te" />
        <b className={cn("font-semibold tabular-nums", now.waiting > 0 ? "text-status-attention" : "text-faint")}>
          {now.waiting}
        </b>{" "}
        {now.waitingWord}
      </button>
      {ws && queue && (
        <button type="button" onClick={() => openQueue(ws.id)} title={`Task › Coda di ${ws.name}`} className={ITEM}>
          <ListChecks className="h-3.5 w-3.5" aria-hidden="true" />
          Coda {queue.workspaceName}
          {queue.counts && <b className="font-semibold tabular-nums text-foreground">{queue.counts}</b>}
          {queue.hint && <span className="text-faint">{queue.counts ? `· ${queue.hint}` : queue.hint}</span>}
        </button>
      )}
    </div>
  );
}

export default memo(NowBar);
