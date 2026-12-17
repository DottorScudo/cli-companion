import { useEffect } from "react";
import { cancelRecording } from "../../app/actions/soundRecording";
import { MAX_SOUND_SECONDS } from "../../lib/soundClip";
import { useStore } from "../../hooks/useStore";
import { NOTIFY_SOUND_KINDS, notifySoundsStore } from "../../stores/notifySounds";
import NotifySoundRow from "./NotifySoundRow";
import { SettingsGroup } from "./shared";

/** App › Generale › Suoni: i due suoni di notifica dell'app, ciascuno sostituibile con uno dell'utente. */
export default function NotifySoundsSection() {
  const loadError = useStore(notifySoundsStore, (s) => s.loadError);

  // Lasciando la pagina (o chiudendo le Impostazioni) una registrazione in corso si annulla e il microfono si rilascia.
  useEffect(() => cancelRecording, []);

  return (
    <>
      <SettingsGroup>Suoni</SettingsGroup>
      <p className="max-w-[58ch] text-[12px] text-muted-foreground">
        Un file audio (WAV, MP3, OGG, M4A) si usa appena lo scegli; una registrazione dal microfono la ascolti e poi la
        confermi. Al massimo {MAX_SOUND_SECONDS} secondi.
      </p>
      {loadError && <p className="mt-1 text-xs text-destructive">Suoni personalizzati non letti: {loadError}</p>}
      {NOTIFY_SOUND_KINDS.map((kind) => (
        <NotifySoundRow key={kind} kind={kind} />
      ))}
    </>
  );
}
