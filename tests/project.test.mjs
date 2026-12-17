import { describe, it } from "node:test";
import assert from "node:assert/strict";
import {
  authorLabel,
  authorTaskId,
  backlogSections,
  buildRoadmap,
  countLabel,
  decisionRows,
  formatTargetDate,
  goalProgress,
  goalTitle,
  isProjectEmpty,
  localDate,
  overdueDays,
  overdueLabel,
  progressLabel,
  progressPercent,
  recentHistory,
  sumProgress,
  EVENT_LABELS,
} from "../src/lib/project.ts";

const goal = (id, milestone, completions = [], state = "open") => ({
  id,
  title: `Obiettivo ${id}`,
  description: "",
  milestone,
  state,
  completions: completions.map((task_id) => ({ task_id, title: task_id, summary: "", at: 1 })),
});
const milestone = (id, extra = {}) => ({ id, title: `Milestone ${id}`, description: "", state: "draft", ...extra });
const task = (id, goalId, status) => ({ id, goal: goalId, status });
const item = (id, kind, state, extra = {}) => ({
  id,
  kind,
  title: id,
  body: "",
  state,
  source: { kind: "user" },
  created_at: 1,
  ...extra,
});

describe("goalProgress", () => {
  it("conta i completamenti registrati e i task collegati ancora da fare", () => {
    const g = goal("g1", undefined, ["t1", "t2"]);
    const tasks = [
      task("t3", "g1", "queued"),
      task("t4", "g1", "running"),
      task("t5", "g1", "standby"),
      task("t9", "altro", "queued"),
    ];
    assert.deepEqual(goalProgress(g, tasks), { done: 2, total: 5 });
  });

  it("un task gia' registrato non conta due volte, anche se e' ancora sulla board", () => {
    const g = goal("g1", undefined, ["t1"]);
    assert.deepEqual(goalProgress(g, [task("t1", "g1", "running")]), { done: 1, total: 1 });
  });

  it("un task fallito o fatto non registrato non conta", () => {
    const g = goal("g1", undefined, []);
    assert.deepEqual(goalProgress(g, [task("a", "g1", "failed"), task("b", "g1", "done")]), { done: 0, total: 0 });
  });

  it("sopravvive all'archiviazione: i completamenti restano senza task sulla board", () => {
    assert.deepEqual(goalProgress(goal("g1", undefined, ["t1", "t2", "t3"]), []), { done: 3, total: 3 });
  });
});

describe("avanzamento: somma, percentuale, etichetta", () => {
  it("somma e percentuale", () => {
    assert.deepEqual(
      sumProgress([
        { done: 1, total: 2 },
        { done: 2, total: 3 },
      ]),
      { done: 3, total: 5 },
    );
    assert.deepEqual(sumProgress([]), { done: 0, total: 0 });
    assert.equal(progressPercent({ done: 1, total: 3 }), 33);
    assert.equal(progressPercent({ done: 3, total: 3 }), 100);
    assert.equal(progressPercent({ done: 0, total: 0 }), 0);
  });

  it("etichetta", () => {
    assert.equal(progressLabel({ done: 2, total: 5 }), "2/5 task");
    assert.equal(progressLabel({ done: 0, total: 0 }), "nessun task");
  });
});

