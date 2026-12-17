import { describe, it } from "node:test";
import assert from "node:assert/strict";
import {
  FINISHED_LIMIT,
  NO_FILTER,
  OVERLAY_NEXT_LIMIT,
  activityLine,
  applyFilter,
  currentPhase,
  deliveryOutcome,
  firstReady,
  firstReadyLabel,
  holdText,
  isFiltering,
  isReady,
  kindBadgeLabel,
  matchesFilter,
  overlayModel,
  overlayTitle,
  phaseSteps,
  phaseText,
  planEnabled,
  positionsOf,
  queueHeadline,
  queueNowSummary,
  standbyRows,
  queueNote,
  queueRows,
  queueSlots,
  recentlyFinished,
  validFilter,
  visiblePhases,
  waitsForUser,
  workerCapacity,
  workingTasks,
} from "../src/lib/taskQueue.ts";

const DAY = 86_400_000;
const NOW = 100 * DAY;

const task = (id, status, over = {}) => ({
  id,
  title: `Task ${id}`,
  task: "",
  depends_on: [],
  agent: "claude-code",
  kind: "work",
  status,
  attempts: 0,
  created_at: 1,
  updated_at: 1,
  started_at: null,
  finished_at: null,
  waiting_on: [],
  blocked_by: [],
  attention: false,
  worker_status: null,
  repo: null,
  ...over,
});
const running = (id, over = {}) => task(id, "running", { started_at: 1000, worker_status: "running", ...over });
const board = (tasks, over = {}) => ({
  tasks,
  max_parallel: 3,
  delivery: { mode: "local_merge", parallel: true, merge_method: "squash" },
  paused: false,
  schedule_blocked: false,
  ...over,
});

describe("fasi", () => {
  it("Verifica c'è solo se il task richiede gli E2E", () => {
    assert.deepEqual(visiblePhases({ e2e: false }), ["preparing", "working", "delivering"]);
    assert.deepEqual(visiblePhases({}), ["preparing", "working", "delivering"]);
    assert.deepEqual(visiblePhases({ e2e: true }), ["preparing", "working", "verifying", "delivering"]);
  });

  it("una fase Verifica già in corso non sparisce, anche senza il flag", () => {
    assert.ok(visiblePhases({ e2e: false, phase: "verifying" }).includes("verifying"));
  });

  it("la fase la dà il backend; senza, si ricava da ciò che si sa", () => {
    assert.equal(currentPhase({ phase: "verifying" }), "verifying");
    assert.equal(currentPhase({ preparing: "Crea il worktree" }), "preparing");
    assert.equal(currentPhase({ worker_status: "delivering" }), "delivering");
    assert.equal(currentPhase({ worker_status: "running" }), "working");
    assert.equal(currentPhase({ phase: "working", preparing: "x" }), "working");
  });

  it("barre: fatte, attuale, da fare; solo per un task in corso", () => {
    const steps = phaseSteps(running("a", { e2e: true, phase: "verifying" }));
    assert.deepEqual(
      steps.map((s) => [s.label, s.state]),
      [
        ["Prepara", "done"],
        ["Lavora", "done"],
        ["Verifica", "current"],
        ["Consegna", "todo"],
      ],
    );
    assert.deepEqual(phaseSteps(task("q", "queued")), []);
    assert.deepEqual(phaseSteps(task("d", "done")), []);
  });

  it("senza E2E le fasi sono tre e la posizione si conta su tre", () => {
    const t = running("a", { phase: "delivering" });
    assert.deepEqual(
      phaseSteps(t).map((s) => s.label),
      ["Prepara", "Lavora", "Consegna"],
    );
    assert.equal(phaseText(t), "Consegna · 3 di 3");
    assert.equal(phaseText(running("b", { phase: "working", e2e: true })), "Lavora · 2 di 4");
    assert.equal(phaseText(task("q", "queued")), null);
  });
});

