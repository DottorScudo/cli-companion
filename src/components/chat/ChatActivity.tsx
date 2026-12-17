import { useState } from "react";
import { ChevronDown, ChevronRight, Eye, Loader2, Pencil, SquareTerminal } from "lucide-react";
import { toolCategory } from "../../lib/chatBlocks";
import type { ToolItem } from "../../lib/chatBlocks";
import ChatToolCard from "./ChatToolCard";

interface Props {
  tools: ToolItem[];
  summary: string;
  running: boolean;
  failed: number;
}

/** L'icona del gruppo: modifica, comando o lettura, secondo cio' che ha fatto. */
function iconOf(tools: readonly ToolItem[]) {
  const categories = new Set(tools.map((t) => toolCategory(t.name)));
  if (categories.has("edit")) return Pencil;
  if (categories.has("run")) return SquareTerminal;
  return Eye;
}

/**
 * Le attivita' degli strumenti raggruppate in una riga grigia ("Ha letto 3 file e
 * ha cercato nel codice") che si apre sull'elenco dettagliato.
 */
export default function ChatActivity({ tools, summary, running, failed }: Props) {
  const [open, setOpen] = useState(false);
  const Icon = running ? Loader2 : iconOf(tools);
  return (
    <div className="flex flex-col gap-1.5">
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen((v) => !v)}
        className="flex w-fit max-w-full items-center gap-2 rounded text-left text-[12.5px] text-faint hover:text-text-secondary focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
      >
        <Icon className={running ? "h-3.5 w-3.5 flex-none animate-spin" : "h-3.5 w-3.5 flex-none"} aria-hidden="true" />
        <span className="min-w-0 truncate">{summary}</span>
        {failed > 0 && (
          <span className="flex-none text-destructive">· {failed === 1 ? "un errore" : `${failed} errori`}</span>
        )}
        {open ? (
          <ChevronDown className="h-3.5 w-3.5 flex-none" aria-hidden="true" />
        ) : (
          <ChevronRight className="h-3.5 w-3.5 flex-none" aria-hidden="true" />
        )}
      </button>
      {open && (
        <ul className="m-0 ml-[7px] flex list-none flex-col border-l border-border-strong py-0.5 pl-3.5 font-mono text-[11.5px] leading-[1.8] text-faint">
          {tools.map((tool) => (
            <ChatToolCard key={tool.id} item={tool} />
          ))}
        </ul>
      )}
    </div>
  );
}
