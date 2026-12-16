import { describe, it } from "node:test";
import assert from "node:assert/strict";
import {
  entryKey,
  globalHoldLabel,
  globalMoveBefore,
  globalPositionBefore,
  globalQueue,
  globalShiftBefore,
  isFirstQueued,
} from "../src/lib/globalQueue.ts";
import { QUEUE_SHIFT_KEYS, queueShiftAnnouncement } from "../src/lib/globalQueueKeys.ts";
import { altShiftStep } from "../src/lib/shiftKeys.ts";

const task = (id, status, rank, extra = {}) => ({
  id,
  title: `T ${id}`,
  task: "",
  depends_on: [],
  agent: "claude-code",
  status,
  rank,
  attempts: 0,
  created_at: 0,
  updated_at: 0,
  waiting_on: [],
  blocked_by: [],
  attention: false,
  ...extra,
});

const board = (tasks, extra = {}) => ({ tasks, paused: false, schedule_blocked: false, ...extra });
const ws = (id) => ({ id, name: id.toUpperCase() });
const names = (entries) => entries.map((e) => `${e.workspace.id}/${e.task.id}`);

/** Tre progetti con ranghi intrecciati e task che non sono in coda. */
const three = () => ({
  a: board([task("a1", "queued", 10), task("ax", "running", 1), task("a2", "standby", 40)]),
  b: board([task("b1", "queued", 20), task("bx", "done", 2)]),
  c: board([task("c1", "queued", 30), task("c2", "queued", undefined)]),
});

describe("globalQueue", () => {
  it("ordina per rango i task in coda e in stand-by di tutti i progetti", () => {
    const q = globalQueue([ws("a"), ws("b"), ws("c")], three());
    assert.deepEqual(names(q), ["a/a1", "b/b1", "c/c1", "a/a2", "c/c2"]);
  });
  it("a parità di rango decide la sidebar, poi la board; i senza rango in fondo", () => {
    const boards = {
      a: board([task("a1", "queued", 5), task("a2", "queued", undefined)]),
      b: board([task("b1", "queued", 5), task("b2", "queued", undefined)]),
    };
    assert.deepEqual(names(globalQueue([ws("b"), ws("a")], boards)), ["b/b1", "a/a1", "b/b2", "a/a2"]);
  });
  it("salta i workspace senza board o non visibili", () => {
    assert.deepEqual(names(globalQueue([ws("b"), ws("z")], three())), ["b/b1"]);
    assert.deepEqual(globalQueue([], three()), []);
  });
});

describe("globalMoveBefore", () => {
  const q = globalQueue([ws("a"), ws("b"), ws("c")], three());
  const key = (n) => entryKey(q.find((e) => `${e.workspace.id}/${e.task.id}` === n));
  // Ordine: 0 a/a1, 1 b/b1, 2 c/c1, 3 a/a2 (stand-by), 4 c/c2.

  it("davanti al task in coda dello slot, anche di un altro progetto", () => {
    assert.deepEqual(globalMoveBefore(q, key("c/c1"), 0), { workspaceId: "a", taskId: "a1" });
    assert.deepEqual(globalMoveBefore(q, key("a/a1"), 2), { workspaceId: "c", taskId: "c1" });
  });
  it("uno stand-by non fa da riferimento: vale il task in coda che segue, o il fondo", () => {
    assert.deepEqual(globalMoveBefore(q, key("a/a1"), 3), { workspaceId: "c", taskId: "c2" });
    assert.equal(globalMoveBefore(q, key("a/a1"), 5), null);
  });
  it("nessuno spostamento: stessa posizione, task in stand-by o sconosciuto", () => {
    assert.equal(globalMoveBefore(q, key("b/b1"), 1), undefined);
    assert.equal(globalMoveBefore(q, key("b/b1"), 2), undefined);
    // c2 e' gia' l'ultimo in coda: dopo lo stand-by o in fondo e' lo stesso posto.
    assert.equal(globalMoveBefore(q, key("c/c2"), 3), undefined);
    assert.equal(globalMoveBefore(q, key("c/c2"), 5), undefined);
    assert.equal(globalMoveBefore(q, key("a/a2"), 0), undefined);
    assert.equal(globalMoveBefore(q, "z\u0000x", 0), undefined);
  });
});

