// Tastiera di una riga della coda globale: Alt+↑ / Alt+↓ la spostano di una posizione.

import type { ShiftStep } from "./layout.ts";

export const QUEUE_SHIFT_KEYS: Readonly<Record<string, ShiftStep>> = { ArrowUp: -1, ArrowDown: 1 };

/** Le stesse scorciatoie nel formato di `aria-keyshortcuts`. */
export const QUEUE_SHIFT_SHORTCUTS = "Alt+ArrowUp Alt+ArrowDown";

/** Annuncio per lo screen reader dopo uno spostamento (posizioni da 1). */
export function queueShiftAnnouncement(title: string, project: string, position: number, total: number): string {
  return `Task ${title} (${project}) spostato in posizione ${position} di ${total}`;
}
