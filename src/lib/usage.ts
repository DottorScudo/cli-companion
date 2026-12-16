// Utilizzo del coding agent: limiti di abbonamento (5 ore / settimana) e token
// per sessione. Logica pura, a zero dipendenze: importabile dall'app e dai
// test `node --test`. I tipi dei dati del backend sono generati (src/bindings).

import type { AgentEnvStatus } from "../bindings/AgentEnvStatus.ts";
import type { AgentProfile } from "../bindings/AgentProfile.ts";
import type { Capability } from "../bindings/Capability.ts";
import type { LimitWindow } from "../bindings/LimitWindow.ts";
import type { SessionUsage } from "../bindings/SessionUsage.ts";
import type { TokenTotals } from "../bindings/TokenTotals.ts";
import type { UsageLimitsReply } from "../bindings/UsageLimitsReply.ts";
import { agentRowKey } from "./agents.ts";

// ---------------------------------------------------------------------------
// Formattazione
// ---------------------------------------------------------------------------

function oneDecimal(x: number): string {
  return (Math.round(x * 10) / 10).toString().replace(".", ",");
}

/** Numero compatto: `950`, `1,2k`, `12k`, `1,2M`, `12M`. */
export function formatTokens(n: number): string {
  if (!Number.isFinite(n) || n <= 0) return "0";
  if (n < 1000) return String(Math.round(n));
  if (n < 1_000_000) {
    const k = n / 1000;
    if (k < 9.95) return `${oneDecimal(k)}k`;
    if (Math.round(k) < 1000) return `${Math.round(k)}k`;
  }
  const m = n / 1_000_000;
  return m < 9.95 ? `${oneDecimal(m)}M` : `${Math.round(m)}M`;
}

export type LimitSeverity = "normal" | "warning" | "critical";

/** `< 80` normale, `>= 80` attenzione, `>= 100` critico. */
export function limitSeverity(percentage: number): LimitSeverity {
  if (percentage >= 100) return "critical";
  if (percentage >= 80) return "warning";
  return "normal";
}

const pad2 = (n: number) => String(n).padStart(2, "0");

/** Reset: oggi `HH:MM` (ora locale), altrimenti `DD/MM`; assente/non valido = `null`. */
export function formatReset(iso: string | null | undefined, now: Date = new Date()): string | null {
  if (!iso) return null;
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return null;
  const sameDay =
    d.getFullYear() === now.getFullYear() && d.getMonth() === now.getMonth() && d.getDate() === now.getDate();
  return sameDay ? `${pad2(d.getHours())}:${pad2(d.getMinutes())}` : `${pad2(d.getDate())}/${pad2(d.getMonth() + 1)}`;
}

/** Data e ora complete del reset, per il tooltip. */
export function formatResetFull(iso: string | null | undefined): string | null {
  if (!iso) return null;
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return null;
  return `${pad2(d.getDate())}/${pad2(d.getMonth() + 1)}/${d.getFullYear()} ${pad2(d.getHours())}:${pad2(d.getMinutes())}`;
}

// ---------------------------------------------------------------------------
// Integrazioni con i limiti di utilizzo
// ---------------------------------------------------------------------------

/** Capability che un'integrazione dichiara se espone i limiti di utilizzo. */
const USAGE_LIMITS_CAPABILITY: Capability = "usage-limits";

/** Campi di `AgentProfile` usati per i limiti. */
export type UsageProfileLike = Pick<AgentProfile, "agent_id" | "agent_name" | "capabilities" | "usage_limits_notice">;

/** Una coppia (agente, ambiente) di cui leggere i limiti. */
export interface UsageTarget<E> {
  /** Chiave stabile della coppia (stessa di `agentRowKey`). */
  key: string;
  agentName: string;
  env: E;
}

/** Coppie (agente, ambiente) con l'agente installato il cui profilo dichiara i limiti di utilizzo. */
export function usageTargets<E extends Pick<AgentEnvStatus, "agent_id" | "env_key" | "found" | "installed">>(
  profiles: UsageProfileLike[],
  envs: E[],
): UsageTarget<E>[] {
  const targets: UsageTarget<E>[] = [];
  for (const env of envs) {
    if (!env.found || !env.installed) continue;
    const profile = profiles.find((p) => p.agent_id === env.agent_id);
    if (!profile?.capabilities.includes(USAGE_LIMITS_CAPABILITY)) continue;
    targets.push({ key: agentRowKey(env), agentName: profile.agent_name, env });
  }
  return targets;
}

/** Avvisi sui limiti dichiarati dalle integrazioni: senza doppioni, nell'ordine dei profili. */
export function usageLimitsNotices(profiles: Pick<UsageProfileLike, "usage_limits_notice">[]): string[] {
  const notices = profiles.flatMap((p) => (p.usage_limits_notice ? [p.usage_limits_notice] : []));
  return [...new Set(notices)];
}

// ---------------------------------------------------------------------------
// Limiti in fondo alla sidebar
// ---------------------------------------------------------------------------

/** Un indicatore sottile per agente e finestra (5 ore / settimana), con percentuale e reset. */
export interface UsageMeter {
  /** Chiave stabile: coppia (agente, ambiente) e finestra. */
  key: string;
  /** "Claude Code · 5 ore"; con più ambienti dello stesso agente anche l'ambiente ("Claude Code WSL · settimana"). */
  label: string;
  /** Riempimento della barra, 0–100; `null` = nessuna barra (accesso scaduto). */
  percent: number | null;
  /** "45% · 14:20", oppure il suggerimento "apri <agente>". */
  value: string;
  /** Colore: normale, ambra da 80%, rosso da 100%; `muted` per il suggerimento. */
  severity: LimitSeverity | "muted";
  title: string;
}

