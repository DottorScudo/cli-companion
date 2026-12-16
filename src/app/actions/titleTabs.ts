// Riordino per trascinamento delle tab dei progetti nella barra del titolo.
// L'ordine è quello dei gruppi del layout (salvato con la sessione),
// indipendente da quello della sidebar.

import { reorderGroups } from "../../lib/layout";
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
