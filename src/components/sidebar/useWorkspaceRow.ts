import { useCallback } from "react";
import type { BotLaunch, BuiltinLaunch, Launch, Workspace } from "../../lib/tauri";
import { shallowEqual } from "../../lib/store";
import { useStore, useStores } from "../../hooks/useStore";
import { configStore, defaultLaunchFor } from "../../stores/config";
import { layoutStore, viewWorkspaceId } from "../../stores/layout";
import { navStore } from "../../stores/nav";
import { manualFirst, sameSidebarTerminals, sidebarTerminals } from "../../stores/selectors";
import type { SidebarTerminal } from "../../stores/selectors";
import { runtimeStore } from "../../stores/tabRuntime";
import { tabsStore } from "../../stores/tabs";
import { workspacesStore } from "../../stores/workspaces";
import { rowView, sidebarStore } from "./sidebarState";
import type { SidebarState } from "./sidebarState";

// Selezioni di una riga: ciascuna legge solo ciò che le serve e restituisce
// un valore stabile finché quello non cambia, così la riga non si ridisegna
// per i cambiamenti delle altre.

const TERMINAL_STORES = [layoutStore, tabsStore, runtimeStore, workspacesStore, configStore] as const;
const PLACE_STORES = [layoutStore, navStore] as const;

/** Flag di interfaccia della riga (rinomina, conferme, trascinamento). */
export function useRowView(id: string) {
  const select = useCallback((s: SidebarState) => rowView(s, id), [id]);
  return useStore(sidebarStore, select, shallowEqual);
}

/** Il workspace è aperto nell'albero della sidebar. */
export function useRowExpanded(id: string): boolean {
  return useStore(navStore, (s) => s.expanded.includes(id));
}

/** Sessioni del workspace: prima quelle dell'utente, poi i worker, ciascun gruppo nell'ordine della griglia. */
export function useRowSessions(id: string): SidebarTerminal[] {
  const compute = useCallback(() => {
    const { builtinLaunches } = configStore.getState();
    return manualFirst(
      sidebarTerminals(
        id,
        layoutStore.getState().layout,
        tabsStore.getState(),
        runtimeStore.getState(),
        workspacesStore.getState().list,
        builtinLaunches,
      ),
    );
  }, [id]);
  return useStores(TERMINAL_STORES, compute, sameSidebarTerminals);
}

/**
 * Dove si trova l'utente rispetto a questo workspace: `null` se è altrove, `"sessions"` se ne guarda le
 * sessioni, `"other"` se è sul workspace ma in un'altra sezione (Task, Codice).
 */
export function useRowPlace(id: string): "sessions" | "other" | null {
  const compute = useCallback(() => {
    const nav = navStore.getState();
    if (nav.view !== "workspace" || viewWorkspaceId(layoutStore.getState()) !== id) return null;
    return nav.section === "sessions" ? "sessions" : "other";
  }, [id]);
  return useStores(PLACE_STORES, compute);
}

/** Avvio predefinito del workspace (proprio, altrimenti globale); undefined = shell vuota. */
export function useDefaultLaunch(ws: Workspace): Launch | BuiltinLaunch | BotLaunch | undefined {
  return useStore(configStore, (s) => defaultLaunchFor(s, ws));
}
