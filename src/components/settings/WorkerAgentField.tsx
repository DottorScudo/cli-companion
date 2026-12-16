import { api } from "../../lib/tauri";
import type { IntegrationInfo, Workspace } from "../../lib/tauri";
import { INHERIT_AGENT_VALUE, workerAgentOptions, workerAgentWarning } from "../../lib/workerAgentChoices";
import { SettingRow, rowSelectClass } from "./shared";
import type { WorkspaceRun } from "./shared";

interface Props {
  workspace: Workspace;
  integrations: IntegrationInfo[];
  run: WorkspaceRun;
}

/** Automazione: l'agente che esegue i worker (eredita il predefinito dell'app o ne sceglie uno). */
export default function WorkerAgentField({ workspace, integrations, run }: Props) {
  const warning = workerAgentWarning(workspace.agent, integrations);
  return (
    <SettingRow
      title="Agente dei worker"
      help="L’agente che esegue i task della coda di questo workspace. Un singolo task può indicarne uno diverso."
    >
      <select
        aria-label="Agente dei worker"
        value={workspace.agent ?? INHERIT_AGENT_VALUE}
        onChange={(e) => void run(() => api.setWorkspaceAgent(workspace.id, e.target.value || null))}
        className={rowSelectClass}
      >
        {workerAgentOptions(integrations, workspace.agent).map((o) => (
          <option key={o.value} value={o.value}>
            {o.label}
          </option>
        ))}
      </select>
      {warning && (
        <p role="alert" className="w-full text-[11px] text-destructive">
          {warning}
        </p>
      )}
    </SettingRow>
  );
}
