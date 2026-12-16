// Suoni di notifica personalizzati: caricamento all'avvio, preparazione di una
// bozza da file o da registrazione, anteprima, salvataggio e ripristino. Qui
// l'I/O (comandi, decodifica con Web Audio); le regole stanno in
// `lib/soundClip.ts`, lo stato della pagina in `stores/notifySounds.ts`, la
// riproduzione in `lib/notifySound.ts`.

import { api } from "../../lib/tauri";
import type { NotifySoundKind, NotifySounds } from "../../lib/tauri";
import { errorMessage, ignoreError, report } from "../../lib/errors";
import { playBuffer, playNotifySound, setCustomSound } from "../../lib/notifySound";
import {
  SOUND_SAMPLE_RATE,
  UNDECODABLE_FILE,
  clipToMax,
  downmix,
  durationError,
  encodeWav,
  fileSizeError,
} from "../../lib/soundClip";
import { NOTIFY_SOUND_KINDS, notifySoundsStore } from "../../stores/notifySounds";
import type { SoundDraft } from "../../stores/notifySounds";

const UNREADABLE_RECORDING = "La registrazione non è leggibile: riprova.";

/**
 * Decodifica un audio e lo ricampiona a `SOUND_SAMPLE_RATE`. Un contesto
 * offline non apre il dispositivo d'uscita (nessun vincolo di autoplay).
 * `decodeAudioData` stacca il buffer che riceve: chi chiama passa una copia
 * se gli serve ancora.
 */
function decode(bytes: ArrayBuffer): Promise<AudioBuffer> {
  return new OfflineAudioContext(1, 1, SOUND_SAMPLE_RATE).decodeAudioData(bytes);
}

function copyOf(bytes: Uint8Array): ArrayBuffer {
  return bytes.slice().buffer;
}

function channelsOf(buffer: AudioBuffer): Float32Array[] {
  return Array.from({ length: buffer.numberOfChannels }, (_, i) => buffer.getChannelData(i));
}

function draftOf(samples: Float32Array): SoundDraft {
  return {
    wav: encodeWav(samples, SOUND_SAMPLE_RATE),
    durationMs: Math.round((samples.length / SOUND_SAMPLE_RATE) * 1000),
  };
}

/** Il suono salvato di `kind` nel lettore: decodificato se personalizzato, altrimenti il predefinito. */
async function installSaved(kind: NotifySoundKind, sounds: NotifySounds): Promise<void> {
  if (sounds[kind] === null) {
    setCustomSound(kind, null);
    return;
  }
  try {
    setCustomSound(kind, await decode(await api.notifySoundRead(kind)));
  } catch (e) {
    // Il backend ha già scritto il motivo nel log: si suona il predefinito.
    setCustomSound(kind, null);
    ignoreError("un suono personalizzato illeggibile vale come quello predefinito")(e);
  }
}

/** All'avvio: quali suoni sono personalizzati, e i loro buffer pronti da suonare. */
export async function loadNotifySounds(): Promise<void> {
  let sounds: NotifySounds;
  try {
    sounds = await api.notifySoundsGet();
  } catch (e) {
    notifySoundsStore.loadFailed(errorMessage(e));
    report("caricamento dei suoni di notifica", e, { notify: true });
    return;
  }
  notifySoundsStore.loaded(sounds);
  await Promise.all(NOTIFY_SOUND_KINDS.map((kind) => installSaved(kind, sounds)));
}

/** Prepara la bozza di `kind` da un file scelto: deve decodificarsi e durare al più 8 secondi. */
export async function prepareSoundFromFile(kind: NotifySoundKind, file: File): Promise<void> {
  const sizeError = fileSizeError(file.size);
  if (sizeError) {
    notifySoundsStore.failed(kind, sizeError);
    return;
  }
  notifySoundsStore.busy(kind);
  let buffer: AudioBuffer;
  try {
    buffer = await decode(await file.arrayBuffer());
  } catch {
    // Il motivo per l'utente è uno solo: il formato non è leggibile.
    notifySoundsStore.failed(kind, UNDECODABLE_FILE);
    return;
  }
  const tooLong = durationError(buffer.duration);
  if (tooLong) {
    notifySoundsStore.failed(kind, tooLong);
    return;
  }
  notifySoundsStore.draftReady(kind, draftOf(downmix(channelsOf(buffer))));
}

/** Prepara la bozza di `kind` da una registrazione, tagliata a 8 secondi. */
export async function prepareSoundFromRecording(kind: NotifySoundKind, recording: Blob): Promise<void> {
  notifySoundsStore.busy(kind);
  let buffer: AudioBuffer;
  try {
    buffer = await decode(await recording.arrayBuffer());
  } catch {
    notifySoundsStore.failed(kind, UNREADABLE_RECORDING);
    return;
  }
  const samples = clipToMax(downmix(channelsOf(buffer)), SOUND_SAMPLE_RATE);
  const empty = durationError(samples.length / SOUND_SAMPLE_RATE);
  if (empty) {
    notifySoundsStore.failed(kind, empty);
    return;
  }
  notifySoundsStore.draftReady(kind, draftOf(samples));
}

/** Ascolta la bozza di `kind`, prima di salvarla. */
export async function previewDraft(kind: NotifySoundKind): Promise<void> {
  const draft = notifySoundsStore.getState().slots[kind].draft;
  if (!draft) return;
  try {
    playBuffer(await decode(copyOf(draft.wav)));
  } catch (e) {
    report("anteprima del suono", e, { notify: true });
  }
}

/** Ascolta il suono attuale di `kind` (personalizzato o predefinito). */
export function listenSound(kind: NotifySoundKind): void {
  playNotifySound(kind);
}

export function discardDraft(kind: NotifySoundKind): void {
  notifySoundsStore.draftDiscarded(kind);
}

/** Salva la bozza di `kind`: da qui le notifiche di quel tipo la suonano. */
export async function saveDraft(kind: NotifySoundKind): Promise<void> {
  const draft = notifySoundsStore.getState().slots[kind].draft;
  if (!draft) return;
  notifySoundsStore.busy(kind);
  try {
    const buffer = await decode(copyOf(draft.wav));
    const sounds = await api.notifySoundSet(kind, draft.wav);
    setCustomSound(kind, sounds[kind] === null ? null : buffer);
    notifySoundsStore.saved(kind, sounds);
  } catch (e) {
    notifySoundsStore.failed(kind, errorMessage(e));
  }
}

/** Torna al suono predefinito di `kind` (il backend cancella il file). */
export async function resetSound(kind: NotifySoundKind): Promise<void> {
  notifySoundsStore.busy(kind);
  try {
    const sounds = await api.notifySoundReset(kind);
    setCustomSound(kind, null);
    notifySoundsStore.saved(kind, sounds);
  } catch (e) {
    notifySoundsStore.failed(kind, errorMessage(e));
  }
}
