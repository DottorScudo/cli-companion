// Il Progetto dei workspace: caricamento dal backend e memorizzazione nell'archivio.

import { api } from "../lib/tauri";
import type { ProjectView } from "../lib/project";
import { projectsStore } from "../stores/project";

/** Memorizza un progetto (risposta di un comando o evento `project-update`). */
export function storeProject(view: ProjectView): void {
  projectsStore.store(view);
}

/** Caricamento (o ricaricamento) del progetto di un workspace; l'errore si mostra solo nella vista Progetto. */
export function loadProject(workspaceId: string): void {
  api
    .projectGet(workspaceId)
    .then((view) => {
      storeProject(view);
      projectsStore.clearError(workspaceId);
    })
    .catch((e) => projectsStore.setError(workspaceId, String(e)));
}
