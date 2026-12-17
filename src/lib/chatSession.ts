// fase 4a: chat. Titolo e tempi di una sessione, puri: niente nomi cosmetici.
// - chat: il primo messaggio dell'utente, accorciato;
// - worker: il titolo del task;
// - solo terminale: il nome dell'avvio piu' il titolo che il terminale imposta (OSC).

import type { ChatItem } from "../bindings/ChatItem.ts";
import { splitAttachments } from "./chatAttachments.ts";

/** Lunghezza massima del titolo preso dal primo messaggio, in caratteri. */
export const TITLE_MAX = 60;

/** Testo accorciato a `max` caratteri con i puntini, sugli spazi se possibile. */
export function truncateTitle(text: string, max = TITLE_MAX): string {
  const chars = [...text];
  if (chars.length <= max) return text;
  const cut = chars.slice(0, max - 1).join("");
  const space = cut.lastIndexOf(" ");
  return `${(space > max * 0.6 ? cut.slice(0, space) : cut).trimEnd()}…`;
}

/** Il titolo dal primo messaggio dell'utente: prima riga non vuota, senza allegati; null se non c'e'. */
export function firstPromptTitle(items: Iterable<ChatItem>): string | null {
  for (const item of items) {
    if (item.kind !== "user") continue;
    const { body, attachments } = splitAttachments(item.text);
    const line = body
      .split("\n")
      .map((l) => l.replace(/\s+/g, " ").trim())
      .find((l) => l !== "");
    if (line) return truncateTitle(line);
    if (attachments.length > 0) return truncateTitle(attachments.map((a) => a.name).join(", "));
  }
  return null;
}

export interface TitleSources {
  /** Titolo del task, per un worker. */
  workerTitle?: string | null;
  /** Titolo dal primo messaggio della chat. */
  chatTitle?: string | null;
  /** Nome dell'avvio da cui e' nato il tab. */
  launchName?: string | null;
  /** Titolo impostato dal terminale (OSC). */
  terminalTitle?: string | null;
  /** Ultima risorsa: il nome del workspace. */
  workspaceName?: string | null;
}

/** Il titolo automatico della sessione, nell'ordine: task, chat, avvio + terminale, workspace. */
export function sessionTitle(s: TitleSources): string {
  const clean = (v: string | null | undefined) => v?.replace(/\s+/g, " ").trim() || null;
  const worker = clean(s.workerTitle);
  if (worker) return worker;
  const chat = clean(s.chatTitle);
  if (chat) return chat;
  const launch = clean(s.launchName);
  const terminal = clean(s.terminalTitle);
  if (launch && terminal && launch.toLowerCase() !== terminal.toLowerCase()) return `${launch} · ${terminal}`;
  return launch ?? terminal ?? clean(s.workspaceName) ?? "Sessione";
}

/** Tempo trascorso compatto per l'intestazione: "42s", "18m", "2h 05m". */
export function elapsedShort(ms: number): string {
  const s = Math.max(0, Math.floor(ms / 1000));
  if (s < 60) return `${s}s`;
  const m = Math.floor(s / 60);
  if (m < 60) return `${m}m`;
  const h = Math.floor(m / 60);
  return `${h}h ${String(m % 60).padStart(2, "0")}m`;
}

/** Tempo di lavoro preciso per "Al lavoro · 1m 12s". */
export function elapsedPrecise(ms: number): string {
  const s = Math.max(0, Math.floor(ms / 1000));
  if (s < 60) return `${s}s`;
  const m = Math.floor(s / 60);
  if (m < 60) return `${m}m ${String(s % 60).padStart(2, "0")}s`;
  return `${Math.floor(m / 60)}h ${String(m % 60).padStart(2, "0")}m`;
}

/** I quattro stati della sessione (piu' "ferma"), con il loro segno nell'intestazione. */
export type SessionDot = "run" | "wait" | "ok" | "err" | "idle";

const DOT_LABELS: Record<SessionDot, string> = {
  run: "Al lavoro",
  wait: "Aspetta te",
  ok: "Fatto",
  err: "Fallito",
  idle: "Ferma",
};

/**
 * Stati in cui un worker sta lavorando. Un worker riceve il prompt dalla riga di comando, quindi
 * l'agente del suo tab non passa mai da "Invio" e il tono resta fermo: lo dice solo il suo stato.
 */
const WORKER_WORKING = new Set(["starting", "running", "background", "delivering"]);

/**
 * Lo stato della sessione dal tono del tab e, per un worker, dal suo stato: un
 * worker fallito o completato lo dice anche se l'agente e' fermo, e uno che lavora
 * e' "al lavoro" anche se l'agente del tab non l'ha mai segnalato. Una richiesta
 * di risposta dell'agente vince sul lavoro.
 */
export function sessionDot(tone: "busy" | "idle" | "done" | "attention", workerStatus?: string | null): SessionDot {
  if (workerStatus === "failed") return "err";
  if (workerStatus === "completed") return "ok";
  if (workerStatus === "needs_input" || workerStatus === "awaiting_answer") return "wait";
  if (tone !== "attention" && workerStatus && WORKER_WORKING.has(workerStatus)) return "run";
  switch (tone) {
    case "busy":
      return "run";
    case "attention":
      return "wait";
    case "done":
      return "ok";
    case "idle":
      return "idle";
  }
}

export function sessionDotLabel(dot: SessionDot): string {
  return DOT_LABELS[dot];
}
