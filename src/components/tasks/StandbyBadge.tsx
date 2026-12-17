import { Pause } from "lucide-react";
import { statusLabel } from "../../lib/board";
import { cn } from "../../lib/utils";

/** Segno "Stand-by": il task è da fare ma non parte finché l'utente non lo rilascia. Neutro, con la pausa. */
export function StandbyBadge({ className }: { className?: string }) {
  return (
    <span
      title="Non parte finché non lo rilasci"
      className={cn(
        "inline-flex flex-shrink-0 items-center gap-1 rounded border border-dashed border-border-strong px-1.5 py-px font-medium text-text-secondary",
        className,
      )}
    >
      <Pause className="h-3 w-3" aria-hidden="true" />
      {statusLabel("standby")}
    </span>
  );
}
