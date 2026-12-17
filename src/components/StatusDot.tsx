import { statusWord } from "../lib/status";
import type { StatusTone } from "../lib/status";
import { cn } from "../lib/utils";

export type { StatusTone };

/**
 * Pallino di stato: pulsa al lavoro, ha un alone quando aspetta te, pieno per fatto e fallito, vuoto se
 * inattivo (stili in index.css, `.status-dot`). Riconoscibile anche senza distinguere i colori.
 */
export default function StatusDot({
  tone,
  label,
  className,
}: {
  tone: StatusTone;
  label?: string;
  className?: string;
}) {
  const text = label ?? statusWord(tone, null, true);
  return (
    <span
      role="img"
      aria-label={text}
      title={text}
      data-tone={tone}
      className={cn("status-dot inline-block", className)}
    />
  );
}
