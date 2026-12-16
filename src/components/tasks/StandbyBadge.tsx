import { Pause } from "lucide-react";
import { cn } from "../../lib/utils";
import { statusLabel } from "../../lib/board";

/** Badge "Stand-by": il task è da fare ma non parte finché l'utente non lo rilascia. */
export function StandbyBadge({ className }: { className?: string }) {
  return (
    <span
      title="Non parte finché non lo rilasci"
      className={cn(
        "inline-flex flex-shrink-0 items-center gap-1 rounded border border-status-standby/50 px-1.5 py-px font-medium text-status-standby",
        className,
      )}
    >
      <Pause className="h-3 w-3" aria-hidden="true" />
      {statusLabel("standby")}
    </span>
  );
}
