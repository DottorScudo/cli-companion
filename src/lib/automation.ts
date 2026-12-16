// Sessioni automatiche (worker avviati dallo scheduler dei task): metadati del
// tab, etichette di stato, tooltip ed esclusione dalla persistenza. Funzioni
// pure a zero dipendenze, importabili sia dall'app sia dai test `node --test`
// (type-stripping). Il backend e' src-tauri/src/automation/.

import type { AgentBot } from "../bindings/AgentBot.ts";
import type { AutomationTabInfo } from "../bindings/AutomationTabInfo.ts";
import type { WorkerStatus } from "../bindings/WorkerStatus.ts";
import { launchBotId } from "./botLaunch.ts";

export type { WorkerStatus };

/** Metadati di un tab automatico (worker di un task). */
export interface AutomationMeta {
  /** Titolo del task. */
  title: string;
  status: WorkerStatus;
  lastReport?: string;
  agentId: string;
  cwd?: string;
}

/** Skill del plugin che fa di un Bot un Task Intake (vedi agents/presets.rs). */
export const INTAKE_SKILL = "task-intake";

/** Skill del plugin che fa di un Bot il Project Manager (vedi agents/presets.rs). */
export const PROJECT_MANAGER_SKILL = "project-manager";

/** Badge dell'intestazione di un tab. */
export interface TabBadge {
  text: string;
  title: string;
  /** "intake" = tab di un Bot con la skill Task Intake (colore primary), "auto" = worker. */
  kind: "auto" | "intake";
}

/** Il tab è stato aperto da un Bot (fra `bots`) con la skill `skillId` del plugin? */
function isPluginSkillLaunch(
  launchId: string | null | undefined,
  bots: readonly Pick<AgentBot, "id" | "skill">[],
  skillId: string,
): boolean {
  const botId = launchBotId(launchId);
  const skill = botId === undefined ? undefined : bots.find((b) => b.id === botId)?.skill;
  return skill?.kind === "plugin" && skill.id === skillId;
}

/** Il tab è stato aperto da un Bot con la skill Task Intake (fra `bots`)? */
export function isIntakeLaunch(
  launchId: string | null | undefined,
  bots: readonly Pick<AgentBot, "id" | "skill">[],
): boolean {
  return isPluginSkillLaunch(launchId, bots, INTAKE_SKILL);
}

/** Il tab è stato aperto da un Bot con la skill Project Manager (fra `bots`)? */
export function isProjectManagerLaunch(
  launchId: string | null | undefined,
  bots: readonly Pick<AgentBot, "id" | "skill">[],
): boolean {
  return isPluginSkillLaunch(launchId, bots, PROJECT_MANAGER_SKILL);
}

/**
 * Badge dell'intestazione di un tab: AUTO per i worker, INTAKE per i tab di un
 * Bot con la skill Task Intake (`intake`, vedi `isIntakeLaunch`), nessuno per gli altri.
 */
export function tabBadge(tab: { automation?: unknown; intake?: boolean }): TabBadge | null {
  if (tab.automation) return { text: "AUTO", title: "Sessione automatica", kind: "auto" };
  if (tab.intake) {
    return { text: "INTAKE", title: "Task Intake: propone task per la coda", kind: "intake" };
  }
  return null;
}

/** Lunghezza massima dell'ultimo report nel tooltip. */
export const REPORT_TOOLTIP_MAX = 240;

/** Un tab e' automatico se ha i metadati dell'automazione. */
export function isAutomated(tab: { automation?: unknown }): boolean {
  return tab.automation !== undefined && tab.automation !== null;
}

const STATUS_WORDS: Record<WorkerStatus, string> = {
  starting: "in avvio",
  running: "in corso",
  background: "in background",
  needs_input: "aspetta",
  idle: "fermo",
  awaiting_answer: "aspetta una risposta",
  delivering: "in consegna",
  completed: "completato",
  failed: "fallito",
  closed: "chiuso",
};

/** Classe colore (token del tema) per ogni stato. */
const STATUS_CLASSES: Record<WorkerStatus, string> = {
  starting: "text-muted-foreground",
  running: "text-status-running",
  background: "text-status-running",
  needs_input: "text-status-attention",
  idle: "text-muted-foreground",
  awaiting_answer: "text-status-running",
  delivering: "text-status-running",
  completed: "text-status-finished",
  failed: "text-destructive",
  closed: "text-muted-foreground",
};

/** Parola italiana dello stato; uno stato sconosciuto si mostra com'e'. */
export function statusWord(status: string): { text: string; className: string } {
  return {
    text: STATUS_WORDS[status as WorkerStatus] ?? status,
    className: STATUS_CLASSES[status as WorkerStatus] ?? "text-muted-foreground",
  };
}

/** Accorcia il testo a `max` caratteri (spazi compattati), con "…" se tagliato. */
export function truncateReport(text: string, max: number = REPORT_TOOLTIP_MAX): string {
  const flat = text.replace(/\s+/g, " ").trim();
  return flat.length > max ? `${flat.slice(0, max - 1).trimEnd()}…` : flat;
}

/** Testo del tooltip dell'intestazione: titolo del task, stato e ultimo report troncato. */
export function automationTooltip(meta: AutomationMeta): string {
  const lines = [`Sessione automatica: ${meta.title}`, `Stato: ${statusWord(meta.status).text}`];
  const report = meta.lastReport ? truncateReport(meta.lastReport) : "";
  if (report) lines.push(`Ultimo report: ${report}`);
  return lines.join("\n");
}

/** Campi di `automation-update` usati per aggiornare i metadati. */
export type AutomationUpdateLike = Pick<AutomationTabInfo, "status" | "title" | "last_report">;

/**
 * Applica un aggiornamento ai metadati. Il report assente non cancella
 * l'ultimo noto; un titolo vuoto lascia quello attuale.
 */
export function applyAutomationUpdate(meta: AutomationMeta, u: AutomationUpdateLike): AutomationMeta {
  const title = u.title.trim() !== "" ? u.title : meta.title;
  const lastReport = u.last_report ? u.last_report : meta.lastReport;
  if (title === meta.title && lastReport === meta.lastReport && u.status === meta.status) {
    return meta;
  }
  return { ...meta, title, lastReport, status: u.status };
}

/** Tab da salvare nella sessione: gli automatici non si persistono ne' si ripristinano. */
export function persistableTabs<T extends { automation?: unknown }>(tabs: T[]): T[] {
  return tabs.filter((t) => !isAutomated(t));
}
