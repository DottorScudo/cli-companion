// Tastiera di una tab di progetto: Alt+← / Alt+→ la spostano di una posizione.
// Il gestore sta sulla tab, quindi i tasti valgono solo quando ha il focus.

import type { KeyboardEvent } from "react";
import type { ShiftStep } from "./layout.ts";
import { altShiftStep } from "./shiftKeys.ts";

const SHIFT_KEYS: Readonly<Record<string, ShiftStep>> = { ArrowLeft: -1, ArrowRight: 1 };

/** Scorciatoia come la mostra il suggerimento della tab. */
export const TAB_SHIFT_HINT = "Alt+←/→ per spostare";

export function titleTabKeyProps(id: string, onShift: (id: string, step: ShiftStep) => void) {
  return {
    "aria-keyshortcuts": "Alt+ArrowLeft Alt+ArrowRight",
    onKeyDown: (e: KeyboardEvent<HTMLElement>) => {
      const step = altShiftStep(e, SHIFT_KEYS);
      if (!step) return;
      // Anche agli estremi: nella webview Alt+← / Alt+→ navigano la cronologia.
      e.preventDefault();
      onShift(id, step);
    },
  };
}

/** Annuncio per lo screen reader dopo uno spostamento (posizioni da 1). */
export function tabShiftAnnouncement(name: string, position: number, total: number): string {
  return `Progetto ${name} spostato in posizione ${position} di ${total}`;
}
