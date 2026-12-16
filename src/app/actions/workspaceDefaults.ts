// Predefiniti dei nuovi workspace: lettura e salvataggio. Lo stato sta in
// `stores/workspaceDefaults.ts`; qui l'I/O col backend.

import { api } from "../../lib/tauri";
import type { Delivery } from "../../bindings/Delivery";
import type { PermissionMode } from "../../bindings/PermissionMode";
import { report } from "../../lib/errors";
import { workspaceDefaultsStore } from "../../stores/workspaceDefaults";

/** Legge i predefiniti; l'errore resta nello stato, per la pagina. */
export function loadWorkspaceDefaults(): Promise<void> {
  return api
    .getWorkspaceDefaults()
    .then((d) => workspaceDefaultsStore.loaded(d))
    .catch((e) => {
      workspaceDefaultsStore.failed(String(e));
      report("caricamento dei predefiniti dei nuovi workspace", e);
    });
}

/** Salva il livello dei permessi; rifiuta con l'errore del backend. */
export async function saveDefaultWorkerPermission(mode: PermissionMode): Promise<void> {
  workspaceDefaultsStore.loaded(await api.setDefaultWorkerPermission(mode));
}

/** Salva la consegna; rifiuta con l'errore del backend. */
export async function saveDefaultDelivery(delivery: Delivery): Promise<void> {
  workspaceDefaultsStore.loaded(await api.setDefaultDelivery(delivery));
}
