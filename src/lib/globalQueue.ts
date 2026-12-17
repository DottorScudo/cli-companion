// Coda globale (docs/BOARD.MD, "Coda globale"): con la modalità Globale i task in coda e in stand-by di
// tutti i workspace formano una lista sola, ordinata per rango (`rank`), che l'utente riordina nella Home
// trascinando o con Alt+↑/↓. Funzioni pure a zero dipendenze di UI, importabili anche dai test `node --test`.

import { queueHoldLabel } from "./board.ts";
import type { BoardView, Task } from "./board.ts";
import type { ShiftStep } from "./globalQueueKeys.ts";

/** Un task fuori dalla sua board: gli id dei task sono unici solo dentro una board. */
export interface TaskRef {
  workspaceId: string;
  taskId: string;
}

/** Una riga della coda globale: il task con il suo workspace e la sua board. */
export interface GlobalQueueEntry<W> {
  workspace: W;
  board: Pick<BoardView, "tasks" | "paused" | "schedule_blocked">;
  task: Task;
}

/** Chiave stabile di una riga (React, drag & drop). */
export function entryKey(e: { workspace: { id: string }; task: { id: string } }): string {
  return `${e.workspace.id}\u0000${e.task.id}`;
}

function refOf(e: GlobalQueueEntry<{ id: string }>): TaskRef {
  return { workspaceId: e.workspace.id, taskId: e.task.id };
}

/**
 * La coda globale: i task in coda e in stand-by dei `workspaces` (l'ordine della sidebar), per rango; a
 * parità, o senza rango (in fondo), l'ordine dei workspace e poi quello della board. Come il backend.
 */
export function globalQueue<W extends { id: string }>(
  workspaces: readonly W[],
  boards: Record<string, Pick<BoardView, "tasks" | "paused" | "schedule_blocked"> | undefined>,
): GlobalQueueEntry<W>[] {
  const keyed: { key: [number, number, number, number]; entry: GlobalQueueEntry<W> }[] = [];
  workspaces.forEach((workspace, w) => {
    const board = boards[workspace.id];
    if (!board) return;
    board.tasks.forEach((task, pos) => {
      if (task.status !== "queued" && task.status !== "standby") return;
      const unranked = task.rank === undefined ? 1 : 0;
      keyed.push({ key: [unranked, task.rank ?? 0, w, pos], entry: { workspace, board, task } });
    });
  });
  keyed.sort((a, b) => {
    for (let i = 0; i < a.key.length; i++) {
      if (a.key[i] !== b.key[i]) return a.key[i] - b.key[i];
    }
    return 0;
  });
  return keyed.map((k) => k.entry);
}

/**
 * Dove mettere la riga `draggedKey` rilasciata nello `slot` (k = "prima della riga k", k = n → in fondo):
 * davanti al primo task in coda dallo slot in giù (i task in stand-by non si riordinano e non fanno da
 * riferimento), `null` = in fondo, `undefined` = nessuno spostamento (stessa posizione o riga sconosciuta o
 * non in coda).
 */
export function globalMoveBefore<W extends { id: string }>(
  entries: readonly GlobalQueueEntry<W>[],
  draggedKey: string,
  slot: number,
): TaskRef | null | undefined {
  const from = entries.findIndex((e) => entryKey(e) === draggedKey);
  if (from < 0 || entries[from].task.status !== "queued") return undefined;
  const nextQueued = (start: number) =>
    entries.slice(Math.max(start, 0)).find((e) => e.task.status === "queued" && entryKey(e) !== draggedKey);
  const target = nextQueued(slot);
  const current = nextQueued(from + 1);
  if (target === current) return undefined;
  return target ? refOf(target) : null;
}

/**
 * Il `before` per spostare `key` di un posto fra i task in coda (-1 su, 1 giù), con le regole del drag
 * (`globalMoveBefore`): gli stand-by si saltano. `undefined` = nessuno spostamento (estremo, riga sconosciuta
 * o non in coda).
 */
export function globalShiftBefore<W extends { id: string }>(
  entries: readonly GlobalQueueEntry<W>[],
  key: string,
  step: ShiftStep,
): TaskRef | null | undefined {
  const from = entries.findIndex((e) => entryKey(e) === key);
  if (from < 0) return undefined;
  let other = from + step;
  while (entries[other] && entries[other].task.status !== "queued") other += step;
  if (!entries[other]) return undefined;
  // Su: nello slot del vicino. Giù: nello slot subito dopo il vicino.
  return globalMoveBefore(entries, key, step < 0 ? other : other + 1);
}

/** Posizione (da 1) che `key` avrà nella coda globale una volta messo prima di `before` (null = in fondo). */
export function globalPositionBefore<W extends { id: string }>(
  entries: readonly GlobalQueueEntry<W>[],
  key: string,
  before: TaskRef | null,
): number {
  const others = entries.filter((e) => entryKey(e) !== key);
  if (before === null) return others.length + 1;
  const beforeKey = entryKey({ workspace: { id: before.workspaceId }, task: { id: before.taskId } });
  return others.findIndex((e) => entryKey(e) === beforeKey) + 1;
}

/** Il task è il primo in coda (i task in stand-by davanti non contano): "In cima" non serve. */
export function isFirstQueued<W extends { id: string }>(
  entries: readonly GlobalQueueEntry<W>[],
  e: GlobalQueueEntry<W>,
): boolean {
  const first = entries.find((x) => x.task.status === "queued");
  return first !== undefined && entryKey(first) === entryKey(e);
}

/**
 * Cosa aspetta un task della coda globale, nelle parole dell'utente; null se può partire appena c'è posto:
 * lo stand-by, le dipendenze ("attende X"), l'agente non pronto, la coda del workspace in pausa o fuori fascia oraria.
 */
export function globalHoldLabel(e: Pick<GlobalQueueEntry<unknown>, "board" | "task">): string | null {
  const { task, board } = e;
  if (task.status === "standby") return "in stand-by: parte quando lo rilasci";
  return (
    queueHoldLabel(task, board.tasks) ??
    (task.agent_unavailable ? "agente non pronto" : null) ??
    (board.paused ? "coda del workspace in pausa" : null) ??
    (board.schedule_blocked ? "fuori fascia oraria" : null)
  );
}
