import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { hasRowTasks, rowTaskCountsTitle, sameRowTaskCounts } from "../src/lib/rowTaskCounts.ts";
import { taskCountsOf } from "../src/stores/boards.ts";

const counts = (running = 0, queued = 0, standby = 0) => ({ running, queued, standby });
const countsOfTasks = (...statuses) => taskCountsOf({ w: { tasks: statuses.map((status) => ({ status })) } }).w;

describe("contatore dei task in sidebar", () => {
  it("un progetto con soli task in stand-by ha il contatore", () => {
    const c = countsOfTasks("standby", "standby", "done");
    assert.equal(hasRowTasks(c), true);
    assert.equal(rowTaskCountsTitle(c), "0 in corso · 0 in coda · 2 in stand-by");
  });

  it("senza task da mostrare non c'è contatore", () => {
    assert.equal(hasRowTasks(undefined), false);
    assert.equal(hasRowTasks(countsOfTasks()), false);
    assert.equal(hasRowTasks(countsOfTasks("done", "failed")), false);
  });

  it("in corso o in coda bastano a mostrarlo", () => {
    assert.equal(hasRowTasks(counts(1)), true);
    assert.equal(hasRowTasks(counts(0, 1)), true);
  });

  it("il testo omette lo stand-by a zero", () => {
    assert.equal(rowTaskCountsTitle(counts(2, 4)), "2 in corso · 4 in coda");
    assert.equal(rowTaskCountsTitle(counts(2, 4, 1)), "2 in corso · 4 in coda · 1 in stand-by");
  });

  it("sono uguali solo se coincidono tutti e tre i valori", () => {
    assert.equal(sameRowTaskCounts(counts(1, 2, 3), counts(1, 2, 3)), true);
    assert.equal(sameRowTaskCounts(undefined, undefined), true);
    assert.equal(sameRowTaskCounts(undefined, counts()), false);
    for (const other of [counts(9, 2, 3), counts(1, 9, 3), counts(1, 2, 9)]) {
      assert.equal(sameRowTaskCounts(counts(1, 2, 3), other), false);
    }
  });
});
