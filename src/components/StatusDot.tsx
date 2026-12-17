import type { TabStatus } from "../lib/agents";
import { statusWord } from "../lib/status";
import type { StatusTone } from "../lib/status";
import { cn } from "../lib/utils";

export type { StatusTone };

/** Tono del pallino per lo stato di una sessione. */
export function sessionTone(status: Pick<TabStatus, "icon" | "tone">): StatusTone {
  if (status.icon === "alert") return "wait";
  if (status.icon === "check") return "ok";
  return status.tone === "busy" ? "run" : "idle";
}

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