describe("aspetta te e attività", () => {
  it("un worker aspetta con attenzione, una domanda o un permesso; solo se è in corso", () => {
    assert.equal(waitsForUser(running("a")), false);
    assert.equal(waitsForUser(running("a", { attention: true })), true);
    assert.equal(waitsForUser(running("a", { worker_status: "needs_input" })), true);
    assert.equal(waitsForUser(running("a", { worker_status: "awaiting_answer" })), true);
    assert.equal(waitsForUser(running("a", { question: { id: "q-1-1", text: "?" } })), true);
    assert.equal(waitsForUser(task("a", "queued", { attention: true })), false);
  });

  it("la riga di attività: domanda, permesso, setup, ultimo report, poi la fase", () => {
    assert.equal(activityLine(running("a", { question: { id: "q", text: "?" } })), "Ha una domanda per te");
    assert.equal(activityLine(running("a", { worker_status: "needs_input" })), "Chiede un permesso");
    assert.equal(activityLine(running("a", { preparing: "Copia i file" })), "Copia i file");
    assert.equal(activityLine(running("a", { last_report: "legge   useQueue.ts" })), "legge useQueue.ts");
    assert.equal(activityLine(running("a", { phase: "verifying" })), "Esegue gli E2E");
    assert.equal(activityLine(running("a", { phase: "delivering" })), "Consegna il lavoro");
    assert.equal(activityLine(running("a")), "Sta lavorando");
  });

  it("il badge del tipo c'è solo se non è lavoro", () => {
    assert.equal(kindBadgeLabel({ kind: "work" }), null);
    assert.equal(kindBadgeLabel({}), null);
    assert.equal(kindBadgeLabel({ kind: "review" }), "Revisione");
    assert.equal(kindBadgeLabel({ kind: "plan" }), "Pianificazione");
  });
});

describe("slot", () => {
  it("uno slot per worker: i task in corso nei primi, i liberi dopo", () => {
    const b = board([running("a", { started_at: 5 }), running("b", { started_at: 2 }), task("q", "queued")]);
    assert.equal(workerCapacity(b), 3);
    assert.deepEqual(
      queueSlots(b).map((s) => [s.index, s.task?.id ?? null]),
      [
        [0, "b"],
        [1, "a"],
        [2, null],
      ],
    );
  });

  it("in seriale c'è un solo worker; mai meno di quanti lavorano", () => {
    const serial = { delivery: { mode: "commit", parallel: false, merge_method: "squash" } };
    assert.equal(workerCapacity(board([], serial)), 1);
    assert.equal(workerCapacity(board([running("a"), running("b")], serial)), 2);
    assert.equal(
      workerCapacity(board([running("a"), running("b"), running("c"), running("d")], { max_parallel: 2 })),
      4,
    );
  });

  it("l'ordine degli slot segue l'avvio, non l'ordine dell'array", () => {
    const list = [
      running("late", { started_at: 90 }),
      running("early", { started_at: 10 }),
      running("none", { started_at: null }),
    ];
    assert.deepEqual(
      workingTasks({ tasks: list }).map((t) => t.id),
      ["early", "late", "none"],
    );
  });

  it("stato della coda: attiva, in pausa, fuori fascia", () => {
    const b = board([running("a"), task("q", "queued")]);
    assert.deepEqual(queueHeadline(b), {
      tone: "active",
      text: "Coda attiva · 1 di 3 worker occupati",
      working: 1,
      capacity: 3,
    });
    assert.equal(queueHeadline({ ...b, paused: true }).text, "Coda in pausa");
    assert.equal(queueHeadline({ ...b, paused: true }).tone, "paused");
    assert.equal(queueHeadline({ ...b, schedule_blocked: true }).tone, "outside");
    // La pausa vince sulla fascia oraria.
    assert.equal(queueHeadline({ ...b, paused: true, schedule_blocked: true }).tone, "paused");
  });
});

