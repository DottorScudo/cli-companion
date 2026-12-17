import type { ReactNode } from "react";
import { WORKER_PERMISSIONS, workerPermissionLabel } from "../../lib/workerPermission";
import type { WorkerPermission } from "../../lib/workerPermission";
import { SettingRow, rowSelectClass } from "./shared";

interface Props {
  title: string;
  value: WorkerPermission;
  /** Spiegazione della riga; con il bypass la sostituisce l'avviso. */
  help: ReactNode;
  /** Cosa comporta il bypass per l'agente dei worker (dal suo profilo). */
  bypassNote?: string;
  onChange: (value: WorkerPermission) => void;
}

/**
 * Livello massimo dei permessi dei worker automatici, con l'avviso sul bypass. La usano Workspace › Automazione e
 * i predefiniti dei nuovi workspace (App › Workspace).
 */
export default function WorkerPermissionRow({ title, value, help, bypassNote, onChange }: Props) {
  return (
    <SettingRow
      title={title}
      help={
        value === "bypass" ? (
          <span className="text-destructive">I worker eseguiranno qualsiasi comando senza conferma. {bypassNote}</span>
        ) : (
          help
        )
      }
    >
      <select
        aria-label="Permessi dei worker"
        value={value}
        onChange={(e) => onChange(e.target.value as WorkerPermission)}
        className={rowSelectClass}
      >
        {WORKER_PERMISSIONS.map((m) => (
          <option key={m} value={m}>
            {workerPermissionLabel(m)}
          </option>
        ))}
      </select>
    </SettingRow>
  );
}
