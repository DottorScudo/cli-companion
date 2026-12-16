import { useCallback, useEffect, useState } from "react";
import { Loader2 } from "lucide-react";
import type { HeadroomSettings } from "../../bindings/HeadroomSettings";
import type { HeadroomStatus } from "../../bindings/HeadroomStatus";
import { openHeadroomDashboard, saveHeadroomSettings } from "../../app/actions/headroom";
import { trackSave } from "../../app/actions/settingsSave";
import { errorMessage } from "../../lib/errors";
import { api } from "../../lib/tauri";
import { useStore } from "../../hooks/useStore";
import { headroomStore } from "../../stores/headroom";
import { Button } from "../ui/button";
import { Input } from "../ui/input";
import { Switch } from "../ui/switch";
import { SettingRow } from "./shared";

/** Agenti › Avanzate: Headroom, il proxy locale che comprime il contesto di Claude Code e Pi. */
export default function HeadroomCard() {
  const settings = useStore(headroomStore, (s) => s.settings);
  const [port, setPort] = useState(String(settings.port));
  const [error, setError] = useState<string | null>(null);
  const [status, setStatus] = useState<HeadroomStatus | null>(null);
  const [executable, setExecutable] = useState(settings.executable);
  const [openaiUpstream, setOpenaiUpstream] = useState(settings.openai_upstream);
  const [checking, setChecking] = useState(false);
  const [starting, setStarting] = useState(false);
  const busy = checking || starting;

  // La porta salvata (o riletta dal backend) vince sul testo in modifica.
  useEffect(() => setPort(String(settings.port)), [settings.port]);

  useEffect(() => setExecutable(settings.executable), [settings.executable]);

  useEffect(() => setOpenaiUpstream(settings.openai_upstream), [settings.openai_upstream]);

  const verify = useCallback(() => {
    setChecking(true);
    api
      .headroomStatus()
      .then(setStatus)
      .catch((e) => setError(errorMessage(e)))
      .finally(() => setChecking(false));
  }, []);

  // Con Headroom acceso si controlla all'apertura e a ogni cambio di porta.
  useEffect(() => {
    if (settings.enabled) verify();
    else setStatus(null);
  }, [settings.enabled, settings.port, verify]);

  const startProxy = () => {
    setStarting(true);
    setError(null);
    api
      .headroomStartProxy()
      .then(setStatus)
      .catch((e) => setError(errorMessage(e)))
      .finally(() => setStarting(false));
  };

  // Il proxy carica il modello e risponde dopo circa un minuto: finché sta partendo si rilegge lo stato.
  const waiting = starting || !!status?.starting;
  useEffect(() => {
    if (!waiting) return;
    const id = setInterval(() => {
      api
        .headroomStatus()
        .then(setStatus)
        .catch(() => {});
    }, 3000);
    return () => clearInterval(id);
  }, [waiting]);

  const save = async (next: HeadroomSettings) => {
    const ok = await trackSave("salvataggio di Headroom", () => saveHeadroomSettings(next));
    if (ok) {
      setError(null);
    } else {
      setPort(String(settings.port));
      setOpenaiUpstream(settings.openai_upstream);
    }
  };

  const commitPort = () => {
    const text = port.trim();
    const value = Number(text);
    if (text === "" || value === settings.port) setPort(String(settings.port));
    else void save({ ...settings, port: value });
  };

  const commitExecutable = () => {
    const value = executable.trim();
    if (value === settings.executable) setExecutable(settings.executable);
    else void save({ ...settings, executable: value });
  };

  const commitOpenaiUpstream = () => {
    const value = openaiUpstream.trim();
    if (value === settings.openai_upstream) setOpenaiUpstream(settings.openai_upstream);
    else void save({ ...settings, openai_upstream: value });
  };

  return (
    <>
      <SettingRow
        title="Proxy Headroom"
        help="Comprime il contesto per Claude Code e Pi: solo per le sessioni su Windows."
      >
        <Switch
          checked={settings.enabled}
          onCheckedChange={(enabled) => void save({ ...settings, enabled })}
          label="Usa Headroom per Claude Code e Pi"
        />
      </SettingRow>

      <SettingRow
        title="Avvia il proxy automaticamente"
        help="L’app lancia headroom proxy e lo ferma all’uscita o quando lo spegni, senza toccare un proxy avviato altrove. Parte in circa un minuto: i worker lo aspettano, i terminali aperti nel frattempo partono senza."
      >
        <Switch
          checked={settings.auto_start}
          onCheckedChange={(auto_start) => void save({ ...settings, auto_start })}
          label="Avvia il proxy automaticamente"
        />
      </SettingRow>

      <SettingRow title="Porta">
        <Input
          id="headroom-port"
          aria-label="Porta di Headroom"
          type="number"
          min={1}
          max={65535}
          value={port}
          onChange={(e) => setPort(e.target.value)}
          onBlur={commitPort}
          onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
          className="h-8 w-28"
        />
      </SettingRow>

      <SettingRow title="Eseguibile" help="Vuoto: headroom, cercato nel PATH.">
        <Input
          id="headroom-executable"
          aria-label="Eseguibile di Headroom"
          value={executable}
          placeholder="headroom"
          onChange={(e) => setExecutable(e.target.value)}
          onBlur={commitExecutable}
          onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
          className="h-8 w-60 max-w-full"
        />
      </SettingRow>

      <SettingRow
        title="Indirizzo OpenAI-compatibile"
        help="Per esempio https://api.deepseek.com per DeepSeek; vuoto = OpenAI. Le sessioni Pi con un provider OpenAI-compatibile allo stesso indirizzo passano dal proxy, che riparte quando lo cambi."
      >
        <Input
          id="headroom-openai-upstream"
          aria-label="Indirizzo OpenAI-compatibile"
          value={openaiUpstream}
          placeholder="https://api.openai.com"
          onChange={(e) => setOpenaiUpstream(e.target.value)}
          onBlur={commitOpenaiUpstream}
          onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
          className="h-8 w-60 max-w-full"
        />
      </SettingRow>

      {error && <p className="whitespace-pre-wrap py-2 text-xs text-destructive">{error}</p>}

      {settings.enabled && (
        <SettingRow
          title="Stato del proxy"
          help="Il log è in logs/headroom-proxy.log nella cartella dati dell’app. Senza avvio automatico avvia il proxy tu: se non risponde, le sessioni partono senza."
        >
          {busy && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
          {status && !busy && <StatusText status={status} />}
          <Button size="sm" variant="outline" disabled={busy} onClick={verify}>
            Verifica
          </Button>
          {status && !status.reachable && !status.starting && (
            <Button size="sm" variant="outline" disabled={busy} onClick={startProxy}>
              Avvia proxy
            </Button>
          )}
          <Button size="sm" variant="outline" onClick={openHeadroomDashboard}>
            Apri dashboard
          </Button>
        </SettingRow>
      )}
    </>
  );
}

function StatusText({ status }: { status: HeadroomStatus }) {
  if (status.starting) return <span>Proxy in avvio su {status.url}… (può richiedere circa un minuto)</span>;
  if (!status.reachable) return <span className="text-muted-foreground">Proxy non raggiungibile</span>;
  return (
    <span>
      {status.managed ? `Proxy avviato dall'app su ${status.url}` : `Proxy esterno in ascolto su ${status.url}`}
    </span>
  );
}