describe("Dopo", () => {
  const list = [
    task("a", "queued", { waiting_on: ["r"] }),
    task("b", "queued"),
    task("r", "running"),
    task("c", "queued", { waiting_on: ["b"] }),
    task("d", "queued", { blocked_by: ["f"] }),
    task("f", "failed"),
    task("e", "queued"),
  ];

  it("pronto = non aspetta nessuno e non è bloccato; il primo pronto è il primo della coda che lo è", () => {
    assert.equal(isReady(task("x", "queued")), true);
    assert.equal(isReady(task("x", "queued", { waiting_on: ["y"] })), false);
    assert.equal(isReady(task("x", "queued", { blocked_by: ["y"] })), false);
    assert.equal(isReady(task("x", "running")), false);
    assert.equal(firstReady(list)?.id, "b");
    assert.equal(firstReady([task("x", "queued", { waiting_on: ["y"] })]), null);
    assert.equal(firstReady([]), null);
  });

  it("posizioni: solo i Da fare, da 1, nell'ordine della coda", () => {
    assert.deepEqual(
      [...positionsOf(list)],
      [
        ["a", 1],
        ["b", 2],
        ["c", 3],
        ["d", 4],
        ["e", 5],
      ],
    );
  });

  it("motivo dell'attesa: posizioni in coda, titolo se è in corso, bloccato da un fallito", () => {
    const rows = queueRows(list);
    const hold = Object.fromEntries(rows.map((r) => [r.task.id, r.hold]));
    assert.equal(hold.a, "dopo Task r", "da un task in corso: il titolo");
    assert.equal(hold.b, null);
    assert.equal(hold.c, "dopo #2", "da un task in coda: la sua posizione");
    assert.equal(hold.d, "bloccato da Task f");
    assert.equal(hold.e, null);
    assert.equal(
      holdText({ status: "queued", waiting_on: ["b", "x"], blocked_by: [] }, list, positionsOf(list)),
      "dopo #2, x",
    );
    assert.equal(holdText({ status: "running", waiting_on: ["b"], blocked_by: [] }, list, positionsOf(list)), null);
  });

  it("stand-by: fuori dalla coda numerata, con il motivo dell'attesa e chi lo aspetta lo dice", () => {
    const tasks = [
      task("q", "queued"),
      task("s", "standby", { title: "Migrazione" }),
      task("w", "queued", { waiting_on: ["s"] }),
      task("t", "standby", { waiting_on: ["q"] }),
    ];
    assert.deepEqual(
      queueRows(tasks).map((r) => [r.task.id, r.position]),
      [
        ["q", 1],
        ["w", 2],
      ],
    );
    assert.equal(queueRows(tasks)[1].hold, "dopo Migrazione (in stand-by)");
    assert.deepEqual(
      standbyRows(tasks).map((r) => [r.task.id, r.hold]),
      [
        ["s", null],
        ["t", "dopo #1"],
      ],
    );
    assert.equal(firstReady(tasks.filter((t) => t.status !== "queued")), null, "uno stand-by non è mai pronto");
  });

  it("righe: posizione, pronto e primo pronto", () => {
    const rows = queueRows(list);
    assert.deepEqual(
      rows.map((r) => [r.task.id, r.position, r.ready, r.first]),
      [
        ["a", 1, false, false],
        ["b", 2, true, true],
        ["c", 3, false, false],
        ["d", 4, false, false],
        ["e", 5, true, false],
      ],
    );
  });

  it("etichetta del primo pronto: in pausa, fuori fascia, parte adesso o prossimo", () => {
    assert.deepEqual(firstReadyLabel({ paused: true, freeWorker: true, outsideSchedule: false }), {
      text: "In pausa",
      starting: false,
    });
    assert.equal(firstReadyLabel({ paused: false, freeWorker: true, outsideSchedule: true }).text, "Fuori fascia");
    assert.deepEqual(firstReadyLabel({ paused: false, freeWorker: true, outsideSchedule: false }), {
      text: "Parte adesso",
      starting: true,
    });
    assert.deepEqual(firstReadyLabel({ paused: false, freeWorker: false, outsideSchedule: false }), {
      text: "Prossimo",
      starting: false,
    });
  });

  it("la frase sotto Dopo dipende dai worker liberi e dalla pausa", () => {
    assert.match(queueNote(true, false), /primo task pronto parte subito/);
    assert.match(queueNote(false, false), /Parte quando un worker finisce/);
    assert.match(queueNote(true, true), /in pausa/);
    for (const note of [queueNote(true, false), queueNote(false, false), queueNote(true, true)]) {
      assert.match(note, /Trascina|parte subito/);
    }
  });
});

