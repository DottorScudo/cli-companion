// Testi dei task condivisi da "In attesa di te", dalla Home e dalle proposte: estratti della specifica,
// titoli delle dipendenze, motivo di un fallimento, tempo trascorso. Zero dipendenze di UI, importabili
// anche dai test `node --test`.

import { failReasonLabel, formatDuration } from "./board.ts";
import type { Task, TaskSpec } from "./board.ts";

// ---------------------------------------------------------------- testi

/** Una riga di testo senza simboli markdown (titoli, elenchi, enfasi, codice, link). */
export function stripMarkdown(text: string): string {
  return text
    .replace(/```[a-z0-9_-]*\n?/gi, " ")
    .replace(/!?\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/^\s{0,3}(#{1,6}|>|[-*+]|\d+[.)])\s+/gm, "")
    .replace(/[*_~`]+/g, "")
    .replace(/\s+/g, " ")
    .trim();
}

/** Estratto della specifica per la card di una proposta (senza markdown, accorciato a `max`). */
export function specExcerpt(spec: string, max = 180): string {
  const flat = stripMarkdown(spec);
  return flat.length > max ? `${flat.slice(0, max - 1).trimEnd()}…` : flat;
}

/** Titoli delle dipendenze se note (task in coda o della stessa proposta), altrimenti gli id. */
export function dependencyLabels(
  ids: string[],
  tasks: Pick<Task, "id" | "title">[],
  specs: readonly Pick<TaskSpec, "id" | "title">[] = [],
): string[] {
  return ids.map((id) => tasks.find((t) => t.id === id)?.title ?? specs.find((t) => t.id === id)?.title ?? id);
}

/** "Dipende da A, B" oppure null se non ha dipendenze. */
export function dependsOnText(labels: string[]): string | null {
  return labels.length === 0 ? null : `Dipende da ${labels.join(", ")}`;
}

/** Motivo del fallimento su una riga: quello strutturato, poi la nota dell'app o il riassunto del report. */
export function failureReason(task: Pick<Task, "status" | "fail_reason" | "note" | "report">): string {
  const raw = task.note?.trim() || task.report?.summary?.trim() || "";
  return [failReasonLabel(task), raw.replace(/\s+/g, " ")].filter(Boolean).join(" · ");
}

/** Tempo trascorso di un task in corso ("12m"); stringa vuota se non e' ancora partito. */
export function runningElapsed(task: Pick<Task, "started_at">, now: number): string {
  return task.started_at ? formatDuration(now - task.started_at) : "";
}
