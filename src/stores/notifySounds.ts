// Suoni di notifica personalizzati (Impostazioni → Suoni): quali sono salvati
// e, per ciascuno dei due, la bozza da ascoltare prima di salvarla, l'errore,
// l'operazione in corso e la registrazione. Funzioni pure + archivio.

import { createStore } from "../lib/store.ts";
import type { NotifySoundKind } from "../bindings/NotifySoundKind.ts";
import type { NotifySounds } from "../bindings/NotifySounds.ts";

/** I due suoni, nell'ordine in cui li mostra la pagina. */
export const NOTIFY_SOUND_KINDS: readonly NotifySoundKind[] = ["ding", "attention"];

/** Un suono pronto da salvare: WAV già codificato. */
export interface SoundDraft {
  wav: Uint8Array;
  durationMs: number;
}

export interface SoundSlot {
  draft: SoundDraft | null;
  /** Errore di formato, durata, microfono o salvataggio, mostrato accanto ai controlli. */
  error: string | null;
  /** Decodifica, salvataggio o ripristino in corso. */
  busy: boolean;
  /** Inizio della registrazione in corso (ms), per il conto alla rovescia. */
  recordingSince: number | null;
}

export interface NotifySoundsState {
  sounds: NotifySounds;
  loaded: boolean;
  loadError: string | null;
  slots: Record<NotifySoundKind, SoundSlot>;
}

const EMPTY_SLOT: SoundSlot = { draft: null, error: null, busy: false, recordingSince: null };

export const INITIAL_NOTIFY_SOUNDS: NotifySoundsState = {
  sounds: { ding: null, attention: null },
  loaded: false,
  loadError: null,
  slots: { ding: EMPTY_SLOT, attention: EMPTY_SLOT },
};

function patchSlot(state: NotifySoundsState, kind: NotifySoundKind, patch: Partial<SoundSlot>): NotifySoundsState {
  const slot = state.slots[kind];
  const changed = (Object.keys(patch) as (keyof SoundSlot)[]).some((key) => !Object.is(slot[key], patch[key]));
  if (!changed) return state;
  return { ...state, slots: { ...state.slots, [kind]: { ...slot, ...patch } } };
}

export function soundsLoaded(state: NotifySoundsState, sounds: NotifySounds): NotifySoundsState {
  return { ...state, sounds, loaded: true, loadError: null };
}

export function soundsLoadFailed(state: NotifySoundsState, error: string): NotifySoundsState {
  return state.loadError === error ? state : { ...state, loadError: error };
}

/** Inizia un'operazione su `kind`: toglie l'errore precedente. */
export function slotBusy(state: NotifySoundsState, kind: NotifySoundKind): NotifySoundsState {
  return patchSlot(state, kind, { busy: true, error: null });
}

/** Un'operazione su `kind` è fallita: la bozza e il suono salvato restano quelli di prima. */
export function slotFailed(state: NotifySoundsState, kind: NotifySoundKind, error: string): NotifySoundsState {
  return patchSlot(state, kind, { busy: false, error, recordingSince: null });
}

export function draftReady(state: NotifySoundsState, kind: NotifySoundKind, draft: SoundDraft): NotifySoundsState {
  return patchSlot(state, kind, { draft, busy: false, error: null });
}

export function draftDiscarded(state: NotifySoundsState, kind: NotifySoundKind): NotifySoundsState {
  return patchSlot(state, kind, { draft: null, error: null });
}

/** Salvataggio o ripristino riuscito: i suoni del backend, bozza ed errore tolti. */
export function slotSaved(state: NotifySoundsState, kind: NotifySoundKind, sounds: NotifySounds): NotifySoundsState {
  return patchSlot({ ...state, sounds }, kind, { draft: null, error: null, busy: false });
}

/** Una registrazione alla volta: con un'altra in corso lo stato non cambia. */
export function recordingStarted(state: NotifySoundsState, kind: NotifySoundKind, at: number): NotifySoundsState {
  if (isRecording(state)) return state;
  return patchSlot(state, kind, { recordingSince: at, error: null });
}

export function recordingStopped(state: NotifySoundsState, kind: NotifySoundKind): NotifySoundsState {
  return patchSlot(state, kind, { recordingSince: null });
}

/** C'è una registrazione in corso (in uno qualunque dei due suoni). */
export function isRecording(state: NotifySoundsState): boolean {
  return NOTIFY_SOUND_KINDS.some((kind) => state.slots[kind].recordingSince !== null);
}

export function createNotifySoundsStore() {
  const store = createStore<NotifySoundsState>(INITIAL_NOTIFY_SOUNDS);
  return {
    ...store,
    loaded: (sounds: NotifySounds) => store.update((s) => soundsLoaded(s, sounds)),
    loadFailed: (error: string) => store.update((s) => soundsLoadFailed(s, error)),
    busy: (kind: NotifySoundKind) => store.update((s) => slotBusy(s, kind)),
    failed: (kind: NotifySoundKind, error: string) => store.update((s) => slotFailed(s, kind, error)),
    draftReady: (kind: NotifySoundKind, draft: SoundDraft) => store.update((s) => draftReady(s, kind, draft)),
    draftDiscarded: (kind: NotifySoundKind) => store.update((s) => draftDiscarded(s, kind)),
    saved: (kind: NotifySoundKind, sounds: NotifySounds) => store.update((s) => slotSaved(s, kind, sounds)),
    recordingStarted: (kind: NotifySoundKind, at: number) => store.update((s) => recordingStarted(s, kind, at)),
    recordingStopped: (kind: NotifySoundKind) => store.update((s) => recordingStopped(s, kind)),
  };
}

export const notifySoundsStore = createNotifySoundsStore();
