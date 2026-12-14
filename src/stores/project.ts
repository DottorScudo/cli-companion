// Il Progetto di ogni workspace (vista Progetto, "Serve a te", chip degli
// obiettivi) e gli errori di caricamento, mostrati solo nella vista Progetto.

import { createStore } from "../lib/store.ts";
import type { ProjectView } from "../lib/project.ts";

export interface ProjectsState {
  views: Readonly<Record<string, ProjectView>>;
  errors: Readonly<Record<string, string>>;
}

export const INITIAL_PROJECTS: ProjectsState = { views: {}, errors: {} };

const has = (record: object, key: string): boolean => Object.prototype.hasOwnProperty.call(record, key);

/**
 * Memorizza un progetto. Uno più vecchio di quello noto (`updated_at`) non lo sostituisce: la risposta di un
 * comando può arrivare dopo l'evento `project-update` di una modifica più recente. Uguale e identico non notifica.
 */
export function storeProject(s: ProjectsState, view: ProjectView): ProjectsState {
  const current = s.views[view.workspace_id];
  if (current && view.updated_at < current.updated_at) return s;
  if (current && view.updated_at === current.updated_at && view.enabled === current.enabled) return s;
  return { ...s, views: { ...s.views, [view.workspace_id]: view } };
}

export function setProjectError(s: ProjectsState, workspaceId: string, message: string): ProjectsState {
  return s.errors[workspaceId] === message ? s : { ...s, errors: { ...s.errors, [workspaceId]: message } };
}

export function clearProjectError(s: ProjectsState, workspaceId: string): ProjectsState {
  if (!has(s.errors, workspaceId)) return s;
  const { [workspaceId]: _removed, ...rest } = s.errors;
  return { ...s, errors: rest };
}

export function createProjectsStore() {
  const store = createStore<ProjectsState>(INITIAL_PROJECTS);
  return {
    ...store,
    store: (view: ProjectView) => store.update((s) => storeProject(s, view)),
    setError: (workspaceId: string, message: string) => store.update((s) => setProjectError(s, workspaceId, message)),
    clearError: (workspaceId: string) => store.update((s) => clearProjectError(s, workspaceId)),
  };
}

export const projectsStore = createProjectsStore();
