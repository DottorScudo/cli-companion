// Aggiornamento delle favicon dei progetti visibili (`faviconsStore`): prima la copia
// salvata (risponde subito), poi la ricerca nel progetto, senza chiamate sovrapposte
// per lo stesso workspace. I tempi (avvio, selezione, ogni quanto) li decide
// `hooks/useFaviconSync.ts`.

import { api } from "../lib/tauri";
import { report } from "../lib/errors";
import { faviconChecksDue } from "../lib/favicons";
import { createCoalescedRunner } from "../lib/gitRefresh";
import { faviconsStore, hasFavicon } from "../stores/favicons";
import { visibleWorkspaces, workspacesStore } from "../stores/workspaces";

const isVisible = (id: string): boolean => visibleWorkspaces(workspacesStore.getState()).some((w) => w.id === id);

/** Istante dell'ultima ricerca, per workspace. */
const checkedAt: Record<string, number> = {};

/** Workspace di cui si è già letta la copia salvata. */
const cacheRead = new Set<string>();

// Se il workspace è stato archiviato o rimosso mentre la chiamata era in corso,
// il risultato non serve più e non si memorizza.
async function check(id: string): Promise<void> {
  checkedAt[id] = Date.now();
  try {
    if (!cacheRead.has(id)) {
      cacheRead.add(id);
      const cached = await api.workspaceFavicon(id);
      if (isVisible(id)) faviconsStore.setFavicon(id, cached);
    }
    const current = await api.refreshWorkspaceFavicon(id);
    if (isVisible(id)) faviconsStore.setFavicon(id, current);
  } catch (e) {
    report("favicon del progetto", e);
  }
}

const requestCheck = createCoalescedRunner(check);

/** Ricerca subito la favicon di un workspace (selezione, cambio di cartella). Archiviato o rimosso: niente. */
export function refreshFavicon(id: string): void {
  if (isVisible(id)) void requestCheck(id);
}

/**
 * Giro di aggiornamento: ricerca i workspace visibili mai controllati e quelli
 * ancora senza favicon il cui ultimo controllo è scaduto. Toglie dallo store quelli non più visibili.
 */
export function refreshDueFavicons(now: number = Date.now()): void {
  const ids = visibleWorkspaces(workspacesStore.getState()).map((w) => w.id);
  const visible = new Set(ids);
  faviconsStore.retain(visible);
  for (const id of Object.keys(checkedAt)) {
    if (!visible.has(id)) {
      delete checkedAt[id];
      cacheRead.delete(id);
    }
  }
  const state = faviconsStore.getState();
  for (const id of faviconChecksDue(ids, (w) => hasFavicon(state, w), checkedAt, now)) {
    void requestCheck(id);
  }
}
