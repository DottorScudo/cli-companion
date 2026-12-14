// Le operazioni di una proposta di progetto (docs/PROJECT.MD, "Proposte"), in
// forma leggibile per la scheda di approvazione. Funzioni pure a zero
// dipendenze, importabili sia dall'app sia dai test `node --test`.

import type { BacklogPatch } from "../bindings/BacklogPatch.ts";
import type { GoalPatch } from "../bindings/GoalPatch.ts";
import type { MilestonePatch } from "../bindings/MilestonePatch.ts";
import type { ProjectOp } from "../bindings/ProjectOp.ts";
import type { ProjectProposal } from "../bindings/ProjectProposal.ts";
import type { ProjectView } from "../bindings/ProjectView.ts";
import { backlogKindLabel, formatTargetDate } from "./project.ts";

/** Una riga della scheda: cosa fa l'operazione e, se tocca una milestone congelata, il motivo della ripianificazione. */
export interface OpLine {
  text: string;
  /** Motivo della ripianificazione di una milestone congelata (`replan.reason`); null se non lo è. */
  replan: string | null;
}

type Entity = "milestone" | "goal" | "backlog" | "decision";
type Titles = Record<Entity, Map<string, string>>;

const quote = (title: string): string => `«${title}»`;

/**
 * Titoli per id: quelli del progetto di adesso, poi quelli creati dalla proposta stessa (che possono riferirsi a
 * un elemento che ancora non esiste). Una proposta può anche rinominare: il titolo nuovo vale per le righe dopo.
 */
function collectTitles(view: Pick<ProjectView, "milestones" | "goals" | "backlog" | "decisions">): Titles {
  const titles = (items: readonly { id: string; title: string }[]) => new Map(items.map((i) => [i.id, i.title]));
  return {
    milestone: titles(view.milestones),
    goal: titles(view.goals),
    backlog: titles(view.backlog),
    decision: titles(view.decisions),
  };
}

function nameOf(titles: Titles, entity: Entity, id: string): string {
  return quote(titles[entity].get(id) ?? id);
}

function remember(titles: Titles, entity: Entity, id: string, title: string): void {
  titles[entity].set(id, title);
}

function milestonePatchParts(set: MilestonePatch): string[] {
  const parts: string[] = [];
  if (set.title !== undefined) parts.push(`titolo ${quote(set.title)}`);
  if (set.description !== undefined) parts.push("descrizione");
  if (set.target_date !== undefined) {
    parts.push(
      set.target_date === null ? "senza data obiettivo" : `data obiettivo ${formatTargetDate(set.target_date)}`,
    );
  }
  return parts;
}

const GOAL_STATE_PHRASES: Record<NonNullable<GoalPatch["state"]>, string> = {
  open: "riaperto",
  done: "segnato come fatto",
  dropped: "abbandonato",
};

function goalPatchParts(set: GoalPatch, titles: Titles): string[] {
  const parts: string[] = [];
  if (set.title !== undefined) parts.push(`titolo ${quote(set.title)}`);
  if (set.description !== undefined) parts.push("descrizione");
  if (set.milestone !== undefined) {
    parts.push(
      set.milestone === null
        ? "tolto dalla milestone"
        : `spostato nella milestone ${nameOf(titles, "milestone", set.milestone)}`,
    );
  }
  if (set.state !== undefined) parts.push(GOAL_STATE_PHRASES[set.state]);
  return parts;
}

const BACKLOG_STATE_PHRASES: Record<NonNullable<BacklogPatch["state"]>, string> = {
  inbox: "rimesso in inbox",
  backlog: "accolto nel backlog",
  closed: "chiuso",
};

function backlogPatchParts(set: BacklogPatch, titles: Titles): string[] {
  const parts: string[] = [];
  if (set.kind !== undefined) parts.push(`tipo ${backlogKindLabel(set.kind).toLowerCase()}`);
  if (set.title !== undefined) parts.push(`titolo ${quote(set.title)}`);
  if (set.body !== undefined) parts.push("testo");
  if (set.goal !== undefined) {
    parts.push(
      set.goal === null ? "tolto dall'obiettivo" : `promosso all'obiettivo ${nameOf(titles, "goal", set.goal)}`,
    );
  }
  if (set.state !== undefined) parts.push(BACKLOG_STATE_PHRASES[set.state]);
  return parts;
}

/** "Verbo: a, b, c", o solo il verbo se la patch non ha campi leggibili. */
function withParts(head: string, parts: readonly string[]): string {
  return parts.length === 0 ? head : `${head}: ${parts.join(", ")}`;
}

const MILESTONE_STATE_VERBS = { draft: "Scongela", frozen: "Congela", done: "Chiudi" } as const;

