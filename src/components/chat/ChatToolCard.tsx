import { useState } from "react";
import { ChevronRight } from "lucide-react";
import { toolLine } from "../../lib/chatBlocks";
import { toolStatusLabel } from "../../lib/chatFormat";
import type { ChatItem, ToolStatus } from "../../lib/tauri";
import { cn } from "../../lib/utils";
import DiffView from "../git/DiffView";
import TruncatedNote from "./TruncatedNote";

type ToolItem = Extract<ChatItem, { kind: "tool" }>;

const STATUS_STYLES: Record<ToolStatus, string> = {
  pending: "text-faint",
  running: "text-status-running",
  done: "text-faint",
  error: "text-destructive",
};

const CODE =
  "m-0 max-h-60 overflow-auto whitespace-pre-wrap break-words rounded-md bg-base px-2.5 py-2 font-mono text-[11px] leading-relaxed text-text-secondary";

/**
 * Una riga del dettaglio di un gruppo di attivita' ("Read src/lib/usage.ts"):
 * si apre su input, output e diff dello strumento.
 */
export default function ChatToolCard({ item }: { item: ToolItem }) {
  const [open, setOpen] = useState(false);
  const hasDetail = item.input !== "" || !!item.output || item.diffs.length > 0;
  return (
    <li className="flex flex-col">
      <button
        type="button"
        aria-expanded={open}
        disabled={!hasDetail}
        onClick={() => setOpen((v) => !v)}
        className="flex w-full min-w-0 items-center gap-1.5 rounded text-left hover:text-text-secondary focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring disabled:cursor-default disabled:hover:text-inherit"
      >
        <span className="min-w-0 flex-1 truncate">{toolLine(item)}</span>
        {item.status !== "done" && (
          <span className={cn("flex-none font-sans text-[11px]", STATUS_STYLES[item.status])}>
            {toolStatusLabel(item.status)}
          </span>
        )}
        {hasDetail && (
          <ChevronRight
            className={cn("h-3 w-3 flex-none transition-transform", open && "rotate-90")}
            aria-hidden="true"
          />
        )}
      </button>
      {open && (
        <div className="my-1 flex flex-col gap-1.5 font-mono">
          {item.input !== "" && <pre className={CODE}>{item.input}</pre>}
          {item.output && <pre className={CODE}>{item.output}</pre>}
          {item.diffs.map((diff, i) => (
            <div key={`${diff.path}:${i}`} className="flex flex-col gap-0.5">
              <span className="text-[10.5px] text-faint">{diff.path}</span>
              <DiffView diff={diff.patch} truncated={diff.truncated} />
            </div>
          ))}
          {item.truncated && <TruncatedNote />}
        </div>
      )}
    </li>
  );
}
