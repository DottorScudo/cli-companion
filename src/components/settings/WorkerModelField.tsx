import { useId } from "react";
import { api } from "../../lib/tauri";
import type { IntegrationInfo, Workspace } from "../../lib/tauri";
import { modelError, sanitizeModel } from "../../lib/model";
import { modelPlaceholder, modelSuggestions } from "../../lib/workerAgentChoices";
import { SaveInput } from "./SaveFields";
import { SettingRow } from "./shared";
import type { WorkspaceRun } from "./shared";

interface Props {
  workspace: Workspace;
  /** Integrazione di cui si imposta il modello. */
  integration: IntegrationInfo | undefined;
  agentId: string;
  /** Modello salvato per l'agente (`null` = quello dell'agente). */
  saved: string | null;
  run: WorkspaceRun;
}

/** Modello dei worker di un agente: campo libero con i suggerimenti dichiarati dall'integrazione; salva all'uscita. */
export default function WorkerModelField({ workspace, integration, agentId, saved, run }: Props) {
  const listId = useId();
  const suggestions = modelSuggestions(integration);

  return (
    <SettingRow
      title="Modello"
      help="Modello dei worker di questo workspace con questo agente. Vuoto: il predefinito dell’agente. Un singolo task può indicarne un altro."
    >
      <SaveInput
        aria-label="Modello dei worker"
        value={saved ?? ""}
        list={suggestions.length > 0 ? listId : undefined}
        placeholder={modelPlaceholder(integration)}
        validate={modelError}
        onCommit={(model) => run(() => api.setWorkerModel(workspace.id, agentId, sanitizeModel(model)))}
        className="w-60 max-w-full font-mono text-[12px]"
      />
      {suggestions.length > 0 && (
        <datalist id={listId}>
          {suggestions.map((s) => (
            <option key={s.id} value={s.id}>
              {s.label}
            </option>
          ))}
        </datalist>
      )}
    </SettingRow>
  );
}
