import { ArrowRight } from "lucide-react";
import { goInbox } from "../../app/actions/view";
import { cn } from "../../lib/utils";

interface Props {
  workspaceId: string;
  /** Quante voci aspettano l'utente (nascosto se zero). */
  count: number;
  /** Testo del riassunto per il numero dato ("2 proposte da decidere"). */
  text: (count: number) => string;
  className?: string;
}

/**
 * Riassunto che porta a "In attesa di te", filtrato sul workspace: le decisioni si prendono lì, qui
 * (pannello Task, sezione Task, Piano) se ne vede solo il numero.
 */
export default function InboxSummaryLink({ workspaceId, count, text, className }: Props) {
  if (count === 0) return null;
  return (
    <button
      type="button"
      onClick={() => goInbox(workspaceId)}
      className={cn(
        "flex items-center gap-2 rounded-lg border border-status-attention/40 bg-status-attention/10 px-3 py-2 text-left text-xs text-status-attention transition-colors hover:bg-status-attention/15 focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring",
        className,
      )}
    >
      <span className="min-w-0 flex-1">{text(count)}</span>
      <span className="flex flex-shrink-0 items-center gap-1 font-medium">
        In attesa di te
        <ArrowRight className="h-3 w-3" aria-hidden="true" />
      </span>
    </button>
  );
}
