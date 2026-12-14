import { useEffect, useRef } from "react";
import { loadProject, storeProject } from "../app/project";
import type { ProjectProposal } from "../lib/project";
import type { Workspace } from "../lib/tauri";
import { projectsStore } from "../stores/project";
import { workspacesStore } from "../stores/workspaces";
import { useStore } from "./useStore";
import { useTauriEvent } from "./useTauriEvent";

/**
 * Il Progetto dei workspace che lo hanno acceso, nell'archivio `projectsStore`: caricamento quando si accende (e
 * all'avvio) e aggiornamenti dall'evento `project-update`. Per i workspace che non lo usano non si legge nulla:
 * l'interfaccia resta com'è.
 */
export function useProjectSync() {
  const workspaces = useStore(workspacesStore, (s) => s.list);

  // Chi è già stato richiesto; si dimentica quando il Progetto si spegne, così riaccenderlo ricarica.
  const requestedRef = useRef(new Set<string>());
  useEffect(() => {
    const requested = requestedRef.current;
    for (const w of workspaces) {
      if (w.project_enabled !== true) {
        requested.delete(w.id);
      } else if (!requested.has(w.id)) {
        requested.add(w.id);
        loadProject(w.id);
      }
    }
  }, [workspaces]);

  useTauriEvent("project-update", storeProject);
}

const NO_PROPOSALS: readonly ProjectProposal[] = [];

/** Le proposte di progetto in attesa: sempre vuote con il Progetto spento nel workspace. */
export function useProjectProposals(workspace: Pick<Workspace, "id" | "project_enabled">): readonly ProjectProposal[] {
  const { view } = useProjectOf(workspace.id);
  return workspace.project_enabled === true && view ? view.proposals : NO_PROPOSALS;
}

/** Il Progetto (e l'eventuale errore di caricamento) di un workspace. */
export function useProjectOf(workspaceId: string) {
  const view = useStore(projectsStore, (s) => s.views[workspaceId]);
  const error = useStore(projectsStore, (s) => s.errors[workspaceId]);
  return { view: view ?? null, error: error ?? null };
}