describe("finiti di recente", () => {
  it("fatti degli ultimi 7 giorni dal più recente (al massimo il limite) e falliti dal più recente", () => {
    const done = Array.from({ length: FINISHED_LIMIT + 2 }, (_, i) =>
      task(`d${i}`, "done", { finished_at: NOW - (i + 1) * 1000 }),
    );
    const list = [
      ...done,
      task("old", "done", { finished_at: NOW - 10 * DAY }),
      task("f1", "failed", { updated_at: 5 }),
      task("f2", "failed", { updated_at: 9 }),
    ];
    const f = recentlyFinished({ tasks: list }, NOW);
    assert.deepEqual(
      f.done.map((t) => t.id),
      done.slice(0, FINISHED_LIMIT).map((t) => t.id),
    );
    assert.equal(f.doneMore, 2);
    assert.deepEqual(
      f.failed.map((t) => t.id),
      ["f2", "f1"],
    );
    assert.equal(recentlyFinished({ tasks: [] }, NOW).doneMore, 0);
  });
});

describe("esito della consegna", () => {
  it("la PR col suo numero, altrimenti cosa è successo al commit", () => {
    const pr = { report: { pr_url: "https://github.com/o/r/pull/42", commit: "abc" } };
    assert.deepEqual(deliveryOutcome(pr, "pr"), { label: "PR #42", url: "https://github.com/o/r/pull/42" });
    assert.deepEqual(deliveryOutcome({ report: { pr_url: "https://example.test/mr/1" } }, "pr"), {
      label: "PR",
      url: "https://example.test/mr/1",
    });
    assert.equal(deliveryOutcome({ report: { commit: "abc" } }, "local_merge").label, "unito");
    assert.equal(deliveryOutcome({ report: { commit: "abc" } }, "push").label, "pubblicato");
    assert.equal(deliveryOutcome({ report: { commit: "abc" } }, "commit").label, "commit");
    assert.equal(deliveryOutcome({ report: { commit: "abc" } }, undefined).label, "commit");
    assert.equal(deliveryOutcome({ report: { summary: "fatto" } }, "pr"), null);
    assert.equal(deliveryOutcome({ report: null }, "pr"), null);
  });
});

describe("filtri", () => {
  const list = [
    task("a", "queued", { repo: null }),
    task("b", "queued", { repo: "api" }),
    task("c", "queued", { repo: "api", kind: "review" }),
    task("d", "queued", { repo: "", kind: "plan" }),
  ];

  it("senza filtri passa tutto e restituisce lo stesso array", () => {
    assert.equal(isFiltering(NO_FILTER), false);
    assert.equal(applyFilter(list, NO_FILTER), list);
  });

  it("per repository (la root è '.') e per tipo, anche insieme, nello stesso ordine", () => {
    assert.deepEqual(
      applyFilter(list, { repo: ".", kind: null }).map((t) => t.id),
      ["a", "d"],
    );
    assert.deepEqual(
      applyFilter(list, { repo: "api", kind: null }).map((t) => t.id),
      ["b", "c"],
    );
    assert.deepEqual(
      applyFilter(list, { repo: null, kind: "review" }).map((t) => t.id),
      ["c"],
    );
    assert.deepEqual(applyFilter(list, { repo: "api", kind: "plan" }), []);
    assert.equal(isFiltering({ repo: "api", kind: null }), true);
  });

  it("un task senza tipo conta come lavoro", () => {
    assert.equal(matchesFilter({ repo: null }, { repo: null, kind: "work" }), true);
    assert.equal(matchesFilter({ repo: null }, { repo: null, kind: "plan" }), false);
  });

  it("un repository sparito dai task non lascia un filtro che nasconde tutto", () => {
    assert.deepEqual(validFilter({ repo: "web", kind: "plan" }, list), { repo: null, kind: "plan" });
    const same = { repo: "api", kind: null };
    assert.equal(validFilter(same, list), same);
    assert.equal(validFilter(NO_FILTER, list), NO_FILTER);
  });
});

