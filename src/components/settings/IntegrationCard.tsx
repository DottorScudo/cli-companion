import { useState } from "react";
import { Button } from "../ui/button";
import { Switch } from "../ui/switch";
import {
  disableImpactOf,
  installPackage,
  removeFromEnvironments,
  removePackage,
  setDefaultIntegration,
  setIntegrationEnabled,
} from "../../app/actions/integrations";
import { trackSave } from "../../app/actions/settingsSave";
import { agentRowKey } from "../../lib/agents";
import { errorMessage } from "../../lib/errors";
import { disableImpactLines, removableEnvs } from "../../lib/integrations";
import type { EnvAction } from "../../lib/integrations";
import type { IntegrationInfo } from "../../lib/tauri";
import IntegrationEnvRow from "./IntegrationEnvRow";
import { Pill, Section } from "./shared";

/** Chiave di "operazione in corso" per ciò che non riguarda un solo ambiente. */
const CARD_BUSY_KEY = "card";

/** Un agente: attivo, predefinito e, per ogni ambiente, installa o aggiorna il pacchetto. */
export default function IntegrationCard({ info }: { info: IntegrationInfo }) {
  const [busyKey, setBusyKey] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [log, setLog] = useState<string | null>(null);
  // Righe della conferma di disattivazione (null = nessuna conferma aperta).
  const [confirming, setConfirming] = useState<string[] | null>(null);

  /** Installazione e rimozione del pacchetto: azioni con un esito da leggere, non impostazioni. */
  const runAction = async (key: string, operation: () => Promise<string | void>) => {
    setBusyKey(key);
    setError(null);
    setLog(null);
    try {
      const out = await operation();
      if (out) setLog(out);
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusyKey(null);
    }
  };

  /** Attivo e predefinito sono impostazioni: salvano al cambio, con la conferma unica. */
  const runSetting = async (operation: () => Promise<unknown>) => {
    setBusyKey(CARD_BUSY_KEY);
    setError(null);
    setLog(null);
    await trackSave("salvataggio dell’agente", operation);
    setBusyKey(null);
  };

  const changeEnabled = (enabled: boolean) => {
    if (!enabled) {
      const lines = disableImpactLines(info.name, disableImpactOf(info.id));
      if (lines.length > 0) {
        setError(null);
        setConfirming(lines);
        return;
      }
    }
    void runSetting(() => setIntegrationEnabled(info.id, enabled));
  };

  const confirmDisable = () => {
    setConfirming(null);
    void runSetting(() => setIntegrationEnabled(info.id, false));
  };

  const runEnvAction = (key: string, envKey: string, action: EnvAction) =>
    runAction(key, () => (action === "remove" ? removePackage(info.id, envKey) : installPackage(info.id, envKey)));

  const removable = removableEnvs(info);
  const idle = busyKey === null;

  return (
    <Section className="gap-2.5">
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
        <h3 className="min-w-0 truncate text-[13px] font-semibold">{info.name}</h3>
        {info.is_default ? (
          <Pill>Predefinito</Pill>
        ) : (
          info.enabled && (
            <Button
              size="sm"
              variant="ghost"
              className="h-6 px-2 text-[11px]"
              disabled={!idle}
              onClick={() => void runSetting(() => setDefaultIntegration(info.id))}
            >
              Rendi predefinito
            </Button>
          )
        )}
        <span className="ml-auto flex items-center gap-2 text-xs text-muted-foreground">
          {info.enabled ? "Attivo" : "Spento"}
          <Switch
            checked={info.enabled}
            disabled={!idle}
            onCheckedChange={changeEnabled}
            label={`Attiva ${info.name}`}
          />
        </span>
      </div>

      {info.enabled && (
        <div className="flex flex-col gap-1.5">
          {info.envs.map((env) => {
            const key = agentRowKey(env.status);
            return (
              <IntegrationEnvRow
                key={key}
                env={env}
                integrationEnabled={info.enabled}
                busy={busyKey === key}
                disabled={!idle}
                onAction={(action) => void runEnvAction(key, env.status.env_key, action)}
              />
            );
          })}
        </div>
      )}

      {!info.enabled && (
        <div className="flex items-center gap-2">
          <p className="flex-1 text-[11px] text-muted-foreground">
            Spento: non compare negli avvii, nei task e nei worker e non viene aggiornato. Il pacchetto già installato
            resta negli ambienti.
          </p>
          {removable.length > 0 && (
            <Button
              size="sm"
              variant="outline"
              disabled={!idle}
              onClick={() => void runAction(CARD_BUSY_KEY, () => removeFromEnvironments(info))}
            >
              Rimuovi dagli ambienti
            </Button>
          )}
        </div>
      )}

      {confirming && (
        <div className="flex flex-col gap-1.5 rounded-md border border-destructive/40 p-2" role="alert">
          <p className="text-xs font-semibold">Spegnere {info.name}?</p>
          {confirming.map((line) => (
            <p key={line} className="text-xs">
              {line}
            </p>
          ))}
          <div className="flex items-center gap-1.5">
            <Button size="sm" variant="destructive" onClick={confirmDisable}>
              Spegni
            </Button>
            <Button size="sm" variant="secondary" onClick={() => setConfirming(null)}>
              Annulla
            </Button>
          </div>
        </div>
      )}

      {error && <p className="whitespace-pre-wrap text-xs text-destructive">{error}</p>}
      {log && (
        <pre className="max-h-32 overflow-auto whitespace-pre-wrap rounded-lg border bg-muted/50 p-2.5 font-mono text-[11px]">
          {log}
        </pre>
      )}
    </Section>
  );
}
