import { api } from "../../lib/tauri";
import type { Workspace } from "../../lib/tauri";
import { effectiveDelivery } from "../../lib/board";
import { cn } from "../../lib/utils";
import DeliveryFields from "./DeliveryFields";
import { Section, SettingsPage, useWorkspaceOp } from "./shared";

interface Props {
  workspace: Workspace;
}

/** Workspace › Consegna: come i worker consegnano il lavoro finito (docs/BOARD.MD). */
export default function DeliveryPage({ workspace }: Props) {
  const { run, saving, error } = useWorkspaceOp();
  const delivery = effectiveDelivery(workspace);

  return (
    <SettingsPage
      title="Consegna"
      description="Come un worker consegna il lavoro finito. Vale per i task che partono da ora; quelli già in corso non cambiano."
    >
      <Section>
        <DeliveryFields
          delivery={delivery}
          radioName={`delivery-mode-${workspace.id}`}
          disabled={saving}
          onChange={(next) => void run(() => api.setDelivery(workspace.id, next))}
        />
      </Section>

      <Section>
        <p className="text-xs font-semibold">Prerequisiti</p>
        <ul className="flex list-disc flex-col gap-1 pl-4 text-[11px] text-muted-foreground">
          <li className={cn(delivery.mode === "pr" && "text-foreground")}>
            <span className="font-medium">Branch + PR + merge</span>: serve la CLI <code className="font-mono">gh</code>{" "}
            autenticata nell’ambiente del workspace (<code className="font-mono">gh auth status</code>).
          </li>
          <li className={cn(delivery.mode === "local_merge" && "text-foreground")}>
            <span className="font-medium">Branch + merge locale</span>: il checkout del repository deve stare sulla
            branch base finché la coda lavora, altrimenti il task fallisce all’avvio.
          </li>
          <li>
            Le modalità con branch e il parallelo richiedono un repository git (una cartella senza git lavora in
            modalità libera, senza branch né commit); la branch base si sceglie per repository in Repository.
          </li>
        </ul>
      </Section>

      {error && <p className="text-xs text-destructive">{error}</p>}
    </SettingsPage>
  );
}
