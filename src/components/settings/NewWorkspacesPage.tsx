import { useEffect } from "react";
import {
  loadWorkspaceDefaults,
  saveDefaultDelivery,
  saveDefaultWorkerPermission,
} from "../../app/actions/workspaceDefaults";
import { useStore } from "../../hooks/useStore";
import { effectiveWorkerAgentId } from "../../lib/workerAgent";
import { normalizeWorkerPermission } from "../../lib/workerPermission";
import { configStore } from "../../stores/config";
import { workspaceDefaultsStore } from "../../stores/workspaceDefaults";
import DeliveryFields from "./DeliveryFields";
import WorkerPermissionField from "./WorkerPermissionField";
import { Section, SettingsPage, useSaveOp } from "./shared";

/** Generale › Nuovi workspace: i valori copiati in ogni workspace quando lo si aggiunge. */
export default function NewWorkspacesPage() {
  const { run, saving, error } = useSaveOp();
  const defaults = useStore(workspaceDefaultsStore, (s) => s.defaults);
  const loadError = useStore(workspaceDefaultsStore, (s) => s.loadError);
  const profiles = useStore(configStore, (s) => s.agentProfiles);
  // Un workspace appena aggiunto esegue i worker con l'agente predefinito.
  const agentId = effectiveWorkerAgentId({}, profiles);
  const bypassNote = profiles.find((p) => p.agent_id === agentId)?.worker_permissions?.bypass_note;

  useEffect(() => {
    void loadWorkspaceDefaults();
  }, []);

  return (
    <SettingsPage
      title="Nuovi workspace"
      description="Valgono per i workspace aggiunti da ora: ognuno ne riceve una copia, che poi si cambia nelle sue pagine Worker e Consegna. Quelli già presenti non cambiano."
    >
      {!defaults && !loadError && <p className="text-xs text-muted-foreground">Caricamento…</p>}
      {loadError && <p className="text-xs text-destructive">{loadError}</p>}
      {defaults && (
        <>
          <Section>
            <WorkerPermissionField
              value={normalizeWorkerPermission(defaults.worker_permission)}
              help="Livello massimo dei permessi dei worker automatici di un nuovo workspace."
              bypassNote={bypassNote}
              disabled={saving}
              onChange={(mode) => void run(() => saveDefaultWorkerPermission(mode))}
            />
          </Section>
          <Section>
            <DeliveryFields
              delivery={defaults.delivery}
              radioName="delivery-mode-defaults"
              disabled={saving}
              onChange={(delivery) => void run(() => saveDefaultDelivery(delivery))}
            />
          </Section>
        </>
      )}
      {error && <p className="text-xs text-destructive">{error}</p>}
    </SettingsPage>
  );
}
