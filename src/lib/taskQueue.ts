// Coda dei task a colpo d'occhio (sezione Task e overlay sulla chat): uno slot per worker con la sua fase,
// i task che partono dopo (numerati, il primo pronto in evidenza), ciò che è finito di recente e i filtri
// della sezione. Funzioni pure a zero dipendenze di UI (solo board.ts e taskBot.ts), importabili sia
// dall'app sia dai test `node --test`: il tempo è passato dal chiamante.

import {
  blockedByLabel,
  doneTasks,
  failedTasks,
  hasPendingQuestion,
  isParallel,
  isWaiting,
  prUrl,
  runningTasks,
  shortReport,
} from "./board.ts";
import type { BoardView, DeliveryMode, Task, TaskKind } from "./board.ts";
import { TASK_KIND_LABELS } from "./taskBot.ts";
import type { TaskPhase } from "../bindings/TaskPhase.ts";

// ---------------------------------------------------------------- fasi

export const PHASE_LABELS: Readonly<Record<TaskPhase, string>> = {
  preparing: "Prepara",
  working: "Lavora",
  verifying: "Verifica",
  delivering: "Consegna",
};

/** Le fasi nell'ordine in cui si attraversano. */
const PHASE_ORDER: readonly TaskPhase[] = ["preparing", "working", "verifying", "delivering"];

/**
 * Le fasi da mostrare per un task: Prepara · Lavora · Verifica · Consegna, ma Verifica solo se il task richiede
 * gli E2E (o è già lì: una fase in corso non sparisce).
 */
export function visiblePhases(task: Pick<Task, "e2e" | "phase">): TaskPhase[] {
  const verify = task.e2e === true || task.phase === "verifying";
  return PHASE_ORDER.filter((p) => p !== "verifying" || verify);
}

/**
 * La fase di un task in corso. La dà il backend (`phase`); se manca (backend più vecchio) la si ricava da
 * ciò che si sa: setup in corso = Prepara, worker in consegna = Consegna, altrimenti Lavora.
 */
export function currentPhase(task: Pick<Task, "phase" | "preparing" | "worker_status">): TaskPhase {
  if (task.phase) return task.phase;
  if (task.preparing) return "preparing";
  if (task.worker_status === "delivering") return "delivering";
  return "working";
}

export type PhaseState = "done" | "current" | "todo";

export interface PhaseStep {
  phase: TaskPhase;
  label: string;
  state: PhaseState;
}

/** Le barre di fase di un task in corso: fatte, quella attuale, da fare. Vuote per un task che non è in corso. */
export function phaseSteps(task: Pick<Task, "status" | "e2e" | "phase" | "preparing" | "worker_status">): PhaseStep[] {
  if (task.status !== "running") return [];
  const phases = visiblePhases(task);
  const at = Math.max(0, phases.indexOf(currentPhase(task)));
  return phases.map((phase, i) => ({
    phase,
    label: PHASE_LABELS[phase],
    state: i < at ? "done" : i === at ? "current" : "todo",
  }));
}

/** "Lavora · 2 di 4" per il dettaglio; `null` se il task non è in corso. */
export function phaseText(task: Parameters<typeof phaseSteps>[0]): string | null {
  const steps = phaseSteps(task);
  const at = steps.findIndex((s) => s.state === "current");
  return at < 0 ? null : `${steps[at].label} · ${at + 1} di ${steps.length}`;
}

// ---------------------------------------------------------------- attesa dell'utente e attività

/** Il worker di un task in corso aspetta l'utente: una domanda, un permesso o una risposta nella sua sessione. */
export function waitsForUser(task: Pick<Task, "status" | "attention" | "question" | "worker_status">): boolean {
  if (task.status !== "running") return false;
  return (
    task.attention ||
    hasPendingQuestion(task) ||
    task.worker_status === "needs_input" ||
    task.worker_status === "awaiting_answer"
  );
}

/** Cosa fa adesso un task in corso, in una riga: la domanda o il permesso se aspetta, altrimenti l'ultimo passo. */
export function activityLine(
  task: Pick<Task, "question" | "worker_status" | "preparing" | "last_report" | "phase">,
): string {
  if (hasPendingQuestion(task)) return "Ha una domanda per te";
  if (task.worker_status === "needs_input") return "Chiede un permesso";
  if (task.preparing) return task.preparing;
  const report = shortReport(task, 90);
  if (report) return report;
  switch (task.phase) {
    case "preparing":
      return "Prepara l'ambiente";
    case "verifying":
      return "Esegue gli E2E";
    case "delivering":
      return "Consegna il lavoro";
    default:
      return "Sta lavorando";
  }
}

// ---------------------------------------------------------------- tipo del task

