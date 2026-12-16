import { statusWord } from "../lib/status";
import type { StatusTone } from "../lib/status";
import { cn } from "../lib/utils";
import StatusDot from "./StatusDot";

/** Colore della parola e, per la pillola, dello sfondo: gli stessi colori di stato del pallino. */
const WORD: Record<StatusTone, string> = {
  run: "text-status-running",
  wait: "text-status-attention",
  idle: "text-faint",
  ok: "text-status-finished",
  err: "text-destructive",
};

const PILL: Record<StatusTone, string> = {
  run: "bg-status-running/15",
  wait: "bg-status-attention/15",
  idle: "bg-surface-2",
  ok: "bg-status-finished/15",
  err: "bg-destructive/15",
};

interface Props {
  tone: StatusTone;
  /** Tempo da mostrare dopo la parola ("1m", "1m 12s"). */
  elapsed?: string | null;
  /** `inline` = pallino e parola piccola (righe e schede); `pill` = pillola grande (intestazione). */
  variant?: "inline" | "pill";
  className?: string;
}

/**
 * Pallino e parola di stato, sempre insieme: "● al lavoro · 1m". Un solo componente per la sidebar, le
 * schede della Coda e l'intestazione della sessione, così lo stato si legge anche senza distinguere i colori.
 */
export default function StatusState({ tone, elapsed, variant = "inline", className }: Props) {
  const pill = variant === "pill";
  return (
    <span
      className={cn(
        "inline-flex min-w-0 items-center whitespace-nowrap",
        WORD[tone],
        pill ? cn("h-[26px] gap-2 rounded-full px-[11px] text-[13px] font-medium", PILL[tone]) : "gap-1.5 text-[11px]",
        className,
      )}
    >
      <StatusDot tone={tone} label={statusWord(tone, null, true)} />
      <span className="truncate">{statusWord(tone, elapsed, pill)}</span>
    </span>
  );
}
