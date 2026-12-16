// Proprietà DOM (HTML5 drag & drop) di una tab di progetto: traducono gli
// eventi in chiamate ai gestori ricevuti dal contenitore.

import type { DragEvent } from "react";
import { dropPositionAt } from "./workspaceOrder.ts";
import type { DropPosition } from "./workspaceOrder.ts";

/**
 * Tipo dei dati trascinati: distingue le tab da pannelli e sidebar (che usano
 * `text/plain`) e non fa incollare l'id in un campo di testo.
 */
const TAB_DRAG_TYPE = "application/x-cli-companion-project-tab";

export interface TitleTabDragHandlers {
  onStart: (id: string) => void;
  onOver: (id: string, pos: DropPosition) => void;
  onLeave: (id: string) => void;
  onDrop: () => void;
  onEnd: () => void;
}

const isTabDrag = (e: DragEvent) => e.dataTransfer.types.includes(TAB_DRAG_TYPE);

export function titleTabDragProps(id: string, handlers: TitleTabDragHandlers) {
  return {
    draggable: true,
    onDragStart: (e: DragEvent<HTMLElement>) => {
      e.dataTransfer.effectAllowed = "move";
      e.dataTransfer.setData(TAB_DRAG_TYPE, id);
      handlers.onStart(id);
    },
    onDragOver: (e: DragEvent<HTMLElement>) => {
      if (!isTabDrag(e)) return;
      e.preventDefault();
      e.dataTransfer.dropEffect = "move";
      const r = e.currentTarget.getBoundingClientRect();
      handlers.onOver(id, dropPositionAt(e.clientX, r.left, r.width));
    },
    onDragLeave: (e: DragEvent<HTMLElement>) => {
      // Passare sopra il contenuto della tab non è uscirne.
      if (!e.currentTarget.contains(e.relatedTarget as Node | null)) handlers.onLeave(id);
    },
    onDrop: (e: DragEvent<HTMLElement>) => {
      if (!isTabDrag(e)) return;
      e.preventDefault();
      handlers.onDrop();
    },
    onDragEnd: handlers.onEnd,
  };
}