/** Il tipo del task da mostrare in un badge: niente per un task di lavoro. */
export function kindBadgeLabel(task: Pick<Task, "kind">): string | null {
  return task.kind && task.kind !== "work" ? TASK_KIND_LABELS[task.kind] : null;
}

// ---------------------------------------------------------------- slot

/** Quanti worker può avere la coda: il limite in parallelo, uno solo se si consegna in seriale. Mai meno di quanti lavorano. */
export function workerCapacity(board: Pick<BoardView, "tasks" | "delivery" | "max_parallel">): number {
  const limit = isParallel(board.delivery) ? board.max_parallel : 1;
  return Math.max(limit, runningTasks(board).length);
}

export interface Slot {
  /** Posizione da 0: "Worker 1"… */
  index: number;
  /** Il task che occupa lo slot; `null` = libero. */
  task: Task | null;
}

/** I task in corso, quello partito prima per primo (l'ordine non salta quando uno finisce). */
export function workingTasks(board: Pick<BoardView, "tasks">): Task[] {
  return runningTasks(board)
    .map((task, order) => ({ task, order }))
    .sort((a, b) => (a.task.started_at ?? Infinity) - (b.task.started_at ?? Infinity) || a.order - b.order)
    .map((x) => x.task);
}

/** Uno slot per ogni worker: i task in corso nei primi, i liberi (tratteggiati) dopo. */
export function queueSlots(board: Pick<BoardView, "tasks" | "delivery" | "max_parallel">): Slot[] {
  const working = workingTasks(board);
  return Array.from({ length: workerCapacity(board) }, (_, index) => ({ index, task: working[index] ?? null }));
}

/** Stato della coda in una riga: attiva (con quanti worker occupati), in pausa o ferma fuori fascia oraria. */
export interface QueueHeadline {
  tone: "active" | "paused" | "outside";
  text: string;
  working: number;
  capacity: number;
}

export function queueHeadline(
  board: Pick<BoardView, "tasks" | "delivery" | "max_parallel" | "paused" | "schedule_blocked">,
): QueueHeadline {
  const working = runningTasks(board).length;
  const capacity = workerCapacity(board);
  if (board.paused) return { tone: "paused", text: "Coda in pausa", working, capacity };
  if (board.schedule_blocked) {
    return { tone: "outside", text: "Fuori fascia oraria: nessun nuovo task parte", working, capacity };
  }
  return { tone: "active", text: `Coda attiva · ${working} di ${capacity} worker occupati`, working, capacity };
}

// ---------------------------------------------------------------- Dopo

/** Il task in coda può partire: non aspetta nessuno e non è bloccato da un fallimento. */
export function isReady(task: Pick<Task, "status" | "waiting_on" | "blocked_by">): boolean {
  return task.status === "queued" && task.waiting_on.length === 0 && task.blocked_by.length === 0;
}

/** Il primo task della coda che può partire; `null` se non ce n'è. */
export function firstReady(tasks: readonly Task[]): Task | null {
  return tasks.find(isReady) ?? null;
}

/** Posizione (da 1) di ogni task Da fare nella coda. */
export function positionsOf(tasks: readonly Pick<Task, "id" | "status">[]): Map<string, number> {
  const map = new Map<string, number>();
  for (const t of tasks) if (t.status === "queued") map.set(t.id, map.size + 1);
  return map;
}

/**
 * Perché un task in coda (o in stand-by) aspetta: "dopo 2, 3" (le posizioni dei task in coda da cui
 * dipende), il titolo se da cui dipende è già in corso, "X (in stand-by)" se aspetta un task trattenuto
 * (non partirà da solo), o "bloccato da X" se un task da cui dipende è fallito; `null` se non aspetta nessuno.
 */
export function holdText(
  task: Pick<Task, "status" | "waiting_on" | "blocked_by">,
  tasks: Pick<Task, "id" | "title" | "status">[],
  positions: ReadonlyMap<string, number>,
): string | null {
  if (!isWaiting(task.status)) return null;
  const blocked = blockedByLabel(task, tasks);
  if (blocked) return blocked;
  if (task.waiting_on.length === 0) return null;
  const parts = task.waiting_on.map((id) => {
    const pos = positions.get(id);
    if (pos !== undefined) return `#${pos}`;
    const dep = tasks.find((t) => t.id === id);
    if (!dep) return id;
    return dep.status === "standby" ? `${dep.title} (in stand-by)` : dep.title;
  });
  return `dopo ${parts.join(", ")}`;
}

