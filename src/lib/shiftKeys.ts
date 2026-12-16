// Scorciatoie che spostano di una posizione: Alt + freccia, senza altri modificatori.

import type { ShiftStep } from "./layout.ts";

interface ShiftKeyEvent {
  key: string;
  altKey: boolean;
  ctrlKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
}

/** Il verso chiesto dall'evento secondo `keys` (freccia → passo), o `undefined` se non è la scorciatoia. */
export function altShiftStep(e: ShiftKeyEvent, keys: Readonly<Record<string, ShiftStep>>): ShiftStep | undefined {
  if (!e.altKey || e.ctrlKey || e.shiftKey || e.metaKey) return undefined;
  return keys[e.key];
}
