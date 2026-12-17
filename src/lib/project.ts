// Vista Progetto (docs/PROJECT.MD): roadmap con avanzamento e ritardo, backlog con
// filtro, decisioni, storia ed etichette in italiano. Funzioni pure a zero
// dipendenze (solo i tipi generati), importabili sia dall'app sia dai test
// `node --test`. Le operazioni di una proposta, in forma leggibile, sono in `projectOps.ts`.

import type { BacklogItem } from "../bindings/BacklogItem.ts";
import type { BacklogKind } from "../bindings/BacklogKind.ts";
import type { Milestone } from "../bindings/Milestone.ts";
import type { MilestoneState } from "../bindings/MilestoneState.ts";
import type { ProjectAuthor } from "../bindings/ProjectAuthor.ts";
import type { ProjectDecision } from "../bindings/ProjectDecision.ts";
import type { ProjectEvent } from "../bindings/ProjectEvent.ts";
import type { ProjectEventKind } from "../bindings/ProjectEventKind.ts";
import type { ProjectGoal } from "../bindings/ProjectGoal.ts";
import type { ProjectView } from "../bindings/ProjectView.ts";
import type { TaskStatus } from "../bindings/TaskStatus.ts";

export type {
  BacklogItem,
  BacklogKind,
  Milestone,
  MilestoneState,
  ProjectAuthor,
  ProjectDecision,
  ProjectEvent,
  ProjectGoal,
  ProjectView,
};
export type { BacklogState } from "../bindings/BacklogState.ts";
export type { GoalState } from "../bindings/GoalState.ts";
export type { ProjectOp } from "../bindings/ProjectOp.ts";
export type { ProjectProposal } from "../bindings/ProjectProposal.ts";

// ---------------------------------------------------------------- avanzamento

/** Il minimo di un task che serve al progresso: l'obiettivo, lo stato e l'id. */
export interface LinkedTask {
  id: string;
  goal?: string;
  status: TaskStatus;
}

/** Avanzamento: `done` su `total`. */
export interface Progress {
  done: number;
  total: number;
}

/** Stati in cui un task collegato conta ancora come lavoro da fare (come `TaskLinks::progress` del backend). */
const OPEN_TASK_STATUSES: readonly TaskStatus[] = ["queued", "standby", "running"];

/**
 * Avanzamento di un obiettivo, con la stessa regola del backend: `done` sono i completamenti registrati, `total` è
 * `done` più i task collegati della board ancora da fare (in coda, in stand-by o in corso) e non già registrati. Un task fallito
 * non conta finché non riparte.
 */
export function goalProgress(goal: Pick<ProjectGoal, "id" | "completions">, tasks: readonly LinkedTask[]): Progress {
  const completed = new Set(goal.completions.map((c) => c.task_id));
  const pending = tasks.filter(
    (t) => t.goal === goal.id && OPEN_TASK_STATUSES.includes(t.status) && !completed.has(t.id),
  ).length;
  return { done: completed.size, total: completed.size + pending };
}

export function sumProgress(list: readonly Progress[]): Progress {
  return list.reduce((sum, p) => ({ done: sum.done + p.done, total: sum.total + p.total }), { done: 0, total: 0 });
}

/** Percentuale intera 0–100 (0 senza lavoro). */
export function progressPercent(p: Progress): number {
  return p.total === 0 ? 0 : Math.min(100, Math.floor((p.done / p.total) * 100));
}

/** "3/5 task", o "nessun task" se l'obiettivo non ne ha. */
export function progressLabel(p: Progress): string {
  return p.total === 0 ? "nessun task" : `${p.done}/${p.total} task`;
}

// ---------------------------------------------------------------- date