/** La riga di un'operazione; `titles` si aggiorna con ciò che l'operazione crea o rinomina. */
function describeOne(op: ProjectOp, titles: Titles): OpLine {
  const line = (text: string, replan?: { reason: string }): OpLine => ({ text, replan: replan?.reason ?? null });
  switch (op.op) {
    case "create_milestone": {
      remember(titles, "milestone", op.id, op.title);
      const date = op.target_date ? ` (data obiettivo ${formatTargetDate(op.target_date)})` : "";
      return line(`Crea la milestone ${quote(op.title)}${date}`);
    }
    case "update_milestone": {
      const head = `Modifica la milestone ${nameOf(titles, "milestone", op.id)}`;
      const text = withParts(head, milestonePatchParts(op.set));
      if (op.set.title !== undefined) remember(titles, "milestone", op.id, op.set.title);
      return line(text, op.replan);
    }
    case "set_milestone_state":
      return line(`${MILESTONE_STATE_VERBS[op.state]} la milestone ${nameOf(titles, "milestone", op.id)}`, op.replan);
    case "reorder_roadmap":
      return line(`Riordina la roadmap: ${op.order.map((id) => nameOf(titles, "milestone", id)).join(" → ")}`);
    case "remove_milestone":
      return line(`Rimuovi la milestone ${nameOf(titles, "milestone", op.id)}`, op.replan);
    case "create_goal": {
      remember(titles, "goal", op.id, op.title);
      const where = op.milestone ? ` nella milestone ${nameOf(titles, "milestone", op.milestone)}` : "";
      return line(`Crea l'obiettivo ${quote(op.title)}${where}`, op.replan);
    }
    case "update_goal": {
      const text = withParts(`Modifica l'obiettivo ${nameOf(titles, "goal", op.id)}`, goalPatchParts(op.set, titles));
      if (op.set.title !== undefined) remember(titles, "goal", op.id, op.set.title);
      return line(text, op.replan);
    }
    case "remove_goal":
      return line(`Rimuovi l'obiettivo ${nameOf(titles, "goal", op.id)}`, op.replan);
    case "create_backlog_item": {
      remember(titles, "backlog", op.id, op.title);
      const goal = op.goal ? `, per l'obiettivo ${nameOf(titles, "goal", op.goal)}` : "";
      const target = op.state === "backlog" ? "al backlog" : op.state === "closed" ? "(già chiuso)" : "all'inbox";
      return line(`Aggiungi ${target} ${backlogKindLabel(op.kind).toLowerCase()} ${quote(op.title)}${goal}`);
    }
    case "update_backlog_item": {
      const text = withParts(
        `Modifica l'elemento del backlog ${nameOf(titles, "backlog", op.id)}`,
        backlogPatchParts(op.set, titles),
      );
      if (op.set.title !== undefined) remember(titles, "backlog", op.id, op.set.title);
      return line(text);
    }
    case "remove_backlog_item":
      return line(`Rimuovi dal backlog ${nameOf(titles, "backlog", op.id)}`);
    case "add_decision": {
      remember(titles, "decision", op.id, op.title);
      return line(`Registra la decisione ${quote(op.title)}`);
    }
    case "supersede_decision":
      return line(
        `La decisione ${nameOf(titles, "decision", op.id)} è sostituita da ${nameOf(titles, "decision", op.by)}`,
      );
    default:
      return assertNever(op);
  }
}

function assertNever(op: never): never {
  throw new Error(`operazione di progetto sconosciuta: ${JSON.stringify(op)}`);
}

/**
 * Le operazioni della proposta nell'ordine in cui si applicano, una riga ciascuna. I nomi si risolvono sul progetto
 * di adesso e sulle creazioni della proposta; un id che non si trova resta com'è.
 */
export function describeOps(
  proposal: Pick<ProjectProposal, "operations">,
  view: Pick<ProjectView, "milestones" | "goals" | "backlog" | "decisions"> | null | undefined,
): OpLine[] {
  const titles = collectTitles(view ?? { milestones: [], goals: [], backlog: [], decisions: [] });
  return proposal.operations.map((op) => describeOne(op, titles));
}

/** Motivi delle ripianificazioni di milestone congelate nella proposta (vuoto = nessuna). */
export function replanReasons(proposal: Pick<ProjectProposal, "operations">): string[] {
  const reasons = new Set<string>();
  for (const op of proposal.operations) {
    if ("replan" in op && op.replan) reasons.add(op.replan.reason);
  }
  return [...reasons];
}

/** La proposta ripianifica una milestone congelata: va evidenziata. */
export function isReplanProposal(proposal: Pick<ProjectProposal, "operations">): boolean {
  return replanReasons(proposal).length > 0;
}