describe("globalShiftBefore", () => {
  const q = globalQueue([ws("a"), ws("b"), ws("c")], three());
  const key = (n) => entryKey(q.find((e) => `${e.workspace.id}/${e.task.id}` === n));
  // Ordine: 0 a/a1, 1 b/b1, 2 c/c1, 3 a/a2 (stand-by), 4 c/c2.

  it("su di uno: davanti al task in coda precedente, anche di un altro progetto", () => {
    assert.deepEqual(globalShiftBefore(q, key("b/b1"), -1), { workspaceId: "a", taskId: "a1" });
    assert.deepEqual(globalShiftBefore(q, key("c/c1"), -1), { workspaceId: "b", taskId: "b1" });
  });
  it("giù di uno: davanti al secondo task in coda che segue, o in fondo", () => {
    assert.deepEqual(globalShiftBefore(q, key("a/a1"), 1), { workspaceId: "c", taskId: "c1" });
    assert.deepEqual(globalShiftBefore(q, key("b/b1"), 1), { workspaceId: "c", taskId: "c2" });
    assert.equal(globalShiftBefore(q, key("c/c1"), 1), null);
  });
  it("uno stand-by in mezzo si salta", () => {
    assert.deepEqual(globalShiftBefore(q, key("c/c2"), -1), { workspaceId: "c", taskId: "c1" });
  });
  it("niente agli estremi, sugli stand-by e sulle righe sconosciute", () => {
    assert.equal(globalShiftBefore(q, key("a/a1"), -1), undefined);
    assert.equal(globalShiftBefore(q, key("c/c2"), 1), undefined);
    assert.equal(globalShiftBefore(q, key("a/a2"), -1), undefined);
    assert.equal(globalShiftBefore(q, key("a/a2"), 1), undefined);
    assert.equal(globalShiftBefore(q, "z\u0000x", 1), undefined);
  });
  it("gli stand-by ai bordi non fanno da vicino", () => {
    const boards = { a: board([task("s1", "standby", 1), task("q", "queued", 2), task("s2", "standby", 3)]) };
    const only = globalQueue([ws("a")], boards);
    assert.equal(globalShiftBefore(only, entryKey(only[1]), -1), undefined);
    assert.equal(globalShiftBefore(only, entryKey(only[1]), 1), undefined);
  });
  it("la posizione dopo lo spostamento, da 1", () => {
    const position = (n, step) => globalPositionBefore(q, key(n), globalShiftBefore(q, key(n), step));
    assert.equal(position("b/b1", -1), 1);
    assert.equal(position("a/a1", 1), 2);
    assert.equal(position("c/c2", -1), 3);
    assert.equal(position("c/c1", 1), 5);
    // Davanti a c/c2, quindi dopo lo stand-by.
    assert.equal(position("b/b1", 1), 4);
  });
});

describe("tastiera della coda globale", () => {
  const press = (key, extra = {}) =>
    altShiftStep({ key, altKey: true, ctrlKey: false, shiftKey: false, metaKey: false, ...extra }, QUEUE_SHIFT_KEYS);

  it("solo Alt+↑ / Alt+↓", () => {
    assert.equal(press("ArrowUp"), -1);
    assert.equal(press("ArrowDown"), 1);
    assert.equal(press("ArrowLeft"), undefined);
    for (const extra of [{ altKey: false }, { ctrlKey: true }, { shiftKey: true }, { metaKey: true }]) {
      assert.equal(press("ArrowUp", extra), undefined);
    }
  });
  it("annuncia titolo, progetto e posizione", () => {
    assert.equal(queueShiftAnnouncement("Fix", "Web", 2, 5), "Task Fix (Web) spostato in posizione 2 di 5");
  });
});

describe("isFirstQueued", () => {
  it("il primo task in coda, saltando gli stand-by davanti", () => {
    const boards = { a: board([task("s", "standby", 1), task("q1", "queued", 2), task("q2", "queued", 3)]) };
    const q = globalQueue([ws("a")], boards);
    assert.deepEqual(
      q.map((e) => isFirstQueued(q, e)),
      [false, true, false],
    );
  });
});

describe("globalHoldLabel", () => {
  const entry = (t, b = board([t])) => ({ task: t, board: b });
  it("stand-by, dipendenze, agente, pausa e fascia oraria, in quest'ordine", () => {
    assert.match(globalHoldLabel(entry(task("a", "standby", 1))), /stand-by/);
    const dep = task("d", "queued", 1);
    const waiting = task("w", "queued", 2, { depends_on: ["d"], waiting_on: ["d"] });
    assert.match(globalHoldLabel(entry(waiting, board([dep, waiting], { paused: true }))), /T d/);
    const unavailable = task("u", "queued", 1, { agent_unavailable: { agent: "x", reason: "not_found" } });
    assert.equal(globalHoldLabel(entry(unavailable, board([unavailable], { paused: true }))), "agente non pronto");
    const free = task("f", "queued", 1);
    assert.equal(globalHoldLabel(entry(free, board([free], { paused: true }))), "progetto in pausa");
    assert.equal(globalHoldLabel(entry(free, board([free], { schedule_blocked: true }))), "fuori fascia oraria");
    assert.equal(globalHoldLabel(entry(free)), null);
  });
});
