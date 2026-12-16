import { useEffect } from "react";
import { cancelRecording } from "../../app/actions/soundRecording";
import { MAX_SOUND_SECONDS } from "../../lib/soundClip";
import { useStore } from "../../hooks/useStore";
import { NOTIFY_SOUND_KINDS, notifySoundsStore } from "../../stores/notifySounds";
import SoundCard from "./SoundCard";
import { SettingsPage } from "./shared";

/** Generale › Suoni: i due suoni di notifica dell'app, ciascuno sostituibile con uno dell'utente. */
export default function SoundsPage() {
  const loadError = useStore(notifySoundsStore, (s) => s.loadError);

  // Lasciando la pagina una registrazione in corso si annulla e il microfono si rilascia.
  useEffect(() => cancelRecording, []);

  return (
    <SettingsPage
      title="Suoni"
      description={`Sostituisci i suoni di notifica con un file audio o una registrazione dal microfono, di al massimo ${MAX_SOUND_SECONDS} secondi.`}
    >
      {loadError && <p className="text-xs text-destructive">Suoni personalizzati non letti: {loadError}</p>}
      {NOTIFY_SOUND_KINDS.map((kind) => (
        <SoundCard key={kind} kind={kind} />
      ))}
    </SettingsPage>
  );
}