describe("date e ritardo", () => {
  it("localDate usa il giorno locale", () => {
    assert.equal(localDate(new Date(2027, 0, 5, 23, 59).getTime()), "2027-01-05");
    assert.equal(localDate(new Date(2027, 11, 31, 0, 0).getTime()), "2027-12-31");
  });

  it("formatTargetDate", () => {
    assert.equal(formatTargetDate("2027-01-15"), "15 gen 2027");
    assert.equal(formatTargetDate("2027-12-03"), "3 dic 2027");
    assert.equal(formatTargetDate("non una data"), "non una data");
    assert.equal(formatTargetDate("2027-13-01"), "2027-13-01");
  });

  it("in ritardo solo con data passata e milestone non chiusa", () => {
    assert.equal(overdueDays({ state: "draft", target_date: "2027-01-10" }, "2027-01-13"), 3);
    assert.equal(overdueDays({ state: "frozen", target_date: "2027-01-10" }, "2027-01-11"), 1);
    assert.equal(overdueDays({ state: "done", target_date: "2027-01-10" }, "2027-02-01"), null);
    assert.equal(overdueDays({ state: "draft", target_date: "2027-01-10" }, "2027-01-10"), null);
    assert.equal(overdueDays({ state: "draft", target_date: "2027-01-10" }, "2027-01-09"), null);
    assert.equal(overdueDays({ state: "draft" }, "2027-01-09"), null);
  });

  it("il ritardo attraversa mesi e anni", () => {
    assert.equal(overdueDays({ state: "draft", target_date: "2026-12-30" }, "2027-01-02"), 3);
    assert.equal(overdueDays({ state: "draft", target_date: "2028-02-28" }, "2028-03-01"), 2);
  });

  it("etichetta del ritardo", () => {
    assert.equal(overdueLabel(1), "In ritardo di 1 giorno");
    assert.equal(overdueLabel(4), "In ritardo di 4 giorni");
  });
});

describe("buildRoadmap", () => {
  const view = {
    milestones: [milestone("m1", { state: "frozen", target_date: "2027-01-10" }), milestone("m2")],
    goals: [goal("a", "m1", ["t1"]), goal("b", "m2"), goal("c", "m1"), goal("d"), goal("e", "sparita")],
  };
  const tasks = [task("t2", "a", "queued"), task("t3", "c", "running"), task("t4", "d", "queued")];

  it("raggruppa gli obiettivi per milestone, nell'ordine della roadmap", () => {
    const roadmap = buildRoadmap(view, tasks, "2027-01-20");
    assert.deepEqual(
      roadmap.milestones.map((m) => [m.milestone.id, m.goals.map((g) => g.goal.id)]),
      [
        ["m1", ["a", "c"]],
        ["m2", ["b"]],
      ],
    );
  });

  it("l'avanzamento di una milestone e' la somma dei suoi obiettivi", () => {
    const [m1, m2] = buildRoadmap(view, tasks, "2027-01-20").milestones;
    assert.deepEqual(m1.progress, { done: 1, total: 3 });
    assert.deepEqual(m2.progress, { done: 0, total: 0 });
    assert.deepEqual(
      m1.goals.map((g) => g.progress),
      [
        { done: 1, total: 2 },
        { done: 0, total: 1 },
      ],
    );
  });

  it("segna il ritardo della milestone", () => {
    const [m1, m2] = buildRoadmap(view, tasks, "2027-01-20").milestones;
    assert.equal(m1.overdueDays, 10);
    assert.equal(m2.overdueDays, null);
  });

  it("gli obiettivi senza milestone, o con una milestone che non c'e' piu', vanno in coda", () => {
    const { unassigned } = buildRoadmap(view, tasks, "2027-01-20");
    assert.deepEqual(
      unassigned.map((g) => g.goal.id),
      ["d", "e"],
    );
    assert.deepEqual(unassigned[0].progress, { done: 0, total: 1 });
  });

  it("progetto senza roadmap", () => {
    const roadmap = buildRoadmap({ milestones: [], goals: [goal("x")] }, [], "2027-01-20");
    assert.deepEqual(roadmap.milestones, []);
    assert.equal(roadmap.unassigned.length, 1);
  });
});

describe("backlogSections", () => {
  const view = {
    backlog: [
      item("i1", "bug", "inbox"),
      item("i2", "idea", "inbox"),
      item("b1", "bug", "backlog"),
      item("b2", "feature", "backlog"),
      item("c1", "bug", "closed"),
    ],
  };

  it("inbox e backlog accolto, senza i chiusi, nell'ordine di arrivo", () => {
    const s = backlogSections(view, "all");
    assert.deepEqual(
      s.inbox.map((i) => i.id),
      ["i1", "i2"],
    );
    assert.deepEqual(
      s.accepted.map((i) => i.id),
      ["b1", "b2"],
    );
    assert.equal(s.inboxTotal, 2);
    assert.equal(s.acceptedTotal, 2);
  });

  it("il filtro per tipo riduce gli elenchi ma non i totali", () => {
    const s = backlogSections(view, "bug");
    assert.deepEqual(
      s.inbox.map((i) => i.id),
      ["i1"],
    );
    assert.deepEqual(
      s.accepted.map((i) => i.id),
      ["b1"],
    );
    assert.equal(s.inboxTotal, 2);
    assert.equal(s.acceptedTotal, 2);
  });

  it("un tipo senza elementi da' elenchi vuoti", () => {
    const s = backlogSections(view, "debt");
    assert.deepEqual([s.inbox, s.accepted], [[], []]);
  });

  it("countLabel", () => {
    assert.equal(countLabel(2, 2), "2");
    assert.equal(countLabel(1, 4), "1 di 4");
  });
});

