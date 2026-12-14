import { useState } from "react";
import { FolderKanban, Loader2, Snowflake } from "lucide-react";
import { useProjectOf } from "../../hooks/useProject";
import { api } from "../../lib/tauri";
import { authorLabel } from "../../lib/project";
import type { ProjectProposal } from "../../lib/project";
import { describeOps, replanReasons } from "../../lib/projectOps";
import { cn } from "../../lib/utils";
import { useProjectCommand } from "./useProjectCommand";

/** Operazioni mostrate prima di "Mostra tutte": la scheda sta anche nel pannello stretto. */
const OPS_PREVIEW = 5;

const BUTTON =
  "flex h-8 flex-1 items-center justify-center gap-1.5 rounded-md text-xs transition-colors focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring disabled:pointer-events-none disabled:opacity-50";

interface Props {
  workspaceId: string;
  proposal: ProjectProposal;
}

/**
 * Scheda di una proposta di progetto (vista Progetto e "Serve a te"): motivo, operazioni in forma leggibile e
 * Scarta / Approva. Una proposta che ripianifica una milestone congelata è evidenziata, con il motivo accanto
 * all'operazione. L'approvazione rivalida sullo stato corrente: se fallisce, l'errore resta in linea e la proposta
 * resta in attesa (si può scartare).
 */
export default function ProjectProposalCard({ workspaceId, proposal }: Props) {
  const { view } = useProjectOf(workspaceId);
  const { run, busy, error } = useProjectCommand();
  const [deciding, setDeciding] = useState<"accept" | "discard" | null>(null);
  const [showAll, setShowAll] = useState(false);

  const lines = describeOps(proposal, view);
  const replans = replanReasons(proposal);
  const replanned = replans.length > 0;
  const shown = showAll ? lines : lines.slice(0, OPS_PREVIEW);

  const decide = async (accept: boolean) => {
    setDeciding(accept ? "accept" : "discard");
    await run(() => api.projectProposalDecide(workspaceId, proposal.id, accept));
    setDeciding(null);
  };

  return (
    <article
      aria-label={replanned ? "Proposta di progetto con ripianificazione" : "Proposta di progetto"}
      className={cn(
        "flex min-w-0 flex-col gap-2 rounded-[10px] border p-3",
        replanned ? "border-status-attention/70 bg-status-attention/10" : "border-primary/45 bg-primary/5",
      )}
    >
      <div
        className={cn(
          "flex items-center gap-1.5 text-[11px] font-medium tracking-[0.04em]",
          replanned ? "text-status-attention" : "text-primary",
        )}
      >
        <FolderKanban className="h-3 w-3 flex-shrink-0" aria-hidden="true" />
        PROPOSTA DI PROGETTO
        <span className="ml-auto truncate font-normal normal-case tracking-normal text-muted-foreground">
          da {authorLabel(proposal.author)}
        </span>
      </div>

      {replanned && (
        <p className="flex items-start gap-1.5 text-xs font-medium text-status-attention">
          <Snowflake className="mt-0.5 h-3 w-3 flex-shrink-0" aria-hidden="true" />
          Ripianifica una milestone congelata: cambia un impegno già preso.
        </p>
      )}

      {proposal.reason && <p className="whitespace-pre-wrap break-words text-xs leading-normal">{proposal.reason}</p>}

      <ul className="flex min-w-0 flex-col gap-1" aria-label="Operazioni proposte">
        {shown.map((line, i) => (
          <li
            key={i}
            className={cn(
              "min-w-0 rounded-md border px-2 py-1.5 text-xs",
              line.replan ? "border-status-attention/50 bg-status-attention/10" : "border-border bg-surface",
            )}
          >
            <span className="break-words">{line.text}</span>
            {line.replan && (
              <span className="mt-0.5 block break-words text-[11px] text-status-attention">
                Ripianificazione: {line.replan}
              </span>
            )}
          </li>
        ))}
      </ul>
      {lines.length > OPS_PREVIEW && (
        <button
          type="button"
          aria-expanded={showAll}
          onClick={() => setShowAll((v) => !v)}
          className="self-start rounded text-[11px] text-primary hover:underline focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
        >
          {showAll ? "Mostra meno" : `Mostra tutte (${lines.length})`}
        </button>
      )}

      {error && (
        <p role="alert" className="break-words text-[11px] text-destructive">
          {error}
        </p>
      )}

      <div className="mt-0.5 flex gap-2">
        <button
          type="button"
          disabled={busy}
          onClick={() => void decide(false)}
          className={cn(
            BUTTON,
            "border border-border-strong text-text-secondary hover:bg-surface-2 hover:text-foreground",
          )}
        >
          {deciding === "discard" && (
            <Loader2 className="h-3 w-3 animate-spin motion-reduce:animate-none" aria-hidden="true" />
          )}
          Scarta
        </button>
        <button
          type="button"
          disabled={busy}
          onClick={() => void decide(true)}
          className={cn(BUTTON, "bg-primary font-semibold text-primary-foreground hover:bg-primary/90")}
        >
          {deciding === "accept" && (
            <Loader2 className="h-3 w-3 animate-spin motion-reduce:animate-none" aria-hidden="true" />
          )}
          Approva
        </button>
      </div>
    </article>
  );
}
