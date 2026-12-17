// Tastiera di una riga della coda globale: Alt+↑ / Alt+↓ la spostano di una posizione. Funzioni pure,
// importabili anche dai test `node --test`.

/** Verso di uno spostamento di una posizione: -1 su, 1 giù. */
export type ShiftStep = -1 | 1;

export const QUEUE_SHIFT_KEYS: Readonly<Record<string, ShiftStep>> = { ArrowUp: -1, ArrowDown: 1 };

/** Le stesse scorciatoie nel formato di `aria-keyshortcuts`. */
export const QUEUE_SHIFT_SHORTCUTS = "Alt+ArrowUp Alt+ArrowDown";

interface ShiftKeyEvent {
  key: string;
  altKey: boolean;
  ctrlKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
}

/** Il verso chiesto dall'evento (Alt + freccia, senza altri modificatori), o `undefined` se non è la scorciatoia. */
export function queueShiftStep(e: ShiftKeyEvent): ShiftStep | undefined {
  if (!e.altKey || e.ctrlKey || e.shiftKey || e.metaKey) return undefined;
  return QUEUE_SHIFT_KEYS[e.key];
}

/** Annuncio per lo screen reader dopo uno spostamento (posizioni da 1). */
export function queueShiftAnnouncement(title: string, project: string, position: number, total: number): string {
  return `Task ${title} (${project}) spostato in posizione ${position} di ${total}`;
}
