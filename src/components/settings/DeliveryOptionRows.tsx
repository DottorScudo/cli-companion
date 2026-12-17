import { MERGE_METHODS, mergeMethodLabel, usesBranches } from "../../lib/board";
import type { Delivery, MergeMethod } from "../../lib/board";
import { Switch } from "../ui/switch";
import { SettingRow, rowSelectClass } from "./shared";

interface Props {
  delivery: Delivery;
  /** Riceve solo il campo cambiato: chi salva lo unisce alla consegna e la normalizza (`normalizeDelivery`). */
  onChange: (patch: Partial<Delivery>) => void;
}

/**
 * Le opzioni che dipendono dalla modalità di consegna: un worktree per task (solo con le branch) e il metodo di
 * merge (solo con la PR). Le usano Workspace › Consegna e i predefiniti dei nuovi workspace (App › Workspace).
 */
export default function DeliveryOptionRows({ delivery, onChange }: Props) {
  return (
    <>
      {usesBranches(delivery.mode) && (
        <SettingRow
          title="Un worktree per task"
          help="Acceso: ogni task lavora in un worktree dedicato e più task girano insieme (fino al numero di worker in Automazione). Spento: un solo worker per repository, nel checkout del repository."
        >
          <Switch
            checked={delivery.parallel}
            onCheckedChange={(parallel) => onChange({ parallel })}
            label="Un worktree per task"
          />
        </SettingRow>
      )}

      {delivery.mode === "pr" && (
        <SettingRow title="Metodo di merge" help="Come la pull request viene unita alla branch base.">
          <select
            aria-label="Metodo di merge"
            value={delivery.merge_method}
            onChange={(e) => onChange({ merge_method: e.target.value as MergeMethod })}
            className={rowSelectClass}
          >
            {MERGE_METHODS.map((m) => (
              <option key={m} value={m}>
                {mergeMethodLabel(m)}
              </option>
            ))}
          </select>
        </SettingRow>
      )}
    </>
  );
}
