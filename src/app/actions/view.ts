// Navigazione: Home, In attesa di te, workspace e sue sezioni, terminale a fuoco, palette dei comandi e
// avviso della sidebar. Funzioni di modulo (stabili): leggono lo stato dagli archivi con `getState()`,
// nessuna copia in ref.

import { activePaneId, focusTab, selectGroup, toggleMaximize } from "../../lib/layout";
import { hasGroup, layoutStore, shownLayout, viewWorkspaceId } from "../../stores/layout";
import { navStore, sessionsInView } from "../../stores/nav";
import type { CodeTab, WorkspaceSection } from "../../stores/nav";
import { tabsStore } from "../../stores/tabs";
import { uiStore } from "../../stores/ui";
import type { TasksManagerIntent } from "../../components/tasks/TasksManager";
import { loadBoard } from "../boards";

/** Durata dell'avviso temporaneo nella sidebar. */
const NOTICE_MS = 6000;

let noticeTimer: ReturnType<typeof setTimeout> | undefined;

/** Avviso temporaneo nella sidebar. */
export function showNotice(text: string): void {
  uiStore.setNotice(text);
  clearTimeout(noticeTimer);
  noticeTimer = setTimeout(() => uiStore.setNotice(null), NOTICE_MS);
}

/**
 * Un terminale messo a fuoco (o appena aperto) riporta alle sessioni del suo workspace: la sezione
 * Sessioni si apre e il focus "senza gruppo" decade.
 */
export function showTerminalsOf(owner: string | undefined): void {
  if (owner) navStore.expand(owner);
  navStore.showWorkspace("sessions");
  layoutStore.focusWorkspace(null);
}

/**
 * Un tab messo a fuoco da sidebar, Home, In attesa di te, sezione Task o notifica: torna alle
 * sessioni del suo workspace (la chiave del tab è l'id di sessione del worker).
 */
export function focusTerminal(key: string): void {
  // Tab chiuso nel frattempo: niente da mettere a fuoco, la vista resta com'è.
  const tab = tabsStore.get(key);
  if (!tab) return;
  showTerminalsOf(tab.workspaceId);
  layoutStore.apply((l) => focusTab(l, key));
}

/**
 * Seleziona un workspace senza cambiare vista. Uno senza terminali non ha un gruppo: lo si
 * "mostra" comunque (le sue sezioni Task e Codice ci sono anche senza sessioni).
 */
export function selectWorkspace(id: string): void {
  layoutStore.focusWorkspace(hasGroup(layoutStore.getState().layout, id) ? null : id);
  layoutStore.apply((l) => selectGroup(l, id));
}

/** Apre un workspace (sulla sezione data, altrimenti su quella aperta l'ultima volta) e lo apre nella sidebar. */
export function openWorkspace(id: string, section?: WorkspaceSection): void {
  selectWorkspace(id);
  navStore.expand(id);
  navStore.showWorkspace(section);
  if (section === "tasks") loadBoard(id);
}

/** Apre una sezione del workspace mostrato. */
export function openSection(section: WorkspaceSection): void {
  const id = viewWorkspaceId(layoutStore.getState());
  if (id) openWorkspace(id, section);
}

export function setCodeTab(tab: CodeTab): void {
  navStore.setCodeTab(tab);
}

export function goHome(): void {
  navStore.goHome();
}

/** "In attesa di te", con il filtro di un workspace se dato. */
export function goInbox(filter?: string | null): void {
  navStore.goInbox(filter);
}

export function setInboxFilter(id: string | null): void {
  navStore.setInboxFilter(id);
}

/** Apre o chiude un workspace nell'albero della sidebar. */
export function toggleExpanded(id: string): void {
  navStore.toggleExpanded(id);
}

/**
 * Apre la sezione Task di un workspace (lo seleziona se non è quello mostrato), con un'eventuale
 * richiesta (dettaglio di un task, "Nuovo task"). Solo stato: i terminali restano montati.
 */
export function openManager(id: string, intent?: Omit<TasksManagerIntent, "nonce">): void {
  openWorkspace(id, "tasks");
  uiStore.requestManager(intent);
}

/** Ctrl+Maiusc+B: apre la sezione Task, o torna alle Sessioni se è già aperta. */
export function toggleManager(id: string): void {
  const nav = navStore.getState();
  if (viewWorkspaceId(layoutStore.getState()) === id && nav.view === "workspace" && nav.section === "tasks") {
    navStore.showWorkspace("sessions");
    return;
  }
  openManager(id);
}

/**
 * Ctrl+Maiusc+M: massimizza/ripristina il pannello attivo, solo con le sessioni in vista.
 * Workspace mostrato senza terminali: nessun pannello.
 */
export function toggleMaximizeActivePane(): void {
  if (!sessionsInView(navStore.getState())) return;
  const id = activePaneId(shownLayout(layoutStore.getState()));
  if (id) layoutStore.apply((l) => toggleMaximize(l, id));
}

/** Palette dei comandi: si apre dal campo "Cerca o esegui un comando" della barra del titolo. */
export function openPalette(): void {
  uiStore.setPaletteOpen(true);
}

export function closePalette(): void {
  uiStore.setPaletteOpen(false);
}
