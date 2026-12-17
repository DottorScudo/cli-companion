import { useEffect, useState } from "react";
import { Button } from "../ui/button";
import { Switch } from "../ui/switch";
import { api } from "../../lib/tauri";
import type { Workspace } from "../../lib/tauri";
import { useStore } from "../../hooks/useStore";
import { useWorkerAgent } from "../../hooks/useWorkerAgent";
import { configStore } from "../../stores/config";
import { WORKER_PERMISSIONS, normalizeWorkerPermission, workerPermissionLabel } from "../../lib/workerPermission";
import type { WorkerPermission } from "../../lib/workerPermission";
import { WORKER_RULES_MAX, sanitizeWorkerRules } from "../../lib/board";
import { otherConfiguredAgents } from "../../lib/workerAgentChoices";
import { workerAgentSettings } from "../../lib/workerAgent";
import { SaveTextarea } from "./SaveFields";
import WorkerAgentField from "./WorkerAgentField";
import WorkerCountRow from "./WorkerCountRow";
import WorkerModelField from "./WorkerModelField";
import WorkerPermissionRules from "./WorkerPermissionRules";
import { Advanced, SettingRow, rowSelectClass, useWorkspaceOp } from "./shared";

interface Props {
  workspace: Workspace;
}

/**
 * Workspace › Automazione: agente e modello dei worker, permessi, quanti ne lavorano insieme, orari, istruzioni;
 * i comandi consentiti e vietati sotto “Avanzate”.
 */
export default function AutomationPage({ workspace }: Props) {
  const { run } = useWorkspaceOp(workspace.id);
  const integrations = useStore(configStore, (s) => s.integrations);
  const profiles = useStore(configStore, (s) => s.agentProfiles);
  // L'avviso sul bypass è dell'agente che esegue i worker; modello e comandi si mostrano per l'agente scelto
  // tra quelli già configurati (all'inizio, quello dei worker).
  const { agentId, profile: workerAgent } = useWorkerAgent(workspace);
  const [viewedAgentId, setViewedAgentId] = useState<string | null>(null);
  useEffect(() => setViewedAgentId(null), [workspace.id, agentId]);

  const shownAgentId = viewedAgentId ?? agentId;
  const profile = profiles.find((p) => p.agent_id === shownAgentId);
  const settings = workerAgentSettings(workspace, profile?.agent_id);
  const others = otherConfiguredAgents(workspace.worker_agents, profile?.agent_id, profiles);
  const permission = normalizeWorkerPermission(workspace.worker_permission);

  return (
    <div className="flex flex-col">
      <WorkerAgentField workspace={workspace} integrations={integrations} run={run} />

      {profile ? (
        <>
          <WorkerModelField
            key={profile.agent_id}
            workspace={workspace}
            integration={integrations.find((i) => i.id === profile.agent_id)}
            agentId={profile.agent_id}
            saved={settings.model}
            run={run}
          />
          {others.length > 0 && (
            <SettingRow
              title={`Impostazioni di ${profile.agent_name}`}
              help="Modello e comandi consentiti si impostano per ogni agente. Passa a un altro già configurato:"
            >
              {others.map((a) => (
                <Button key={a.id} size="sm" variant="outline" onClick={() => setViewedAgentId(a.id)}>
                  {a.name}
                </Button>
              ))}
            </SettingRow>
          )}
        </>
      ) : (
        <SettingRow
          title="Modello"
          help="Il modello si imposta per un agente abilitato: scegline uno qui sopra o abilitane uno in Agenti."
        />
      )}

      <SettingRow
        title="Permessi"
        help={
          permission === "bypass" ? (
            <span className="text-destructive">
              I worker eseguiranno qualsiasi comando senza conferma. {workerAgent?.worker_permissions?.bypass_note}
            </span>
          ) : (
            "Cosa possono fare da soli i worker di questo workspace: il livello massimo."
          )
        }
      >
        <select
          aria-label="Permessi dei worker"
          value={permission}
          onChange={(e) => void run(() => api.setWorkerPermission(workspace.id, e.target.value as WorkerPermission))}
          className={rowSelectClass}
        >
          {WORKER_PERMISSIONS.map((m) => (
            <option key={m} value={m}>
              {workerPermissionLabel(m)}
            </option>
          ))}
        </select>
      </SettingRow>

      <WorkerCountRow workspace={workspace} />

      <SettingRow
        title="Rispetta gli orari"
        help="Con gli orari attivi (Impostazioni › Orari) la coda fa partire nuovi task solo dentro le fasce; quelli in corso finiscono. Spento: la coda parte sempre."
      >
        <Switch
          checked={workspace.use_schedule}
          onCheckedChange={(value) => void run(() => api.setUseSchedule(workspace.id, value))}
          label="Rispetta gli orari"
        />
      </SettingRow>

      <SettingRow
        title="Istruzioni per i worker"
        help="Test vietati, comandi da non lanciare… Si aggiungono a ogni task dei nuovi worker, non serve ripeterle nei task. Si salvano quando esci dal campo."
        stack
      >
        <SaveTextarea
          aria-label="Istruzioni per i worker"
          value={workspace.worker_rules ?? ""}
          normalize={sanitizeWorkerRules}
          onCommit={(rules) => run(() => api.setWorkerRules(workspace.id, rules))}
          rows={4}
          maxLength={WORKER_RULES_MAX}
          placeholder="Es. Non lanciare i test e2e. Non usare npm install: usa pnpm."
        />
      </SettingRow>

      <Advanced label="Comandi sempre consentiti o vietati">
        {profile ? (
          <WorkerPermissionRules
            key={profile.agent_id}
            workspace={workspace}
            profile={profile}
            permission={permission}
            saved={settings}
            run={run}
          />
        ) : (
          <p className="py-3 text-[12px] text-muted-foreground">Scegli prima un agente abilitato.</p>
        )}
      </Advanced>
    </div>
  );
}