describe("provenienza", () => {
  it("etichette e id del task", () => {
    assert.equal(authorLabel({ kind: "user" }), "Utente");
    assert.equal(authorLabel({ kind: "pm" }), "Project Manager");
    assert.equal(authorLabel({ kind: "task", id: "fix-login" }), "Task fix-login");
    assert.equal(authorTaskId({ kind: "task", id: "fix-login" }), "fix-login");
    assert.equal(authorTaskId({ kind: "user" }), null);
    assert.equal(authorTaskId({ kind: "pm" }), null);
  });
});

describe("decisionRows", () => {
  const decision = (id, decided_at, superseded_by) => ({
    id,
    title: id,
    context: "",
    decision: "x",
    alternatives: "",
    goals: [],
    decided_at,
    superseded_by,
  });

  it("dalla piu' recente, a parita' di data l'ultima aggiunta prima", () => {
    const rows = decisionRows({ decisions: [decision("a", 10), decision("b", 30), decision("c", 30)] });
    assert.deepEqual(
      rows.map((r) => r.decision.id),
      ["c", "b", "a"],
    );
  });

  it("una decisione superata porta la decisione che la sostituisce", () => {
    const rows = decisionRows({ decisions: [decision("old", 1, "new"), decision("new", 2)] });
    const old = rows.find((r) => r.decision.id === "old");
    assert.equal(old.superseded, true);
    assert.equal(old.replacement.id, "new");
    const current = rows.find((r) => r.decision.id === "new");
    assert.equal(current.superseded, false);
    assert.equal(current.replacement, null);
  });

  it("senza decisioni", () => {
    assert.deepEqual(decisionRows({ decisions: [] }), []);
  });
});

describe("storia", () => {
  const event = (n) => ({ at: n, kind: "goal_created", text: `e${n}`, refs: [], author: { kind: "pm" } });

  it("dal piu' recente, con un tetto", () => {
    const history = [1, 2, 3, 4].map(event);
    assert.deepEqual(
      recentHistory({ history }, 2).map((e) => e.text),
      ["e4", "e3"],
    );
    assert.deepEqual(
      recentHistory({ history }).map((e) => e.text),
      ["e4", "e3", "e2", "e1"],
    );
    assert.deepEqual(recentHistory({ history: [] }), []);
  });

  it("ogni tipo di evento ha la sua etichetta", () => {
    for (const label of Object.values(EVENT_LABELS)) assert.ok(label.length > 0);
    assert.equal(Object.keys(EVENT_LABELS).length, 22);
  });
});

describe("stato vuoto e titoli", () => {
  const empty = { milestones: [], goals: [], backlog: [], decisions: [], proposals: [], history: [] };

  it("un progetto e' vuoto solo se non ha niente, nemmeno proposte o storia", () => {
    assert.equal(isProjectEmpty(empty), true);
    assert.equal(isProjectEmpty({ ...empty, backlog: [item("a", "bug", "inbox")] }), false);
    assert.equal(isProjectEmpty({ ...empty, proposals: [{ id: "p" }] }), false);
    assert.equal(isProjectEmpty({ ...empty, history: [{}] }), false);
  });

  it("goalTitle ripiega sull'id", () => {
    assert.equal(goalTitle({ goals: [goal("g1")] }, "g1"), "Obiettivo g1");
    assert.equal(goalTitle({ goals: [] }, "g9"), "g9");
    assert.equal(goalTitle(null, "g9"), "g9");
  });
});
