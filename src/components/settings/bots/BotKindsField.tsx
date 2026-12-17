import { INTERACTIVE_ONLY_LABEL, TASK_KINDS, TASK_KIND_LABELS } from "../../../lib/taskBot";
import type { TaskKind } from "../../../bindings/TaskKind";
import { Switch } from "../../ui/switch";
import { Field } from "../shared";

interface Props {
  kinds: readonly TaskKind[];
  onChange: (kinds: TaskKind[]) => void;
}

/** I tipi di task automatici che il ruolo può eseguire; nessuno = solo sessioni interattive. */
export default function BotKindsField({ kinds, onChange }: Props) {
  const toggle = (kind: TaskKind, checked: boolean) =>
    onChange(TASK_KINDS.filter((k) => (k === kind ? checked : kinds.includes(k))));
  return (
    <Field
      label="Tipi di task"
      help={
        kinds.length === 0
          ? `${INTERACTIVE_ONLY_LABEL}: il ruolo non viene scelto per i task della coda.`
          : "I task della coda che il ruolo può eseguire."
      }
    >
      <div role="group" aria-label="Tipi di task" className="flex flex-wrap gap-x-5 gap-y-1.5">
        {TASK_KINDS.map((kind) => (
          <label key={kind} className="flex items-center gap-2 text-[13px]">
            <Switch
              checked={kinds.includes(kind)}
              onCheckedChange={(checked) => toggle(kind, checked)}
              label={TASK_KIND_LABELS[kind]}
            />
            {TASK_KIND_LABELS[kind]}
          </label>
        ))}
      </div>
    </Field>
  );
}
