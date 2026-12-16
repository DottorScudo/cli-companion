import {
  DELIVERY_MODES,
  MERGE_METHODS,
  deliveryHelp,
  deliveryLabel,
  mergeMethodLabel,
  normalizeDelivery,
  usesBranches,
} from "../../lib/board";
import type { Delivery, DeliveryMode, MergeMethod } from "../../lib/board";
import { cn } from "../../lib/utils";
import { Field, selectClass } from "./shared";

interface Props {
  delivery: Delivery;
  /** Nome del gruppo di opzioni, unico nella pagina. */
  radioName: string;
  disabled: boolean;
  /** Riceve la consegna intera, già normalizzata. */
  onChange: (delivery: Delivery) => void;
}

/** Controlli della consegna: modalità, parallelo e metodo di merge. */
export default function DeliveryFields({ delivery, radioName, disabled, onChange }: Props) {
  const save = (patch: Partial<Delivery>) => onChange(normalizeDelivery({ ...delivery, ...patch }));

  return (
    <>
      <Field label="Modalità">
        <div role="radiogroup" aria-label="Modalità di consegna" className="flex flex-col gap-1.5">
          {DELIVERY_MODES.map((mode: DeliveryMode) => (
            <label
              key={mode}
              className={cn(
                "flex cursor-pointer items-start gap-2 rounded-md border px-2.5 py-2 transition-colors",
                delivery.mode === mode
                  ? "border-primary/50 bg-surface-2"
                  : "border-border-strong hover:bg-surface-2/50",
                disabled && "cursor-not-allowed opacity-60",
              )}
            >
              <input
                type="radio"
                name={radioName}
                checked={delivery.mode === mode}
                disabled={disabled}
                onChange={() => save({ mode })}
                className="mt-0.5 h-3.5 w-3.5 accent-primary"
              />
              <span className="flex min-w-0 flex-col">
                <span className="text-[13px] font-medium">{deliveryLabel(mode)}</span>
                <span className="text-[11px] text-muted-foreground">{deliveryHelp(mode)}</span>
              </span>
            </label>
          ))}
        </div>
      </Field>

      {usesBranches(delivery.mode) && (
        <Field
          label="Worker in parallelo (worktree)"
          help="Acceso: ogni task lavora in un worktree dedicato e più task girano insieme (fino al limite di worker della coda). Spento: un solo worker per repository, nel checkout del repository."
        >
          <label className="flex items-center gap-2 text-[13px]">
            <input
              type="checkbox"
              checked={delivery.parallel}
              disabled={disabled}
              onChange={(e) => save({ parallel: e.target.checked })}
              className="h-3.5 w-3.5 accent-primary"
            />
            Un worktree per task
          </label>
        </Field>
      )}

      {delivery.mode === "pr" && (
        <Field label="Metodo di merge" help="Come la pull request viene unita alla branch base.">
          <select
            value={delivery.merge_method}
            disabled={disabled}
            onChange={(e) => save({ merge_method: e.target.value as MergeMethod })}
            aria-label="Metodo di merge"
            className={selectClass}
          >
            {MERGE_METHODS.map((m) => (
              <option key={m} value={m}>
                {mergeMethodLabel(m)}
              </option>
            ))}
          </select>
        </Field>
      )}
    </>
  );
}
