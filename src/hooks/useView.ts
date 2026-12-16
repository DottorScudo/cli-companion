import { headroomStore } from "../stores/headroom";
import { layoutStore, viewWorkspaceId } from "../stores/layout";
import { navStore } from "../stores/nav";
import { overlayShown, shownView } from "../stores/view";
import { useStore, useStores } from "./useStore";

// Cosa è mostrato, derivato dagli archivi (le funzioni pure stanno in
// `stores/view.ts`, usate anche dalle azioni). Gli archivi sono costanti di
// modulo: `useStores` li vuole stabili.

const LAYOUT_NAV = [layoutStore, navStore] as const;

const computeOverlayShown = () => overlayShown(layoutStore.getState(), navStore.getState());
const computeShownView = () => shownView(layoutStore.getState(), navStore.getState());

/** Workspace mostrato (quello a fuoco senza gruppo, altrimenti il gruppo attivo). */
export function useViewWorkspaceId(): string | null {
  return useStore(layoutStore, viewWorkspaceId);
}

/** Vista dell'area principale: Home, In attesa di te o il workspace mostrato. */
export function useShownView() {
  return useStores(LAYOUT_NAV, computeShownView);
}

/** Una pagina (Home, In attesa di te, Task, Codice) copre i terminali. */
export function useOverlayShown(): boolean {
  return useStores(LAYOUT_NAV, computeOverlayShown);
}

/** Headroom è acceso: la sua voce compare nel piede della sidebar. */
export function useHeadroomEnabled(): boolean {
  return useStore(headroomStore, (s) => s.settings.enabled);
}
