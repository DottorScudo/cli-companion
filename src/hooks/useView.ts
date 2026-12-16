import { headroomStore } from "../stores/headroom";
import { layoutStore, viewWorkspaceId } from "../stores/layout";
import { uiStore } from "../stores/ui";
import { managerShown, overlayShown } from "../stores/view";
import { useStore, useStores } from "./useStore";

// Cosa è mostrato, derivato dagli archivi (le funzioni pure stanno in
// `stores/view.ts`, usate anche dalle azioni). Gli archivi sono costanti di
// modulo: `useStores` li vuole stabili.

const LAYOUT_UI = [layoutStore, uiStore] as const;

const computeManagerShown = () => managerShown(layoutStore.getState(), uiStore.getState());
const computeOverlayShown = () => overlayShown(layoutStore.getState(), uiStore.getState());

/** Workspace mostrato (quello a fuoco senza gruppo, altrimenti il gruppo attivo; null con la vista globale). */
export function useViewWorkspaceId(): string | null {
  return useStore(layoutStore, viewWorkspaceId);
}

/** Il Tasks Manager del workspace mostrato copre pannello Task e terminali. */
export function useManagerShown(): boolean {
  return useStores(LAYOUT_UI, computeManagerShown);
}

/** Il Tasks Manager copre pannello Task e terminali. */
export function useOverlayShown(): boolean {
  return useStores(LAYOUT_UI, computeOverlayShown);
}

/** Headroom è acceso: la sua voce compare nel piede della sidebar. */
export function useHeadroomEnabled(): boolean {
  return useStore(headroomStore, (s) => s.settings.enabled);
}
