import { describe, it } from "node:test";
import assert from "node:assert/strict";
import {
  dependencyLabels,
  dependsOnText,
  failureReason,
  runningElapsed,
  specExcerpt,
  stripMarkdown,
} from "../src/lib/taskPanel.ts";

const task = (id, status, extra = {}) => ({
  id,
  title: `T ${id}`,
  task: "",
  depends_on: [],
  agent: "claude-code",
  status,
  attempts: 0,
  created_at: 0,
  updated_at: 0,
  waiting_on: [],
  blocked_by: [],
  attention: false,
  ...extra,
});

describe("stripMarkdown / specExcerpt", () => {
  it("toglie titoli, elenchi, enfasi, codice e link", () => {
    const md = "## Titolo\n- usa **grassetto** e `codice`\n1. vedi [la doc](http://x.y)\n```rust\nfn a(){}\n```";
    assert.equal(stripMarkdown(md), "Titolo usa grassetto e codice vedi la doc fn a(){}");
  });
  it("accorcia con i puntini", () => {
    const out = specExcerpt("a".repeat(300), 50);
    assert.equal(out.length, 50);
    assert.ok(out.endsWith("…"));
    assert.equal(specExcerpt("breve"), "breve");
  });
});

describe("dependencyLabels", () => {
  it("usa il titolo se noto, altrimenti l'id", () => {
    const labels = dependencyLabels(["a", "b", "c"], [task("a", "queued")], [{ id: "b", title: "Bee" }]);
    assert.deepEqual(labels, ["T a", "Bee", "c"]);
  });
  it("dependsOnText", () => {
    assert.equal(dependsOnText([]), null);
    assert.equal(dependsOnText(["A", "B"]), "Dipende da A, B");
  });
});

describe("failureReason / runningElapsed", () => {
  it("preferisce la nota, poi il riassunto, su una riga", () => {
    assert.equal(failureReason({ note: " stopped\nby the user ", report: { summary: "x" } }), "stopped by the user");
    assert.equal(failureReason({ note: null, report: { status: "failed", summary: "Test falliti" } }), "Test falliti");
    assert.equal(failureReason({ note: null, report: null }), "");
    assert.equal(
      failureReason({ status: "failed", fail_reason: "stopped", note: null, report: null }),
      "Fermato dall'utente",
    );
    assert.equal(
      failureReason({ status: "failed", fail_reason: "start_failed", note: "git: boom", report: null }),
      "Avvio fallito · git: boom",
    );
  });
  it("runningElapsed: tempo dall'avvio, vuoto se non e' partito", () => {
    assert.equal(runningElapsed({ started_at: 1000 }, 1000 + 12 * 60_000), "12m");
    assert.equal(runningElapsed({ started_at: 1000 }, 31_000), "30s");
    assert.equal(runningElapsed({ started_at: null }, 5), "");
  });
});
