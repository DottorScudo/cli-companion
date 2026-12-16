// "Serve a te": tutto ciò che nel pannello Task aspetta una decisione o un
// intervento dell'utente, nell'ordine in cui il pannello lo mostra. Funzioni
// pure a zero dipendenze, importabili sia dall'app sia dai test `node --test`.

import { displayStatus, isWaiting, shortReport } from "./board.ts";
import type { BoardView, Proposal, SettingsProposalView, Task } from "./board.ts";
import type { ProjectProposal } from "./project.ts";
import { failureReason } from "./taskPanel.ts";

export type NeedsYouItem =
  | { kind: "proposal"; proposal: Proposal }
  | { kind: "settings"; proposal: SettingsProposalView }
  | { kind: "project"; proposal: ProjectProposal }
  | { kind: "attention"; task: Task; question: boolean }
  | {
      kind: "failed";
      task: Task;
      /** Motivo su una riga ("" se non noto). */
      reason: string;
      /** Titoli dei task in coda che questo fallimento blocca. */
      blocking: string[];
    };

type Source = Pick<BoardView, "tasks" | "proposals" | "settings_proposals">;

/** I task in coda o in stand-by bloccati da `taskId` (campo `blocked_by` della vista), per titolo. */
function blockedTitles(tasks: readonly Task[], taskId: string): string[] {
  return tasks.filter((t) => isWaiting(t.status) && t.blocked_by.includes(taskId)).map((t) => t.title);
}

/** Nessuna proposta di progetto: il Progetto spento non porta voci in "Serve a te". */
const NO_PROJECT_PROPOSALS: readonly ProjectProposal[] = [];

/**
 * Proposte di task, di impostazioni e di progetto (`projectProposals`: vuote se il Progetto è spento), task in corso
 * che aspettano l'utente (domande prima dell'attenzione) e task falliti, nell'ordine della board dentro ogni gruppo.
 */
export function needsYou(
  board: Source,
  projectProposals: readonly ProjectProposal[] = NO_PROJECT_PROPOSALS,
): NeedsYouItem[] {
  const items: NeedsYouItem[] = [];
  for (const proposal of board.proposals) items.push({ kind: "proposal", proposal });
  for (const proposal of board.settings_proposals) items.push({ kind: "settings", proposal });
  for (const proposal of projectProposals) items.push({ kind: "project", proposal });
  const waiting = board.tasks.flatMap((task) => {
    const shown = displayStatus(task);
    return shown === "question" || shown === "attention" ? [{ task, question: shown === "question" }] : [];
  });
  waiting.sort((a, b) => Number(b.question) - Number(a.question));
  for (const { task, question } of waiting) items.push({ kind: "attention", task, question });
  for (const task of board.tasks) {
    if (task.status !== "failed") continue;
    items.push({
      kind: "failed",
      task,
      reason: failureReason(task),
      blocking: blockedTitles(board.tasks, task.id),
    });
  }
  return items;
}

/** Chiave stabile di una voce (per React). */
export function needsYouKey(item: NeedsYouItem): string {
  switch (item.kind) {
    case "proposal":
    case "settings":
    case "project":
      return `${item.kind}:${item.proposal.id}`;
    default:
      return `${item.kind}:${item.task.id}`;
  }
}

export interface AttentionInfo {
  /** Tipo della richiesta, in maiuscolo per l'intestazione della card. */
  label: string;
  /** Testo disponibile nella vista: la domanda, o l'ultimo report del worker. Null se non c'e'. */
  text: string | null;
  /** Risposte suggerite dal worker (solo per le domande). */
  options: string[];
}

/** Quanti caratteri dell'ultimo report mostra la card di attenzione. */
const ATTENTION_REPORT_MAX = 160;

/**
 * Cosa mostra la card di un task che aspetta l'utente. Una domanda porta il suo
 * testo; per il resto (`needs_input` e' una richiesta di permesso, `idle` un worker
 * fermo) la vista non espone il comando richiesto: si mostra l'ultimo report.
 */
export function attentionInfo(task: Pick<Task, "question" | "worker_status" | "last_report">): AttentionInfo {
  if (task.question)
    return { label: "DOMANDA", text: task.question.text.trim() || null, options: task.question.options ?? [] };
  const report = shortReport(task, ATTENTION_REPORT_MAX);
  return {
    label: task.worker_status === "needs_input" ? "PERMESSO" : "IN ATTESA",
    text: report || null,
    options: [],
  };
}
