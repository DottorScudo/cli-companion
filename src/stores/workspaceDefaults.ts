// Predefiniti dei nuovi workspace (tetto dei permessi dei worker e consegna):
// copia di ciò che il backend ha salvato. Funzioni pure + archivio.

import { createStore } from "../lib/store.ts";
import type { WorkspaceDefaults } from "../bindings/WorkspaceDefaults.ts";

export interface WorkspaceDefaultsState {
  /** `null` finché non sono stati letti. */
  defaults: WorkspaceDefaults | null;
  loadError: string | null;
}

export const INITIAL_WORKSPACE_DEFAULTS: WorkspaceDefaultsState = { defaults: null, loadError: null };

/** Valori letti o appena salvati: l'errore di un caricamento precedente non vale più. */
export function defaultsLoaded(s: WorkspaceDefaultsState, defaults: WorkspaceDefaults): WorkspaceDefaultsState {
  return s.defaults === defaults && s.loadError === null ? s : { defaults, loadError: null };
}

/** Lettura fallita: i valori già noti restano. */
export function defaultsFailed(s: WorkspaceDefaultsState, loadError: string): WorkspaceDefaultsState {
  return s.loadError === loadError ? s : { ...s, loadError };
}

export function createWorkspaceDefaultsStore() {
  const store = createStore<WorkspaceDefaultsState>(INITIAL_WORKSPACE_DEFAULTS);
  return {
    ...store,
    loaded: (defaults: WorkspaceDefaults) => store.update((s) => defaultsLoaded(s, defaults)),
    failed: (error: string) => store.update((s) => defaultsFailed(s, error)),
  };
}

export const workspaceDefaultsStore = createWorkspaceDefaultsStore();