export interface QueueRow {
  task: Task;
  /** Posizione da 1 nella coda intera (anche con un filtro attivo). */
  position: number;
  /** Può partire. */
  ready: boolean;
  /** È il primo pronto. */
  first: boolean;
  /** "dopo 2" / "bloccato da X"; `null` se può partire. */
  hold: string | null;
}

/** Le righe di "Dopo": i task Da fare nell'ordine di partenza, con posizione, stato e motivo dell'attesa. */
export function queueRows(tasks: Task[]): QueueRow[] {
  const queued = tasks.filter((t) => t.status === "queued");
  const positions = positionsOf(tasks);
  const first = firstReady(queued);
  return queued.map((task) => ({
    task,
    position: positions.get(task.id) ?? 0,
    ready: isReady(task),
    first: task === first,
    hold: holdText(task, tasks, positions),
  }));
}

/** Riga di un task in stand-by: cosa aspetta oltre al rilascio, se aspetta qualcosa. */
export interface StandbyRow {
  task: Task;
  /** "dopo #2" / "bloccato da X"; `null` se partirebbe appena rilasciato. */
  hold: string | null;
}

/** Testo di un task in stand-by che non aspetta altro: parte solo quando l'utente lo rilascia. */
export const STANDBY_HINT = "Parte quando lo rilasci, in fondo alla coda";

/** I task in stand-by nell'ordine della board, con ciò che aspettano oltre al rilascio. */
export function standbyRows(tasks: Task[]): StandbyRow[] {
  const positions = positionsOf(tasks);
  return tasks.filter((t) => t.status === "standby").map((task) => ({ task, hold: holdText(task, tasks, positions) }));
}

/** Cosa dice l'etichetta del primo task pronto: parte adesso (c'è un worker libero), prossimo o in pausa. */
export function firstReadyLabel(state: { paused: boolean; freeWorker: boolean; outsideSchedule: boolean }): {
  text: string;
  starting: boolean;
} {
  if (state.paused) return { text: "In pausa", starting: false };
  if (state.outsideSchedule) return { text: "Fuori fascia", starting: false };
  return state.freeWorker ? { text: "Parte adesso", starting: true } : { text: "Prossimo", starting: false };
}

/** Frase sotto "Dopo": cosa succede al primo task pronto e come cambiare l'ordine. */
export function queueNote(freeWorker: boolean, paused: boolean): string {
  if (paused) return "La coda è in pausa: riprendila per far partire il prossimo. Trascina per cambiare l'ordine.";
  return freeWorker
    ? "Un worker è libero: il primo task pronto parte subito."
    : "Parte quando un worker finisce. Trascina per cambiare l'ordine.";
}

// ---------------------------------------------------------------- finiti di recente

/** Quanti task fatti mostra "Finiti di recente". */
export const FINISHED_LIMIT = 5;

export interface Finished {
  /** I fatti più recenti (ultimi 7 giorni), dal più recente. */
  done: Task[];
  /** Fatti in più, non mostrati. */
  doneMore: number;
  /** I falliti, dal più recente. */
  failed: Task[];
}

export function recentlyFinished(board: Pick<BoardView, "tasks">, now: number, limit = FINISHED_LIMIT): Finished {
  const done = doneTasks(board, now);
  return {
    done: done.slice(0, limit),
    doneMore: Math.max(0, done.length - limit),
    failed: failedTasks(board).sort((a, b) => b.updated_at - a.updated_at),
  };
}

export interface DeliveryOutcome {
  /** "unito", "PR #42", ... */
  label: string;
  /** Link della PR, se c'è. */
  url: string | null;
}

const COMMIT_OUTCOME: Record<DeliveryMode, string> = {
  local_merge: "unito",
  push: "pubblicato",
  commit: "commit",
  pr: "commit",
};

const PR_NUMBER = /\/pull\/(\d+)/;

/**
 * Esito della consegna di un task fatto: la PR (col suo numero) se c'è, altrimenti cosa è successo al commit
 * nella modalità di consegna del workspace; `null` se il report non ha né PR né commit.
 */
export function deliveryOutcome(task: Pick<Task, "report">, mode: DeliveryMode | undefined): DeliveryOutcome | null {
  const url = prUrl(task);
  if (url) {
    const number = PR_NUMBER.exec(url)?.[1];
    return { label: number ? `PR #${number}` : "PR", url };
  }
  if (task.report?.commit) return { label: COMMIT_OUTCOME[mode ?? "commit"], url: null };
  return null;
}

// ---------------------------------------------------------------- filtri

/** Filtri della sezione Task: un repository e un tipo. `null` = tutti. Non toccano gli slot: i worker si vedono sempre. */
export interface QueueFilter {
  repo: string | null;
  kind: TaskKind | null;
}

export const NO_FILTER: QueueFilter = { repo: null, kind: null };