describe("overlay sulla chat", () => {
  it("niente da mostrare se non lavora e non aspetta nessuno", () => {
    assert.equal(overlayModel(board([])), null);
    assert.equal(overlayModel(board([task("d", "done"), task("f", "failed")])), null);
  });

  it("schede dei task in corso, worker liberi, primi quattro di Dopo e il resto", () => {
    const queued = Array.from({ length: OVERLAY_NEXT_LIMIT + 2 }, (_, i) => task(`q${i}`, "queued"));
    const m = overlayModel(board([running("a"), running("b"), ...queued]));
    assert.equal(m.working, 2);
    assert.equal(m.capacity, 3);
    assert.equal(m.freeSlots, 1);
    assert.equal(m.next.length, OVERLAY_NEXT_LIMIT);
    assert.equal(m.moreNext, 2);
    assert.equal(m.totalNext, OVERLAY_NEXT_LIMIT + 2);
    assert.equal(m.next[0].first, true);
    assert.equal(overlayTitle(m), "Coda · 2/3 al lavoro · 6 dopo");
  });

  it("in pausa l'intestazione lo dice", () => {
    const m = overlayModel(board([task("q", "queued")], { paused: true }));
    assert.equal(m.paused, true);
    assert.equal(overlayTitle(m), "Coda · in pausa");
  });

  it("un task che aspetta senza nessuno in corso fa comparire l'overlay", () => {
    const m = overlayModel(board([task("q", "queued")]));
    assert.equal(m.working, 0);
    assert.equal(m.freeSlots, 3);
  });
});

describe("Piano", () => {
  it("acceso solo con project_enabled esplicito", () => {
    assert.equal(planEnabled({ project_enabled: true }), true);
    assert.equal(planEnabled({ project_enabled: false }), false);
    assert.equal(planEnabled({}), false);
    assert.equal(planEnabled({ project_enabled: null }), false);
  });
});

describe("coda a colpo d'occhio per la barra Adesso", () => {
  it("worker occupati sui posti e primo task pronto", () => {
    const b = board([running("1"), task("2", "queued", { waiting_on: ["1"] }), task("3", "queued")], {
      max_parallel: 2,
    });
    assert.deepEqual(queueNowSummary(b), { counts: "1/2", hint: "prossimo #3" });
  });

  it("senza nessun task pronto o senza task in coda lo dice", () => {
    const blocked = board([task("2", "queued", { blocked_by: ["1"] })]);
    assert.deepEqual(queueNowSummary(blocked), { counts: "0/3", hint: "nessun task pronto" });
    assert.deepEqual(queueNowSummary(board([running("1")])), { counts: "1/3", hint: "coda vuota" });
  });

  it("con soli task in stand-by dice quanti sono: non partono da soli", () => {
    const held = board([running("1"), task("2", "standby"), task("3", "standby")]);
    assert.deepEqual(queueNowSummary(held), { counts: "1/3", hint: "2 in stand-by" });
  });

  it("in pausa niente numeri; fuori fascia oraria i numeri restano", () => {
    assert.deepEqual(queueNowSummary(board([running("1")], { paused: true })), { counts: null, hint: "in pausa" });
    assert.deepEqual(queueNowSummary(board([running("1")], { schedule_blocked: true })), {
      counts: "1/3",
      hint: "fuori fascia oraria",
    });
  });

  it("coda non ancora caricata: niente", () => {
    assert.deepEqual(queueNowSummary(null), { counts: null, hint: null });
  });

  it("consegna in seriale: un solo posto", () => {
    const serial = board([running("1")], {
      delivery: { mode: "local_merge", parallel: false, merge_method: "squash" },
    });
    assert.equal(queueNowSummary(serial).counts, "1/1");
  });
});