function windowMeter(key: string, name: string, long: string, short: string, w: LimitWindow, now: Date): UsageMeter {
  const pct = Math.round(w.used_percentage);
  const reset = formatReset(w.resets_at, now);
  const full = formatResetFull(w.resets_at);
  return {
    key,
    label: `${name} · ${short}`,
    percent: Math.max(0, Math.min(100, w.used_percentage)),
    value: `${pct}%${reset ? ` · ${reset}` : ""}`,
    severity: limitSeverity(w.used_percentage),
    title: `${name}, ${long}: ${oneDecimal(w.used_percentage)}% usato${full ? `\nSi azzera il ${full}` : ""}`,
  };
}

/** Indicatori della risposta di una coppia (agente, ambiente); vuoto = nascosta. */
function replyMeters(key: string, name: string, agentName: string, reply: UsageLimitsReply, now: Date): UsageMeter[] {
  if (reply.state === "expired") {
    return [
      {
        key: `${key}:expired`,
        label: `${name} · 5 ore`,
        percent: null,
        value: `apri ${agentName}`,
        severity: "muted",
        title: reply.message?.trim() || `Accesso scaduto: apri ${agentName} per rinnovarlo.`,
      },
    ];
  }
  if (reply.state !== "ok") return [];
  const meters: UsageMeter[] = [];
  if (reply.five_hour) meters.push(windowMeter(`${key}:5h`, name, "limite delle 5 ore", "5 ore", reply.five_hour, now));
  if (reply.seven_day) {
    meters.push(windowMeter(`${key}:7d`, name, "limite settimanale", "settimana", reply.seven_day, now));
  }
  return meters;
}

/**
 * Indicatori della sidebar, nell'ordine delle coppie (agente, ambiente). Il nome dell'ambiente compare solo
 * quando lo stesso agente ha i limiti visibili in più ambienti.
 */
export interface UsageMeterEntry {
  key: string;
  agentName: string;
  /** Ambiente (sigla del badge), mostrato solo con più ambienti dello stesso agente. */
  label: string;
  reply: UsageLimitsReply | null | undefined;
}

export function usageMeters(entries: UsageMeterEntry[], now: Date = new Date()): UsageMeter[] {
  const visible: Array<UsageMeterEntry & { reply: UsageLimitsReply }> = [];
  for (const e of entries) {
    if (e.reply && (e.reply.state === "ok" || e.reply.state === "expired")) visible.push({ ...e, reply: e.reply });
  }
  const perAgent = new Map<string, number>();
  for (const e of visible) perAgent.set(e.agentName, (perAgent.get(e.agentName) ?? 0) + 1);
  return visible.flatMap((e) => {
    const name = (perAgent.get(e.agentName) ?? 0) > 1 ? `${e.agentName} ${e.label}` : e.agentName;
    return replyMeters(e.key, name, e.agentName, e.reply, now);
  });
}

// ---------------------------------------------------------------------------
// Intestazione del pannello
// ---------------------------------------------------------------------------

const sumInput = (t: TokenTotals) => t.input_tokens + t.cache_read_tokens + t.cache_creation_tokens;

/** `↑ 1,2M ↓ 45k · ctx 82k` (input comprensivo della cache). */
export function usageText(u: SessionUsage): string {
  return `↑ ${formatTokens(sumInput(u.main))} ↓ ${formatTokens(u.main.output_tokens)} · ctx ${formatTokens(u.context_tokens)}`;
}

/** Tooltip su più righe con il dettaglio dei token. */
export function usageTooltip(u: SessionUsage): string {
  const lines = [
    `Input: ${formatTokens(u.main.input_tokens)}`,
    `Output: ${formatTokens(u.main.output_tokens)}`,
    `Cache letta: ${formatTokens(u.main.cache_read_tokens)}`,
    `Cache scritta: ${formatTokens(u.main.cache_creation_tokens)}`,
    `Contesto: ${formatTokens(u.context_tokens)}`,
  ];
  if (u.model) lines.push(`Modello: ${u.model}`);
  lines.push(`Messaggi: ${u.messages}`);
  const s = u.subagents;
  if (sumInput(s) + s.output_tokens > 0) {
    lines.push(`Subagent: ↑ ${formatTokens(sumInput(s))} ↓ ${formatTokens(s.output_tokens)}`);
  }
  return lines.join("\n");
}

// ---------------------------------------------------------------------------
// Politica di polling
// ---------------------------------------------------------------------------

/** Limiti: ogni 3 minuti. */
export const LIMITS_POLL_MS = 180_000;
/** Utilizzo di sessione: ogni 20 s mentre l'agente lavora. */
export const SESSION_POLL_MS = 20_000;

/** Eventi dopo i quali si rilegge l'utilizzo della sessione. */
export function shouldRefreshSessionUsage(event: string): boolean {
  return event === "finished" || event === "needs-input" || event === "session-start";
}

/** Intervallo di polling per la fase del tab (`null` = nessun polling periodico). */
export function sessionPollInterval(phase: string | undefined): number | null {
  return phase === "running" ? SESSION_POLL_MS : null;
}

/** Chiave dell'ambiente di un workspace: "windows" o il nome della distro WSL. */
export function workspaceEnvKey(ws: { kind: string; distro?: string | null }): string {
  return ws.kind === "wsl" && ws.distro ? ws.distro : "windows";
}
