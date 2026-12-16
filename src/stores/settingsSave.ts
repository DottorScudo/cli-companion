// Stato dell'unica conferma di salvataggio delle Impostazioni.

import { createStore } from "../lib/store.ts";
import { IDLE_SAVE, saveFailed, saveStarted, saveSucceeded, savedExpired } from "../lib/settingsSave.ts";
import type { SaveState } from "../lib/settingsSave.ts";

export function createSettingsSaveStore() {
  const store = createStore<SaveState>(IDLE_SAVE);
  return {
    ...store,
    started: () => store.update(saveStarted),
    succeeded: () => store.update(saveSucceeded),
    failed: (message: string) => store.update((s) => saveFailed(s, message)),
    expired: () => store.update(savedExpired),
    reset: () => store.set(IDLE_SAVE),
  };
}

export const settingsSaveStore = createSettingsSaveStore();
