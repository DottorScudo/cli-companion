// "Adesso" e la frase della Home: quanti agenti lavorano, quante cose aspettano l'utente e a che punto è la
// coda del workspace corrente. Funzioni pure a zero dipendenze di UI, importabili dall'app e dai test.

import type { StatusTone } from "./status.ts";
import { queueNowSummary } from "./taskQueue.ts";
import type { QueueNowSummary } from "./taskQueue.ts";
import type { BoardView, Task } from "./board.ts";

/** Una sessione aperta, per contare chi lavora. */
export interface OverviewSession {
  workspaceId: string;
  tone: StatusTone;
}

export interface OverviewStats {
  /** Agenti al lavoro (sessioni in stato "al lavoro") in tutti i workspace. */
  running: number;
  /** In quanti workspace lavorano. */
  runningWorkspaces: number;
  /** Cose che aspettano l'utente ("In attesa di te"). */
  waiting: number;
}

export function overviewStats(sessions: readonly OverviewSession[], waiting: number): OverviewStats {
  const busy = sessions.filter((s) => s.tone === "run");
  return { running: busy.length, runningWorkspaces: new Set(busy.map((s) => s.workspaceId)).size, waiting };
}

/** "1 aspetta te" / "3 aspettano te" (con zero: "0 aspettano te"). */
export function waitingText(waiting: number): string {
  return `${waiting} ${waiting === 1 ? "aspetta te" : "aspettano te"}`;
}

/** Frase in testa alla Home: "3 cose aspettano te. 2 agenti al lavoro in 2 workspace." */
export function homeLead(stats: OverviewStats): { waiting: string; working: string; text: string; waits: boolean } {
  const { running, runningWorkspaces, waiting } = stats;
  const wait =
    waiting === 0 ? "Niente aspetta te." : waiting === 1 ? "1 cosa aspetta te." : `${waiting} cose aspettano te.`;
  const work =
    running === 0
      ? "Nessun agente al lavoro."
      : `${running} ${running === 1 ? "agente" : "agenti"} al lavoro in ${runningWorkspaces} workspace.`;
  return { waiting: wait, working: work, text: `${wait} ${work}`, waits: waiting > 0 };
}

/**
 * Piede della scheda di un workspace nella Home: il prossimo in coda ("Poi: #7 Titolo · altri 2") e quanti
 * aspettano il rilascio ("· 1 in stand-by"); "Niente in coda" se non c'è nulla.
 */
export function nextText(queued: readonly Pick<Task, "id" | "title">[], standby: number): string {
  const held = standby > 0 ? `${standby} in stand-by` : "";
  if (queued.length === 0) return held ? `Niente in coda · ${held}` : "Niente in coda";
  const others = queued.length > 1 ? ` · altri ${queued.length - 1}` : "";
  return `Poi: #${queued[0].id} ${queued[0].title}${others}${held ? ` · ${held}` : ""}`;
}

export interface NowBarModel extends OverviewStats {
  /** La parola dopo il numero: "aspetta te" (1) o "aspettano te". */
  waitingWord: string;
  /** La coda del workspace corrente; `null` senza workspace. */
  queue: ({ workspaceName: string } & QueueNowSummary) | null;
}

/**
 * Cosa mostra la barra "Adesso": agenti al lavoro e cose che aspettano l'utente (di tutti i workspace) e la
 * coda del workspace corrente. Senza coda caricata la barra mostra il solo nome del workspace.
 */
export function nowBar(input: {
  sessions: readonly OverviewSession[];
  waiting: number;
  workspaceName: string | null;
  board: Pick<BoardView, "tasks" | "delivery" | "max_parallel" | "paused" | "schedule_blocked"> | null | undefined;
}): NowBarModel {
  const stats = overviewStats(input.sessions, input.waiting);
  return {
    ...stats,
    waitingWord: input.waiting === 1 ? "aspetta te" : "aspettano te",
    queue:
      input.workspaceName === null
        ? null
        : { workspaceName: input.workspaceName, ...queueNowSummary(input.board ?? null) },
  };
}
