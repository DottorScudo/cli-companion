import { WORKER_PERMISSIONS, workerPermissionLabel } from "../../lib/workerPermission";
import type { WorkerPermission } from "../../lib/workerPermission";
import { Field, selectClass } from "./shared";

interface Props {
  value: WorkerPermission;
  help: string;
  /** Cosa comporta il bypass per l'agente dei worker (dal suo profilo). */
  bypassNote?: string;
  disabled: boolean;
  onChange: (value: WorkerPermission) => void;
}

/** Livello dei permessi dei worker automatici, con l'avviso sul bypass. */
export default function WorkerPermissionField({ value, help, bypassNote, disabled, onChange }: Props) {
  return (
    <Field label="Permessi dei worker automatici" help={help}>
      <select
        value={value}
        disabled={disabled}
        onChange={(e) => onChange(e.target.value as WorkerPermission)}
        aria-label="Permessi dei worker automatici"
        className={selectClass}
      >
        {WORKER_PERMISSIONS.map((m) => (
          <option key={m} value={m}>
            {workerPermissionLabel(m)}
          </option>
        ))}
      </select>
      {value === "bypass" && (
        <p className="mt-1 text-[11px] text-destructive">
          I worker eseguiranno qualsiasi comando senza conferma. {bypassNote}
        </p>
      )}
    </Field>
  );
}
