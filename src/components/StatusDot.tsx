import type { TabStatus } from "../lib/agents";
import { cn } from "../lib/utils";

/** I quattro stati dell'interfaccia più "inattivo": al lavoro, aspetta te, fatto, fallito. */
export type StatusTone = "run" | "wait" | "ok" | "err" | "idle";

/** Tono del pallino per lo stato di una sessione. */
export function sessionTone(status: Pick<TabStatus, "icon" | "tone">): StatusTone {
  if (status.icon === "alert") return "wait";
  if (status.icon === "check") return "ok";
  return status.tone === "busy" ? "run" : "idle";
}

const TONE_LABEL: Record<StatusTone, string> = {
  run: "Al lavoro",
  wait: "Aspetta te",
  ok: "Fatto",
  err: "Fallito",
  idle: "Inattiva",
};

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
  return (
    <span
      role="img"
      aria-label={label ?? TONE_LABEL[tone]}
      title={label ?? TONE_LABEL[tone]}
      data-tone={tone}
      className={cn("status-dot inline-block", className)}
    />
  );
}
