// Salvataggio delle Impostazioni: ogni modifica passa da qui, così la pagina mostra una sola conferma.

import { errorMessage, report } from "../../lib/errors";
import { SAVED_VISIBLE_MS } from "../../lib/settingsSave";
import { settingsSaveStore } from "../../stores/settingsSave";

let expireTimer: ReturnType<typeof setTimeout> | undefined;

/**
 * Esegue un salvataggio e ne mostra l'esito nella conferma unica ("Salvato" per un attimo, o l'errore).
 * Torna `true` se è riuscito.
 */
export async function trackSave(scope: string, op: () => Promise<unknown>): Promise<boolean> {
  clearTimeout(expireTimer);
  settingsSaveStore.started();
  try {
    await op();
    settingsSaveStore.succeeded();
    expireTimer = setTimeout(settingsSaveStore.expired, SAVED_VISIBLE_MS);
    return true;
  } catch (e) {
    report(scope, e);
    settingsSaveStore.failed(errorMessage(e));
    return false;
  }
}

/** Azzera la conferma (all'apertura delle Impostazioni). */
export function resetSaveStatus(): void {
  clearTimeout(expireTimer);
  settingsSaveStore.reset();
}
