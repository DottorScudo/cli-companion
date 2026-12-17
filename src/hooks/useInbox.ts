import { inboxCountByWorkspace, inboxItems, sameInbox } from "../lib/inbox";
import type { InboxItem } from "../lib/inbox";
import { boardsStore } from "../stores/boards";
import { configStore } from "../stores/config";
import { layoutStore } from "../stores/layout";
import { projectsStore } from "../stores/project";
import { allSessions } from "../stores/selectors";
import { runtimeStore } from "../stores/tabRuntime";
import { tabsStore } from "../stores/tabs";
import { visibleWorkspaces, workspacesStore } from "../stores/workspaces";
import { useStores } from "./useStore";

// "In attesa di te" derivato dagli archivi: board, Piano, sessioni aperte e workspace visibili.

const INBOX_STORES = [
  workspacesStore,
  boardsStore,
  projectsStore,
  tabsStore,
  runtimeStore,
  layoutStore,
  configStore,
] as const;

let cache: { deps: unknown[]; items: InboxItem[] } | null = null;

/**
 * Tutte le voci di "In attesa di te", di tutti i workspace visibili. Memoizzata sugli stati degli
 * archivi: i molti lettori (sidebar, sezioni, Home) condividono un solo calcolo per modifica.
 */
export function computeInbox(): InboxItem[] {
  const deps = INBOX_STORES.map((s) => s.getState());
  if (cache && deps.every((d, i) => d === cache!.deps[i])) return cache.items;
  const items = deriveInbox();
  cache = { deps, items };
  return items;
}

function deriveInbox(): InboxItem[] {
  const workspaces = visibleWorkspaces(workspacesStore.getState());
  const tabs = tabsStore.getState();
  const sessions = allSessions(
    layoutStore.getState().layout,
    tabs,
    runtimeStore.getState(),
    workspaces,
    configStore.getState().builtinLaunches,
  ).map((s) => ({
    key: s.key,
    workspaceId: s.workspaceId,
    label: s.label,
    waiting: s.status.icon === "alert",
    worker: s.worker,
  }));
  const projects = projectsStore.getState().views;
  return inboxItems({
    workspaces,
    boards: boardsStore.getState().boards,
    projectProposals: Object.fromEntries(Object.entries(projects).map(([id, view]) => [id, view.proposals])),
    sessions,
    isTabOpen: (key) => tabs.some((t) => t.key === key),
  });
}

/** Voci di "In attesa di te" (stesso array finché non cambia nulla di visibile). */
export function useInbox(): InboxItem[] {
  return useStores(INBOX_STORES, computeInbox, sameInbox);
}

/** Quante voci aspettano l'utente, in tutto e per workspace. */
export function useInboxCounts(): { total: number; byWorkspace: Record<string, number> } {
  return useStores(INBOX_STORES, computeCounts, sameCounts);
}

/** Quante voci aspettano l'utente in un workspace. */
export function useWorkspaceInboxCount(workspaceId: string): number {
  return useInboxCounts().byWorkspace[workspaceId] ?? 0;
}

const countsCache = new WeakMap<InboxItem[], { total: number; byWorkspace: Record<string, number> }>();

function computeCounts(): { total: number; byWorkspace: Record<string, number> } {
  const items = computeInbox();
  let counts = countsCache.get(items);
  if (!counts) {
    counts = { total: items.length, byWorkspace: inboxCountByWorkspace(items) };
    countsCache.set(items, counts);
  }
  return counts;
}

function sameCounts(
  a: { total: number; byWorkspace: Record<string, number> },
  b: { total: number; byWorkspace: Record<string, number> },
): boolean {
  if (a.total !== b.total) return false;
  const keys = Object.keys(a.byWorkspace);
  return keys.length === Object.keys(b.byWorkspace).length && keys.every((k) => a.byWorkspace[k] === b.byWorkspace[k]);
}
