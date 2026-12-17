// Registrazione dal microfono di un suono di notifica (App › Generale › Suoni):
// una alla volta, si ferma da sola dopo `MAX_SOUND_SECONDS`. Il microfono si
// rilascia sempre: alla fine, a un errore, all'annullamento (pagina chiusa) e
// quando la finestra si chiude.

import type { NotifySoundKind } from "../../lib/tauri";
import { report } from "../../lib/errors";
import { MAX_SOUND_SECONDS, microphoneErrorMessage } from "../../lib/soundClip";
import { notifySoundsStore } from "../../stores/notifySounds";
import { prepareSoundFromRecording } from "./notifySounds";

interface ActiveRecording {
  kind: NotifySoundKind;
  stream: MediaStream;
  recorder: MediaRecorder;
  chunks: Blob[];
  timer: ReturnType<typeof setTimeout>;
  /** Annullata: i dati raccolti si scartano. */
  cancelled: boolean;
}

let active: ActiveRecording | null = null;
/** Una richiesta del microfono in attesa del permesso. */
let requesting = false;
/** Annullata mentre il permesso era in attesa: il microfono ottenuto si rilascia subito. */
let cancelledWhileRequesting = false;

function stopTracks(stream: MediaStream): void {
  for (const track of stream.getTracks()) track.stop();
}

function release(rec: ActiveRecording): void {
  clearTimeout(rec.timer);
  stopTracks(rec.stream);
  window.removeEventListener("pagehide", cancelRecording);
  if (active === rec) active = null;
  notifySoundsStore.recordingStopped(rec.kind);
}

function supported(): boolean {
  return (
    typeof navigator !== "undefined" && !!navigator.mediaDevices?.getUserMedia && typeof MediaRecorder !== "undefined"
  );
}

/** Avvia la registrazione di `kind`. Se il microfono non si può usare, il motivo va accanto al pulsante. */
export async function startRecording(kind: NotifySoundKind): Promise<void> {
  if (active || requesting) return;
  if (!supported()) {
    notifySoundsStore.failed(kind, microphoneErrorMessage("Unsupported"));
    return;
  }
  requesting = true;
  cancelledWhileRequesting = false;
  let stream: MediaStream;
  try {
    stream = await navigator.mediaDevices.getUserMedia({ audio: true });
  } catch (e) {
    notifySoundsStore.failed(kind, microphoneErrorMessage(e instanceof DOMException ? e.name : undefined));
    return;
  } finally {
    requesting = false;
  }
  if (cancelledWhileRequesting) {
    stopTracks(stream);
    return;
  }
  let recorder: MediaRecorder;
  try {
    recorder = new MediaRecorder(stream);
  } catch (e) {
    stopTracks(stream);
    report("avvio della registrazione", e);
    notifySoundsStore.failed(kind, microphoneErrorMessage(undefined));
    return;
  }
  const rec: ActiveRecording = {
    kind,
    stream,
    recorder,
    chunks: [],
    timer: setTimeout(stopRecording, MAX_SOUND_SECONDS * 1000),
    cancelled: false,
  };
  active = rec;
  window.addEventListener("pagehide", cancelRecording);
  recorder.ondataavailable = (e) => {
    if (e.data.size > 0) rec.chunks.push(e.data);
  };
  recorder.onerror = (e) => {
    rec.cancelled = true;
    report("registrazione dal microfono", e);
    release(rec);
    notifySoundsStore.failed(kind, microphoneErrorMessage(undefined));
  };
  recorder.onstop = () => {
    release(rec);
    if (rec.cancelled) return;
    void prepareSoundFromRecording(kind, new Blob(rec.chunks, { type: recorder.mimeType }));
  };
  try {
    recorder.start();
  } catch (e) {
    rec.cancelled = true;
    release(rec);
    report("avvio della registrazione", e);
    notifySoundsStore.failed(kind, microphoneErrorMessage(undefined));
    return;
  }
  notifySoundsStore.recordingStarted(kind, Date.now());
}

/** Ferma la registrazione in corso e ne fa la bozza da ascoltare. */
export function stopRecording(): void {
  if (active && active.recorder.state !== "inactive") active.recorder.stop();
}

/** Annulla la registrazione in corso (pagina chiusa): scarta i dati e rilascia il microfono. */
export function cancelRecording(): void {
  if (requesting) cancelledWhileRequesting = true;
  const rec = active;
  if (!rec) return;
  rec.cancelled = true;
  if (rec.recorder.state !== "inactive") rec.recorder.stop();
  else release(rec);
}
