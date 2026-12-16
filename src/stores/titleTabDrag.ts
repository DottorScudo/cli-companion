// Trascinamento delle tab dei progetti nella barra del titolo: tab trascinata
// e posizione di rilascio. Separato da quello dei pannelli e della sidebar,
// così un trascinamento non viene scambiato per un altro.

import { createStore } from "../lib/store.ts";
import type { DropPosition, DropTarget } from "../lib/workspaceOrder.ts";

export interface TitleTabDragState {
  dragId: string | null;
  dropTarget: DropTarget | null;
}

export const INITIAL_TITLE_TAB_DRAG: TitleTabDragState = { dragId: null, dropTarget: null };

export function startDrag(s: TitleTabDragState, id: string): TitleTabDragState {
  return s.dragId === id && s.dropTarget === null ? s : { dragId: id, dropTarget: null };
}

/** Il puntatore è sopra la tab `id`: sulla tab trascinata non c'è rilascio. */
export function dragOver(s: TitleTabDragState, id: string, pos: DropPosition): TitleTabDragState {
  if (s.dragId === null) return s;
  const current = s.dropTarget;
  if (id === s.dragId) return current === null ? s : { ...s, dropTarget: null };
  return current?.id === id && current.pos === pos ? s : { ...s, dropTarget: { id, pos } };
}

/** Il puntatore lascia la tab `id`: l'indicatore si spegne solo se era il suo. */
export function leaveDrag(s: TitleTabDragState, id: string): TitleTabDragState {
  return s.dropTarget?.id === id ? { ...s, dropTarget: null } : s;
}

export function endDrag(s: TitleTabDragState): TitleTabDragState {
  return s.dragId === null && s.dropTarget === null ? s : INITIAL_TITLE_TAB_DRAG;
}

/**
 * La tab trascinata può sparire a metà (si chiude il suo ultimo terminale) e
 * allora `dragend` non arriva: il trascinamento decade.
 */
export function retainDrag(s: TitleTabDragState, ids: readonly string[]): TitleTabDragState {
  return s.dragId === null || ids.includes(s.dragId) ? s : INITIAL_TITLE_TAB_DRAG;
}

export function createTitleTabDragStore() {
  const store = createStore<TitleTabDragState>(INITIAL_TITLE_TAB_DRAG);
  return {
    ...store,
    start: (id: string) => store.update((s) => startDrag(s, id)),
    dragOver: (id: string, pos: DropPosition) => store.update((s) => dragOver(s, id, pos)),
    leave: (id: string) => store.update((s) => leaveDrag(s, id)),
    end: () => store.update(endDrag),
    retain: (ids: readonly string[]) => store.update((s) => retainDrag(s, ids)),
  };
}

export const titleTabDragStore = createTitleTabDragStore();
