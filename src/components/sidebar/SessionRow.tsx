import { memo } from "react";
import { focusTerminal } from "../../app/actions/view";
import { formatDuration } from "../../lib/board";
import { cn } from "../../lib/utils";
import type { SidebarTerminal } from "../../stores/selectors";
import StatusDot, { sessionTone } from "../StatusDot";

interface Props {
  session: SidebarTerminal;
  /** È la sessione a fuoco del workspace mostrato, con le Sessioni aperte. */
  on: boolean;
  now: number;
}

/**
 * Riga di una sessione nell'albero: pallino di stato, titolo e, a destra, "te" in ambra se aspetta una
 * risposta, altrimenti da quanto è aperta. Il titolo è quello del tab (titolo del terminale o nome
 * dell'avvio), mai il nome interno della sessione.
 */
function SessionRow({ session, on, now }: Props) {
  const waiting = session.status.icon === "alert";
  const age = session.openedAt !== undefined ? formatDuration(now - session.openedAt) : "";
  return (
    <button
      type="button"
      onClick={() => focusTerminal(session.key)}
      title={`${session.label}\n${session.status.label}`}
      aria-current={on ? "true" : undefined}
      className={cn(
        "grid w-full grid-cols-[12px_minmax(0,1fr)_auto] items-center gap-2 rounded-md py-[5px] pl-6 pr-2.5 text-left text-[12.5px] transition-colors focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring",
        on ? "bg-surface-2 text-foreground" : "text-text-secondary hover:bg-surface hover:text-foreground",
      )}
    >
      <span className="flex justify-center">
        <StatusDot tone={sessionTone(session.status)} label={session.status.label} />
      </span>
      <span className="truncate">{session.label}</span>
      <span className={cn("font-mono text-[10.5px]", waiting ? "text-status-attention" : "text-faint")}>
        {waiting ? "te" : age}
      </span>
    </button>
  );
}

export default memo(SessionRow);