export function isFiltering(f: QueueFilter): boolean {
  return f.repo !== null || f.kind !== null;
}

/** Il task passa il filtro (la root è "." anche se il repository è vuoto). */
export function matchesFilter(task: Pick<Task, "repo" | "kind">, f: QueueFilter): boolean {
  return (f.repo === null || (task.repo || ".") === f.repo) && (f.kind === null || (task.kind ?? "work") === f.kind);
}

/** I task che passano il filtro, nello stesso ordine. Senza filtro: lo stesso array. */
export function applyFilter<T extends Pick<Task, "repo" | "kind">>(tasks: T[], f: QueueFilter): T[] {
  return isFiltering(f) ? tasks.filter((t) => matchesFilter(t, f)) : tasks;
}

/** Filtro ancora valido: un repository sparito dai task (o un tipo senza task) non lascia la vista vuota senza spiegazione. */
export function validFilter(f: QueueFilter, tasks: readonly Pick<Task, "repo">[]): QueueFilter {
  if (f.repo === null) return f;
  const known = tasks.some((t) => (t.repo || ".") === f.repo);
  return known ? f : { ...f, repo: null };
}

// ---------------------------------------------------------------- overlay sulla chat

/** Quanti task di "Dopo" mostra l'overlay. */
export const OVERLAY_NEXT_LIMIT = 4;

export interface OverlayModel {
  working: number;
  capacity: number;
  paused: boolean;
  /** Task in corso, uno per scheda. */
  cards: Task[];
  /** Worker liberi, schede tratteggiate. */
  freeSlots: number;
  /** I primi di "Dopo". */
  next: QueueRow[];
  /** Task di "Dopo" non mostrati. */
  moreNext: number;
  /** Task in coda in tutto. */
  totalNext: number;
}

/** Cosa mostra l'overlay; `null` se non lavora e non aspetta nessuno (niente da mostrare). */
export function overlayModel(
  board: Pick<BoardView, "tasks" | "delivery" | "max_parallel" | "paused">,
): OverlayModel | null {
  const cards = workingTasks(board);
  const rows = queueRows(board.tasks);
  if (cards.length === 0 && rows.length === 0) return null;
  const capacity = workerCapacity(board);
  return {
    working: cards.length,
    capacity,
    paused: board.paused,
    cards,
    freeSlots: Math.max(0, capacity - cards.length),
    next: rows.slice(0, OVERLAY_NEXT_LIMIT),
    moreNext: Math.max(0, rows.length - OVERLAY_NEXT_LIMIT),
    totalNext: rows.length,
  };
}

/** Intestazione dell'overlay: "Coda · 2/3 al lavoro · 4 dopo", o "Coda · in pausa". */
export function overlayTitle(model: Pick<OverlayModel, "working" | "capacity" | "paused" | "totalNext">): string {
  return model.paused
    ? "Coda · in pausa"
    : `Coda · ${model.working}/${model.capacity} al lavoro · ${model.totalNext} dopo`;
}

// ---------------------------------------------------------------- Piano

/** Il Piano è acceso nel workspace. */
export function planEnabled(ws: { project_enabled?: boolean | null }): boolean {
  return ws.project_enabled === true;
}

// ---------------------------------------------------------------- "Adesso"

/** La coda di un workspace in poche parole per la barra "Adesso". */
export interface QueueNowSummary {
  /** Worker occupati e posti: "1/3"; `null` se la coda non è caricata o è in pausa. */
  counts: string | null;
  /** Cosa succede dopo: "prossimo #7", "nessun task pronto", "coda vuota", "in pausa", "fuori fascia oraria". */
  hint: string | null;
}

/**
 * "Coda · n/m · prossimo #id": quanti worker lavorano su quanti possibili e il primo task pronto a partire.
 * `board` assente (non ancora caricata) = niente numeri.
 */
export function queueNowSummary(
  board: Pick<BoardView, "tasks" | "delivery" | "max_parallel" | "paused" | "schedule_blocked"> | null,
): QueueNowSummary {
  if (!board) return { counts: null, hint: null };
  if (board.paused) return { counts: null, hint: "in pausa" };
  const counts = `${runningTasks(board).length}/${workerCapacity(board)}`;
  if (board.schedule_blocked) return { counts, hint: "fuori fascia oraria" };
  const queued = board.tasks.filter((t) => t.status === "queued");
  const next = firstReady(queued);
  if (next) return { counts, hint: `prossimo #${next.id}` };
  if (queued.length > 0) return { counts, hint: "nessun task pronto" };
  const held = board.tasks.filter((t) => t.status === "standby").length;
  return { counts, hint: held > 0 ? `${held} in stand-by` : "coda vuota" };
}
