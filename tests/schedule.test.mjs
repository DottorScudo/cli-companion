import { describe, it } from "node:test";
import assert from "node:assert/strict";
import {
  EMPTY_SCHEDULE,
  MAX_WINDOWS,
  QUEUE_MODES,
  addWindow,
  globalLimitError,
  isGlobalQueue,
  crossesMidnight,
  formatChange,
  formatClock,
  isValidTime,
  normalizeSchedule,
  normalizeTime,
  parseTime,
  removeWindow,
  sameSchedule,
  scheduleError,
  scheduleStatusText,
  updateWindow,
  windowDescription,
  windowError,
  withQueueMode,
} from "../src/lib/schedule.ts";

const at = (d, h, m = 0) => new Date(2026, 5, d, h, m).getTime();
const sched = (extra = {}) => ({
  enabled: true,
  windows: [{ start: "20:00", end: "13:00" }],
  keep_awake: true,
  queue_mode: "per_project",
  global_max_parallel: 1,
  ...extra,
});

describe("schedule: orari", () => {
  it("parseTime e isValidTime", () => {
    assert.equal(parseTime("00:00"), 0);
    assert.equal(parseTime("9:05"), 545);
    assert.equal(parseTime("23:59"), 1439);
    for (const bad of ["24:00", "12:60", "", "abc", "1200", "12:5"]) {
      assert.equal(isValidTime(bad), false, bad);
    }
  });
  it("normalizeTime porta a HH:MM", () => {
    assert.equal(normalizeTime(" 9:05 "), "09:05");
    assert.equal(normalizeTime("xx"), "xx");
  });
});

describe("schedule: fasce", () => {
  it("start == end non e' ammesso", () => {
    assert.match(windowError({ start: "10:00", end: "10:00" }), /diversi/);
    assert.equal(windowError({ start: "10:00", end: "11:00" }), null);
    assert.match(windowError({ start: "25:00", end: "11:00" }), /non valido/);
  });
  it("attraversa la mezzanotte", () => {
    assert.equal(crossesMidnight({ start: "20:00", end: "13:00" }), true);
    assert.equal(crossesMidnight({ start: "08:00", end: "13:00" }), false);
    assert.match(windowDescription({ start: "20:00", end: "13:00" }), /giorno dopo/);
    assert.equal(windowDescription({ start: "8:00", end: "13:00" }), "08:00 – 13:00");
  });
  it("aggiungi, aggiorna, rimuovi; massimo 12", () => {
    let w = [];
    for (let i = 0; i < 20; i++) w = addWindow(w);
    assert.equal(w.length, MAX_WINDOWS);
    w = updateWindow(w, 0, { start: "01:00" });
    assert.equal(w[0].start, "01:00");
    assert.equal(w[1].start, "20:00");
    assert.equal(removeWindow(w, 0).length, MAX_WINDOWS - 1);
  });
  it("scheduleError", () => {
    assert.equal(scheduleError(sched()), null);
    assert.match(scheduleError(sched({ windows: [] })), /almeno una/);
    assert.equal(scheduleError(sched({ enabled: false, windows: [] })), null);
    assert.match(scheduleError(sched({ windows: [{ start: "20:00", end: "20:00" }] })), /Fascia 1/);
    assert.match(scheduleError(sched({ windows: Array(13).fill({ start: "01:00", end: "02:00" }) })), /massimo/i);
  });
  it("normalizeSchedule e sameSchedule", () => {
    const n = normalizeSchedule(sched({ windows: [{ start: "9:00", end: "13:00" }] }));
    assert.deepEqual(n.windows, [{ start: "09:00", end: "13:00" }]);
    assert.equal(sameSchedule(sched({ windows: [{ start: "9:00", end: "13:00" }] }), n), true);
    assert.equal(sameSchedule(sched(), sched({ keep_awake: false })), false);
  });
});

