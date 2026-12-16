// Contatore dei task nella riga del progetto in sidebar. Logica pura a zero
// dipendenze: importabile dall'app e dai test `node --test`.

import type { TaskCounts } from "./board.ts";

export type RowTaskCounts = Pick<TaskCounts, "running" | "queued" | "standby">;

/** La riga si ridisegna solo se cambia uno dei valori che mostra. */
export function sameRowTaskCounts(a: RowTaskCounts | undefined, b: RowTaskCounts | undefined): boolean {
  return a?.running === b?.running && a?.queued === b?.queued && a?.standby === b?.standby;
}

/** Senza task in corso, in coda o in stand-by il contatore non si mostra. */
export function hasRowTasks(counts: RowTaskCounts | undefined): counts is RowTaskCounts {
  return !!counts && counts.running + counts.queued + counts.standby > 0;
}

/** "2 in corso · 0 in coda"; lo stand-by si aggiunge solo se ce n'è. */
export function rowTaskCountsTitle({ running, queued, standby }: RowTaskCounts): string {
  const title = `${running} in corso · ${queued} in coda`;
  return standby > 0 ? `${title} · ${standby} in stand-by` : title;
}
