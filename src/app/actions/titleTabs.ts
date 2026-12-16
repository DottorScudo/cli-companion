// Riordino (trascinamento o tastiera) delle tab dei progetti nella barra del titolo.
// L'ordine è quello dei gruppi del layout (salvato con la sessione),
// indipendente da quello della sidebar.

import { reorderGroups, shiftGroup } from "../../lib/layout";
import type { ShiftStep } from "../../lib/layout";
import type { DropPosition } from "../../lib/workspaceOrder";
import { layoutStore } from "../../stores/layout";
import { titleTabDragStore } from "../../stores/titleTabDrag";

export function titleTabDragStart(id: string): void {
  titleTabDragStore.start(id);
}

export function titleTabDragOver(id: string, pos: DropPosition): void {
  titleTabDragStore.dragOver(id, pos);
}

export function titleTabDragLeave(id: string): void {
  titleTabDragStore.leave(id);
}

export function titleTabDragEnd(): void {
  titleTabDragStore.end();
}

export function titleTabDrop(): void {
  const { dragId, dropTarget } = titleTabDragStore.getState();
  if (dragId && dropTarget) {
    layoutStore.apply((l) => reorderGroups(l, dragId, dropTarget.id, dropTarget.pos));
  }
  titleTabDragStore.end();
}

/** Sposta la tab di una posizione; restituisce quella nuova (da 1), o `null` se non si è mossa. */
export function titleTabShift(id: string, step: ShiftStep): number | null {
  const before = layoutStore.getState().layout;
  layoutStore.apply((l) => shiftGroup(l, id, step));
  const { layout } = layoutStore.getState();
  return layout === before ? null : layout.groups.findIndex((g) => g.workspaceId === id) + 1;
}
