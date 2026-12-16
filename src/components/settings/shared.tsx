import { useCallback, useState } from "react";
import type { ReactNode } from "react";
import { ChevronDown, ChevronRight } from "lucide-react";
import type { Workspace } from "../../lib/tauri";
import { workspaceUpdated } from "../../app/actions/workspaces";
import { trackSave, workspaceSaveKey } from "../../app/actions/settingsSave";
import { LOCAL_ENV_LABEL } from "../../lib/platform";
import { cn } from "../../lib/utils";

export const selectClass =
  "flex h-9 w-full rounded-md border border-input bg-transparent px-3 py-1 text-sm shadow-sm transition-colors focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring disabled:cursor-not-allowed disabled:opacity-50";

/** Dove si trova il workspace: l'ambiente locale o la distro WSL, con la cartella. */
export function workspaceWhere(ws: Pick<Workspace, "kind" | "distro" | "path">): string {
  return `${ws.kind === "wsl" ? `WSL · ${ws.distro ?? "distro"}` : LOCAL_ENV_LABEL} · ${ws.path}`;
}

/** Select dentro una riga di impostazione: larghezza fissa, come i campi di testo. */
export const rowSelectClass = cn(selectClass, "h-8 w-60 max-w-full text-[13px]");

/**
 * Griglia dei campi di un form: tante colonne quante ne stanno, ciascuna
 * larga almeno 18rem; le colonne senza campi spariscono (auto-fit),
 * cosi' i campi si allargano invece di lasciare spazio vuoto a destra.
 */
export const fieldGridClass = "grid grid-cols-[repeat(auto-fit,minmax(min(100%,18rem),1fr))] gap-3";

/** Sezione a scheda di una pagina. */
export function Section({ className, children }: { className?: string; children: ReactNode }) {
  return <section className={cn("flex flex-col gap-3 rounded-lg border bg-card p-3", className)}>{children}</section>;
}

/** Campo: etichetta, controllo, testo d'aiuto. */
export function Field({
  label,
  help,
  right,
  children,
}: {
  label: string;
  help?: ReactNode;
  /** Elemento a destra dell'etichetta (es. uno stato). */
  right?: ReactNode;
  children: ReactNode;
}) {
  return (
    <div>
      <div className="mb-1 flex items-center justify-between gap-2">
        <p className="text-xs font-semibold">{label}</p>
        {right}
      </div>
      {children}
      {help && <p className="mt-1 text-[11px] text-muted-foreground">{help}</p>}
    </div>
  );
}

/**
 * Riga di impostazione: titolo e spiegazione a sinistra, controllo a destra.
 * Con `stack` il controllo sta sotto, a tutta larghezza.
 */
export function SettingRow({
  title,
  help,
  stack,
  className,
  children,
}: {
  title: ReactNode;
  help?: ReactNode;
  stack?: boolean;
  className?: string;
  children?: ReactNode;
}) {
  return (
    <div
      className={cn(
        "flex gap-x-6 gap-y-2.5 border-b py-3.5 last:border-b-0",
        stack ? "flex-col items-stretch" : "flex-wrap items-center",
        className,
      )}
    >
      <div className={cn("min-w-0", !stack && "flex-1 basis-60")}>
        <b className="block text-[13px] font-medium">{title}</b>
        {help && <span className="block max-w-[58ch] text-[12px] text-muted-foreground">{help}</span>}
      </div>
      {children !== undefined && (
        <div className={cn(stack ? "flex flex-col gap-2" : "flex min-w-0 flex-none flex-wrap items-center gap-2")}>
          {children}
        </div>
      )}
    </div>
  );
}

/** Titolo di un gruppo di righe. */
export function SettingsGroup({ children }: { children: ReactNode }) {
  return <h3 className="mb-0.5 mt-6 text-[10px] font-semibold uppercase tracking-[0.08em] text-faint">{children}</h3>;
}

/** Impostazioni che servono di rado: chiuse finché non si apre il gruppo. */
export function Advanced({ label = "Avanzate", children }: { label?: string; children: ReactNode }) {
  const [open, setOpen] = useState(false);
  const Chevron = open ? ChevronDown : ChevronRight;
  return (
    <div className="mt-6">
      <button
        type="button"
        onClick={() => setOpen((o) => !o)}
        aria-expanded={open}
        className="flex items-center gap-1 text-[10px] font-semibold uppercase tracking-[0.08em] text-faint hover:text-foreground"
      >
        <Chevron className="h-3.5 w-3.5" />
        {label}
      </button>
      {open && <div className="mt-1 flex flex-col">{children}</div>}
    </div>
  );
}

/** Etichetta di una scheda (es. "Predefinito"). */
export function Pill({ children, tone }: { children: ReactNode; tone?: "ok" }) {
  return (
    <span
      className={cn(
        "rounded border px-1.5 py-px text-[10px] font-normal text-muted-foreground",
        tone === "ok" && "border-status-finished/40 text-status-finished",
      )}
    >
      {children}
    </span>
  );
}

/**
 * Esegue una modifica al workspace; l'esito (Salvato o errore) va nella conferma unica
 * della pagina e il workspace aggiornato finisce nello store dei workspace. Le modifiche dello stesso workspace
 * girano una dopo l'altra: `op` parte quando tocca a lui e, se salva un oggetto intero, lo costruisce dal
 * workspace nello store in quel momento (`workspacesStore.get`), non da quello del render.
 */
export function useWorkspaceOp(workspaceId: string) {
  const run = useCallback<WorkspaceRun>(
    (op) =>
      trackSave(
        "salvataggio delle impostazioni del workspace",
        async () => workspaceUpdated(await op()),
        workspaceSaveKey(workspaceId),
      ),
    [workspaceId],
  );
  return { run };
}

/** La funzione `run` di `useWorkspaceOp`: esegue una modifica e dice se è riuscita. */
export type WorkspaceRun = (op: () => Promise<Workspace>) => Promise<boolean>;
