// Stato della coda nell'interfaccia: la scheda aperta della sezione Task (Coda, Bacheca, Piano) e l'overlay
// sulla chat, aperto o ridotto a pillola. Si ricordano in localStorage (lo storage è iniettato). Ogni
// transizione ritorna lo stesso stato se non cambia nulla.

import { browserStorage } from "../lib/browserStorage.ts";
import { createStore } from "../lib/store.ts";
import { DEFAULT_TASKS_VIEW, isTasksView } from "../lib/taskViews.ts";
import type { TasksView } from "../lib/taskViews.ts";

export interface QueueUiState {
  /** Scheda della sezione Task. */
  view: TasksView;
  /** L'overlay sulla chat è aperto (altrimenti è la pillola). */
  overlayOpen: boolean;
}

export const INITIAL_QUEUE_UI: QueueUiState = { view: DEFAULT_TASKS_VIEW, overlayOpen: true };

/** Chiave di localStorage: `{ view, overlayOpen }`. */
export const QUEUE_UI_STORAGE_KEY = "cli-companion.queue-ui";

/** Parte minima di `Storage` che serve qui. */
export interface StorageLike {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}

export function setView(s: QueueUiState, view: TasksView): QueueUiState {
  return s.view === view ? s : { ...s, view };
}

export function setOverlayOpen(s: QueueUiState, open: boolean): QueueUiState {
  return s.overlayOpen === open ? s : { ...s, overlayOpen: open };
}

/** Stato salvato, validato: ciò che manca o è sconosciuto torna a quello iniziale. */
export function parseQueueUi(raw: unknown): QueueUiState {
  if (typeof raw !== "object" || raw === null || Array.isArray(raw)) return INITIAL_QUEUE_UI;
  const r = raw as Record<string, unknown>;
  return {
    view: isTasksView(r.view) ? r.view : INITIAL_QUEUE_UI.view,
    overlayOpen: typeof r.overlayOpen === "boolean" ? r.overlayOpen : INITIAL_QUEUE_UI.overlayOpen,
  };
}

/** Legge lo stato salvato; storage assente, vuoto o illeggibile = stato iniziale. */
export function readQueueUi(storage: StorageLike | null | undefined): QueueUiState {
  try {
    const raw = storage?.getItem(QUEUE_UI_STORAGE_KEY);
    return raw ? parseQueueUi(JSON.parse(raw)) : INITIAL_QUEUE_UI;
  } catch {
    return INITIAL_QUEUE_UI;
  }
}

/** Salva lo stato; gli errori di storage sono ignorati (finestra privata, quota). */
export function writeQueueUi(storage: StorageLike | null | undefined, state: QueueUiState): void {
  try {
    storage?.setItem(QUEUE_UI_STORAGE_KEY, JSON.stringify(state));
  } catch {
    // Storage non disponibile: la scelta vale solo fino alla chiusura dell'app.
  }
}

export function createQueueStore(storage?: StorageLike | null) {
  const store = createStore<QueueUiState>(readQueueUi(storage));
  const change = (fn: (s: QueueUiState) => QueueUiState) =>
    store.update((s) => {
      const next = fn(s);
      if (next !== s) writeQueueUi(storage, next);
      return next;
    });
  return {
    ...store,
    setView: (view: TasksView) => change((s) => setView(s, view)),
    setOverlayOpen: (open: boolean) => change((s) => setOverlayOpen(s, open)),
  };
}

export const queueStore = createQueueStore(browserStorage());
