import { api } from "../../lib/tauri";
import type { Workspace } from "../../lib/tauri";
import {
  DELIVERY_MODES,
  MERGE_METHODS,
  deliveryFlow,
  deliveryHelp,
  deliveryLabel,
  effectiveDelivery,
  mergeMethodLabel,
  normalizeDelivery,
  usesBranches,
} from "../../lib/board";
import type { Delivery, DeliveryMode, MergeMethod } from "../../lib/board";
import { cn } from "../../lib/utils";
import { workspacesStore } from "../../stores/workspaces";
import { Switch } from "../ui/switch";
import { SettingRow, rowSelectClass, useWorkspaceOp } from "./shared";

interface Props {
  workspace: Workspace;
}

/** Workspace › Consegna: come i worker consegnano il lavoro finito (docs/BOARD.MD), e il Piano. */
export default function DeliveryPage({ workspace }: Props) {
  const { run } = useWorkspaceOp(workspace.id);
  const delivery = effectiveDelivery(workspace);

  // Ogni cambio salva subito la consegna intera; il backend la normalizza. La consegna si rilegge dallo store
  // quando tocca a questo salvataggio: due cambi ravvicinati non si sovrascrivono.
  const save = (patch: Partial<Delivery>) =>
    void run(() => {
      const latest = workspacesStore.get(workspace.id) ?? workspace;
      return api.setDelivery(workspace.id, normalizeDelivery({ ...effectiveDelivery(latest), ...patch }));
    });

  return (
    <div className="flex flex-col">
      <div
        role="radiogroup"
        aria-label="Modalità di consegna"
        className="grid grid-cols-[repeat(auto-fit,minmax(min(100%,16rem),1fr))] gap-2.5 pb-1 pt-3.5"
      >
        {DELIVERY_MODES.map((mode: DeliveryMode) => {
          const on = delivery.mode === mode;
          return (
            <button
              key={mode}
              type="button"
              role="radio"
              aria-checked={on}
              onClick={() => !on && save({ mode })}
              className={cn(
                "flex flex-col gap-2 rounded-lg border px-3 py-2.5 text-left transition-colors focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring",
                on ? "border-primary/60 bg-surface-2" : "border-border-strong hover:bg-surface-2/50",
              )}
            >
              <span className="text-[13px] font-medium">{deliveryLabel(mode)}</span>
              <span className="text-[12px] text-muted-foreground">{deliveryHelp(mode)}</span>
              <span className="flex flex-wrap items-center gap-1 font-mono text-[11px] text-muted-foreground">
                {deliveryFlow(mode).map((step, i) => (
                  <span key={step} className="flex items-center gap-1">
                    {i > 0 && <span aria-hidden="true">→</span>}
                    <span className="rounded bg-surface-2 px-1.5 py-px">{step}</span>
                  </span>
                ))}
              </span>
            </button>
          );
        })}
      </div>

      {usesBranches(delivery.mode) && (
        <SettingRow
          title="Un worktree per task"
          help="Acceso: ogni task lavora in un worktree dedicato e più task girano insieme (fino al numero di worker in Automazione). Spento: un solo worker per repository, nel checkout del repository."
        >
          <Switch
            checked={delivery.parallel}
            onCheckedChange={(parallel) => save({ parallel })}
            label="Un worktree per task"
          />
        </SettingRow>
      )}

      {delivery.mode === "pr" && (
        <SettingRow title="Metodo di merge" help="Come la pull request viene unita alla branch base.">
          <select
            aria-label="Metodo di merge"
            value={delivery.merge_method}
            onChange={(e) => save({ merge_method: e.target.value as MergeMethod })}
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

      <SettingRow
        title="Piano"
        help="Traguardi, obiettivi e backlog sopra la coda, tenuti insieme al ruolo Project Manager con proposte che approvi tu. Non cambia come lavorano la coda e i worker. Spento, non compare nulla; i dati già salvati restano."
      >
        <Switch
          checked={workspace.project_enabled === true}
          onCheckedChange={(value) => void run(() => api.setProjectEnabled(workspace.id, value))}
          label="Piano"
        />
      </SettingRow>

      <ul className="mt-5 flex list-disc flex-col gap-1 pl-4 text-[11px] text-muted-foreground">
        <li className={cn(delivery.mode === "pr" && "text-foreground")}>
          <span className="font-medium">Branch + PR + merge</span>: serve la CLI <code className="font-mono">gh</code>{" "}
          autenticata nell’ambiente del workspace (<code className="font-mono">gh auth status</code>).
        </li>
        <li className={cn(delivery.mode === "local_merge" && "text-foreground")}>
          <span className="font-medium">Branch + merge locale</span>: il checkout del repository deve stare sulla branch
          base finché la coda lavora, altrimenti il task fallisce all’avvio.
        </li>
        <li>
          Le modalità con branch e il worktree per task richiedono un repository git (una cartella senza git lavora in
          modalità libera, senza branch né commit); la branch base si sceglie per repository in Repository.
        </li>
        <li>Vale per i task che partono da ora; quelli già in corso non cambiano.</li>
      </ul>
    </div>
  );
}
