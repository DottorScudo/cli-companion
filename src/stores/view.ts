// Cosa è mostrato: il Tasks Manager del workspace in vista, al posto dei
// terminali. Funzioni pure sullo stato degli archivi, condivise da hook
// (`hooks/useView.ts`) e azioni (`app/actions/*`).

import { viewWorkspaceId } from "./layout.ts";
import type { LayoutStoreState } from "./layout.ts";
import type { UiState } from "./ui.ts";

/**
 * Il Tasks Manager copre l'area del pannello Task e dei terminali del
 * workspace mostrato (mai nella vista Globale).
 */
export function managerShown(layout: LayoutStoreState, ui: Pick<UiState, "managerOpen">): boolean {
  const id = viewWorkspaceId(layout);
  return id !== null && ui.managerOpen[id] === true;
}

/** Il Tasks Manager copre pannello Task e terminali. */
export function overlayShown(layout: LayoutStoreState, ui: Pick<UiState, "managerOpen">): boolean {
  return managerShown(layout, ui);
}