/** Data locale `YYYY-MM-DD` di un istante in millisecondi. */
export function localDate(ms: number): string {
  const d = new Date(ms);
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

const MONTHS = ["gen", "feb", "mar", "apr", "mag", "giu", "lug", "ago", "set", "ott", "nov", "dic"];
const DATE_PATTERN = /^(\d{4})-(\d{2})-(\d{2})$/;
const DAY_MS = 86_400_000;

/** "15 gen 2027" da `YYYY-MM-DD`; un testo che non è una data resta com'è. */
export function formatTargetDate(date: string): string {
  const m = DATE_PATTERN.exec(date);
  if (!m) return date;
  const month = MONTHS[Number(m[2]) - 1];
  return month === undefined ? date : `${Number(m[3])} ${month} ${m[1]}`;
}

/** Giorni interi tra due date `YYYY-MM-DD` (`to` − `from`); null se una non è una data. */
function daysBetween(from: string, to: string): number | null {
  const a = DATE_PATTERN.exec(from);
  const b = DATE_PATTERN.exec(to);
  if (!a || !b) return null;
  const utc = (m: RegExpExecArray) => Date.UTC(Number(m[1]), Number(m[2]) - 1, Number(m[3]));
  return Math.round((utc(b) - utc(a)) / DAY_MS);
}

/** Giorni di ritardo (>0) di una milestone non chiusa con la data obiettivo passata; null altrimenti. */
export function overdueDays(milestone: Pick<Milestone, "state" | "target_date">, today: string): number | null {
  if (milestone.state === "done" || !milestone.target_date) return null;
  const days = daysBetween(milestone.target_date, today);
  return days !== null && days > 0 ? days : null;
}

export function overdueLabel(days: number): string {
  return days === 1 ? "In ritardo di 1 giorno" : `In ritardo di ${days} giorni`;
}

// ---------------------------------------------------------------- roadmap

export interface RoadmapGoal {
  goal: ProjectGoal;
  progress: Progress;
}

export interface RoadmapMilestone {
  milestone: Milestone;
  goals: RoadmapGoal[];
  /** Somma dell'avanzamento dei suoi obiettivi. */
  progress: Progress;
  /** Giorni di ritardo, se la data è passata e la milestone non è chiusa. */
  overdueDays: number | null;
}

export interface Roadmap {
  milestones: RoadmapMilestone[];
  /** Obiettivi fuori dalla roadmap (anche quelli che puntano a una milestone che non c'è più). */
  unassigned: RoadmapGoal[];
}

/** La roadmap nell'ordine del progetto, con gli obiettivi raggruppati per milestone e il loro avanzamento. */
export function buildRoadmap(
  view: Pick<ProjectView, "milestones" | "goals">,
  tasks: readonly LinkedTask[],
  today: string,
): Roadmap {
  const withProgress = (goal: ProjectGoal): RoadmapGoal => ({ goal, progress: goalProgress(goal, tasks) });
  const known = new Set(view.milestones.map((m) => m.id));
  const milestones = view.milestones.map((milestone) => {
    const goals = view.goals.filter((g) => g.milestone === milestone.id).map(withProgress);
    return {
      milestone,
      goals,
      progress: sumProgress(goals.map((g) => g.progress)),
      overdueDays: overdueDays(milestone, today),
    };
  });
  const unassigned = view.goals.filter((g) => g.milestone === undefined || !known.has(g.milestone)).map(withProgress);
  return { milestones, unassigned };
}

export const MILESTONE_STATE_LABELS: Record<MilestoneState, string> = {
  draft: "Bozza",
  frozen: "Congelata",
  done: "Chiusa",
};

export const GOAL_STATE_LABELS: Record<ProjectGoal["state"], string> = {
  open: "Aperto",
  done: "Fatto",
  dropped: "Abbandonato",
};

// ---------------------------------------------------------------- backlog

export const BACKLOG_KINDS: readonly { id: BacklogKind; label: string }[] = [
  { id: "bug", label: "Bug" },
  { id: "feature", label: "Feature" },
  { id: "debt", label: "Debito" },
  { id: "idea", label: "Idea" },
];

export function backlogKindLabel(kind: BacklogKind): string {
  return BACKLOG_KINDS.find((k) => k.id === kind)?.label ?? kind;
}

/** Filtro del backlog: un tipo, o tutti. */
export type BacklogFilter = BacklogKind | "all";

export interface BacklogSections {
  /** Elementi da smistare che passano il filtro. */
  inbox: BacklogItem[];
  /** Tutti gli elementi da smistare, qualunque sia il filtro. */
  inboxTotal: number;
  /** Elementi accolti nel backlog che passano il filtro. */
  accepted: BacklogItem[];
  /** Tutti gli elementi accolti, qualunque sia il filtro. */
  acceptedTotal: number;
}

/** Inbox e backlog accolto, nell'ordine di arrivo; gli elementi chiusi non compaiono. */
export function backlogSections(view: Pick<ProjectView, "backlog">, filter: BacklogFilter): BacklogSections {
  const open = view.backlog.filter((i) => i.state !== "closed");
  const passes = (i: BacklogItem) => filter === "all" || i.kind === filter;
  const inboxAll = open.filter((i) => i.state === "inbox");
  const acceptedAll = open.filter((i) => i.state === "backlog");
  return {
    inbox: inboxAll.filter(passes),
    inboxTotal: inboxAll.length,
    accepted: acceptedAll.filter(passes),
    acceptedTotal: acceptedAll.length,
  };
}

/** Conteggio di un elenco filtrato: "3", o "2 di 5" se il filtro ne nasconde. */
export function countLabel(shown: number, total: number): string {
  return shown === total ? String(total) : `${shown} di ${total}`;
}

// ---------------------------------------------------------------- provenienza

/** Chi ha portato una modifica, in italiano: "Utente", "Task <id>", "Project Manager". */
export function authorLabel(author: ProjectAuthor): string {
  switch (author.kind) {
    case "user":
      return "Utente";
    case "task":
      return `Task ${author.id}`;
    case "pm":
      return "Project Manager";
  }
}

/** L'id del task, se l'autore è un task. */
export function authorTaskId(author: ProjectAuthor): string | null {
  return author.kind === "task" ? author.id : null;
}

// ---------------------------------------------------------------- decisioni

export interface DecisionRow {
  decision: ProjectDecision;
  /** Superata da un'altra decisione. */
  superseded: boolean;
  /** La decisione che la sostituisce, se esiste ancora. */
  replacement: ProjectDecision | null;
}

/** Decisioni dalla più recente; le superate portano il rimando alla nuova. */
export function decisionRows(view: Pick<ProjectView, "decisions">): DecisionRow[] {
  const byId = new Map(view.decisions.map((d) => [d.id, d]));
  return view.decisions
    .map((decision, index) => ({ decision, index }))
    .sort((a, b) => b.decision.decided_at - a.decision.decided_at || b.index - a.index)
    .map(({ decision }) => ({
      decision,
      superseded: decision.superseded_by !== undefined,
      replacement: decision.superseded_by === undefined ? null : (byId.get(decision.superseded_by) ?? null),
    }));
}

// ---------------------------------------------------------------- storia

/** Quanti eventi mostra la storia (il file ne conserva molti di più). */
export const HISTORY_SHOWN = 50;

export const EVENT_LABELS: Record<ProjectEventKind, string> = {
  milestone_created: "Milestone creata",
  milestone_updated: "Milestone modificata",
  milestone_frozen: "Milestone congelata",
  milestone_unfrozen: "Milestone scongelata",
  milestone_done: "Milestone chiusa",
  milestone_removed: "Milestone rimossa",
  roadmap_reordered: "Roadmap riordinata",
  goal_created: "Obiettivo creato",
  goal_updated: "Obiettivo modificato",
  goal_removed: "Obiettivo rimosso",
  backlog_created: "Aggiunto al backlog",
  backlog_updated: "Backlog aggiornato",
  backlog_closed: "Chiuso nel backlog",
  backlog_removed: "Rimosso dal backlog",
  decision_added: "Decisione presa",
  decision_superseded: "Decisione superata",
  replanned: "Ripianificazione",
  proposal_approved: "Proposta approvata",
  proposal_discarded: "Proposta scartata",
  task_completed: "Task completato",
  task_failed: "Task fallito",
  review_issues: "Revisione con problemi",
};

/** Gli ultimi `limit` eventi, dal più recente (la storia del file è in ordine di arrivo). */
export function recentHistory(view: Pick<ProjectView, "history">, limit: number = HISTORY_SHOWN): ProjectEvent[] {
  return view.history.slice(-limit).reverse();
}

// ---------------------------------------------------------------- vista

/** Il progetto non ha niente dentro (né proposte in attesa): si mostra lo stato vuoto. */
export function isProjectEmpty(view: ProjectView): boolean {
  return (
    view.milestones.length === 0 &&
    view.goals.length === 0 &&
    view.backlog.length === 0 &&
    view.decisions.length === 0 &&
    view.proposals.length === 0 &&
    view.history.length === 0
  );
}

/** Titolo di un obiettivo dal suo id; l'id stesso se l'obiettivo non c'è (più). */
export function goalTitle(view: Pick<ProjectView, "goals"> | null | undefined, id: string): string {
  return view?.goals.find((g) => g.id === id)?.title ?? id;
}
