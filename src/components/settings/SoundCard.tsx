import { useEffect, useRef, useState } from "react";
import type { ChangeEvent } from "react";
import { Loader2, Mic, Play, RotateCcw, Save, Square, Upload, X } from "lucide-react";
import type { NotifySoundKind } from "../../lib/tauri";
import {
  discardDraft,
  listenSound,
  prepareSoundFromFile,
  previewDraft,
  resetSound,
  saveDraft,
} from "../../app/actions/notifySounds";
import { startRecording, stopRecording } from "../../app/actions/soundRecording";
import { SOUND_FILE_ACCEPT, formatSeconds, recordingSecondsLeft } from "../../lib/soundClip";
import { useStore } from "../../hooks/useStore";
import { isRecording, notifySoundsStore } from "../../stores/notifySounds";
import { Button } from "../ui/button";
import { Section } from "./shared";

/** Ogni quanto si aggiorna il conto alla rovescia della registrazione. */
const COUNTDOWN_TICK_MS = 200;

const TEXTS: Record<NotifySoundKind, { title: string; help: string }> = {
  ding: { title: "Fine lavoro", help: "Suona quando un agente ha finito." },
  attention: { title: "Serve una risposta", help: "Suona quando un agente aspetta una tua risposta." },
};

/** L'ora corrente, aggiornata finché `active`: serve al conto alla rovescia. */
function useNow(active: boolean): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!active) return;
    const tick = () => setNow(Date.now());
    tick();
    const id = setInterval(tick, COUNTDOWN_TICK_MS);
    return () => clearInterval(id);
  }, [active]);
  return now;
}

/** Un suono di notifica: stato, ascolto, caricamento, registrazione, bozza e ripristino. */
export default function SoundCard({ kind }: { kind: NotifySoundKind }) {
  const slot = useStore(notifySoundsStore, (s) => s.slots[kind]);
  const custom = useStore(notifySoundsStore, (s) => s.sounds[kind]);
  const someoneRecording = useStore(notifySoundsStore, isRecording);
  const fileInput = useRef<HTMLInputElement>(null);
  const recording = slot.recordingSince !== null;
  const now = useNow(recording);
  const texts = TEXTS[kind];
  const errorId = `notify-sound-${kind}-error`;
  const locked = slot.busy || (someoneRecording && !recording);

  const onFile = (e: ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    // Svuota la scelta: lo stesso file si può riscegliere dopo un errore.
    e.target.value = "";
    if (file) void prepareSoundFromFile(kind, file);
  };

  return (
    <Section>
      <div className="flex items-baseline justify-between gap-2">
        <div>
          <p className="text-xs font-semibold">{texts.title}</p>
          <p className="text-[11px] text-muted-foreground">{texts.help}</p>
        </div>
        <span className="text-[11px] text-muted-foreground">
          {custom ? `Personalizzato · ${formatSeconds(custom.duration_ms / 1000)}` : "Predefinito"}
        </span>
      </div>

      <div
        role="group"
        aria-label={texts.title}
        className="flex flex-wrap gap-2"
        aria-describedby={slot.error ? errorId : undefined}
      >
        <Button size="sm" variant="outline" onClick={() => listenSound(kind)}>
          <Play />
          Ascolta
        </Button>
        <Button size="sm" variant="outline" disabled={locked || recording} onClick={() => fileInput.current?.click()}>
          <Upload />
          Carica file…
        </Button>
        <input
          ref={fileInput}
          type="file"
          accept={SOUND_FILE_ACCEPT}
          className="hidden"
          tabIndex={-1}
          aria-hidden="true"
          onChange={onFile}
        />
        {recording ? (
          <Button size="sm" variant="destructive" onClick={stopRecording}>
            <Square />
            Ferma ({recordingSecondsLeft(slot.recordingSince ?? now, now)} s)
          </Button>
        ) : (
          <Button size="sm" variant="outline" disabled={locked} onClick={() => void startRecording(kind)}>
            <Mic />
            Registra
          </Button>
        )}
        <Button
          size="sm"
          variant="outline"
          disabled={locked || recording || !custom}
          onClick={() => void resetSound(kind)}
        >
          <RotateCcw />
          Ripristina predefinito
        </Button>
        {slot.busy && <Loader2 className="h-4 w-4 animate-spin self-center" aria-label="Operazione in corso" />}
      </div>

      {slot.draft && (
        <div className="flex flex-wrap items-center gap-2 rounded-md border bg-muted/40 p-2">
          <span className="text-[12px]">Nuovo suono · {formatSeconds(slot.draft.durationMs / 1000)}</span>
          <Button size="sm" variant="outline" onClick={() => void previewDraft(kind)}>
            <Play />
            Ascolta anteprima
          </Button>
          <Button size="sm" disabled={slot.busy} onClick={() => void saveDraft(kind)}>
            <Save />
            Salva
          </Button>
          <Button size="sm" variant="ghost" disabled={slot.busy} onClick={() => discardDraft(kind)}>
            <X />
            Scarta
          </Button>
        </div>
      )}

      {slot.error && (
        <p id={errorId} role="alert" className="whitespace-pre-wrap text-xs text-destructive">
          {slot.error}
        </p>
      )}
    </Section>
  );
}