describe("schedule: modalità della coda", () => {
  const bounds = { min: 1, max: 16 };
  it("il predefinito è per progetto con limite 1", () => {
    assert.equal(EMPTY_SCHEDULE.queue_mode, "per_project");
    assert.equal(EMPTY_SCHEDULE.global_max_parallel, 1);
    assert.equal(isGlobalQueue(EMPTY_SCHEDULE), false);
    assert.equal(isGlobalQueue(null), false);
    assert.equal(isGlobalQueue({ queue_mode: "global" }), true);
    assert.deepEqual(
      QUEUE_MODES.map((m) => [m.mode, m.label]),
      [
        ["per_project", "Per progetto"],
        ["global", "Globale"],
      ],
    );
  });
  it("il limite globale si valida solo con la coda globale", () => {
    assert.equal(globalLimitError(1, bounds), null);
    assert.equal(globalLimitError(16, bounds), null);
    for (const bad of [0, 17, 2.5, Number.NaN]) {
      assert.match(globalLimitError(bad, bounds), /tra 1 e 16/, String(bad));
    }
    const global = (n) => sched({ queue_mode: "global", global_max_parallel: n });
    assert.equal(scheduleError(global(4), bounds), null);
    assert.match(scheduleError(global(0), bounds), /tra 1 e 16/);
    // Per progetto il limite non conta (il campo resta disattivato).
    assert.equal(scheduleError(sched({ global_max_parallel: 0 }), bounds), null);
    // Senza estremi (stato non ancora arrivato) non si giudica.
    assert.equal(scheduleError(global(0)), null);
  });
  it("lasciando la coda globale un limite non valido torna a quello salvato", () => {
    const saved = 3;
    for (const bad of [0, 20, 2.5, Number.NaN]) {
      const draft = sched({ queue_mode: "global", global_max_parallel: bad });
      assert.match(scheduleError(draft, bounds), /tra 1 e 16/, String(bad));
      const next = withQueueMode(draft, "per_project", saved, bounds);
      assert.equal(next.queue_mode, "per_project");
      assert.equal(next.global_max_parallel, saved, String(bad));
      assert.equal(scheduleError(next, bounds), null);
      assert.equal(globalLimitError(normalizeSchedule(next).global_max_parallel, bounds), null, String(bad));
      assert.doesNotMatch(JSON.stringify(normalizeSchedule(next)), /null/, String(bad));
    }
  });
  it("cambiare modalità tiene un limite valido; passando alla globale lo tiene sempre", () => {
    const valid = sched({ queue_mode: "global", global_max_parallel: 7 });
    assert.equal(withQueueMode(valid, "per_project", 3, bounds).global_max_parallel, 7);
    const toGlobal = withQueueMode(sched({ global_max_parallel: 5 }), "global", 3, bounds);
    assert.equal(toGlobal.queue_mode, "global");
    assert.equal(toGlobal.global_max_parallel, 5);
    // Il limite non valido resta visibile in Globale: l'errore blocca il salvataggio.
    const invalidGlobal = withQueueMode(sched({ global_max_parallel: 0 }), "global", 3, bounds);
    assert.equal(invalidGlobal.global_max_parallel, 0);
    assert.match(scheduleError(invalidGlobal, bounds), /tra 1 e 16/);
  });
  it("normalizeSchedule tiene modalità e limite; cambiarli rende la bozza diversa", () => {
    const g = sched({ queue_mode: "global", global_max_parallel: 3 });
    assert.equal(normalizeSchedule(g).queue_mode, "global");
    assert.equal(normalizeSchedule(g).global_max_parallel, 3);
    assert.equal(sameSchedule(sched(), g), false);
    assert.equal(sameSchedule(g, sched({ queue_mode: "global", global_max_parallel: 2 })), false);
  });
});

describe("schedule: testi di stato", () => {
  const now = at(10, 15);
  it("formatClock e formatChange", () => {
    assert.equal(formatClock(at(10, 9, 5)), "09:05");
    assert.equal(formatChange(at(10, 20), now), "20:00");
    assert.equal(formatChange(at(11, 13), now), "13:00 di domani");
    assert.equal(formatChange(at(15, 13), now), "13:00 del 15/06");
  });
  it("disattivata", () => {
    assert.equal(scheduleStatusText(null), "Esecuzione automatica disattivata");
    assert.equal(
      scheduleStatusText({ schedule: sched({ enabled: false }), window_open: true, next_change_at: 1 }),
      "Esecuzione automatica disattivata",
    );
  });
  it("finestra aperta / prossima apertura", () => {
    assert.equal(
      scheduleStatusText({ schedule: sched(), window_open: true, next_change_at: at(10, 20) }, now),
      "Finestra aperta fino alle 20:00",
    );
    assert.equal(
      scheduleStatusText({ schedule: sched(), window_open: false, next_change_at: at(10, 20) }, now),
      "Prossima apertura alle 20:00",
    );
    assert.equal(
      scheduleStatusText({ schedule: sched(), window_open: true, next_change_at: null }, now),
      "Finestra aperta",
    );
    assert.equal(
      scheduleStatusText({ schedule: sched(), window_open: false, next_change_at: null }, now),
      "Nessuna finestra in programma",
    );
  });
});
