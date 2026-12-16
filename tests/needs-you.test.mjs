import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { attentionInfo, needsYou, needsYouKey } from "../src/lib/needsYou.ts";

describe("attentionInfo", () => {
  it("domanda: il testo e le risposte suggerite", () => {
    const info = attentionInfo({
      question: { text: "  Quale branch?  ", options: ["main", "dev"] },
      worker_status: "awaiting_answer",
      last_report: "ignorato",
    });
    assert.deepEqual(info, { label: "DOMANDA", text: "Quale branch?", options: ["main", "dev"] });
  });

  it("domanda senza opzioni ne' testo", () => {
    const info = attentionInfo({ question: { text: "  " }, worker_status: null, last_report: null });
    assert.deepEqual(info, { label: "DOMANDA", text: null, options: [] });
  });

  it("needs_input: permesso, con l'ultimo report se c'e'", () => {
    const info = attentionInfo({ worker_status: "needs_input", last_report: "Bash: cargo test" });
    assert.deepEqual(info, { label: "PERMESSO", text: "Bash: cargo test", options: [] });
  });

  it("worker fermo: in attesa, senza report non c'e' testo", () => {
    const info = attentionInfo({ worker_status: "idle", last_report: null });
    assert.deepEqual(info, { label: "IN ATTESA", text: null, options: [] });
  });

  it("accorcia un report lungo", () => {
    const info = attentionInfo({ worker_status: "needs_input", last_report: "x".repeat(500) });
    assert.ok(info.text.length <= 160);
    assert.ok(info.text.endsWith("…"));
  });
});

describe("needsYou: proposte di progetto", () => {
  const board = (extra = {}) => ({
    tasks: [],
    proposals: [{ id: "p1" }],
    settings_proposals: [{ id: "s1" }],
    ...extra,
  });
  const projectProposal = (id) => ({ id, author: { kind: "pm" }, reason: "r", operations: [], created_at: 1 });

  it("senza proposte di progetto (Progetto spento) l'elenco e' quello di sempre", () => {
    const items = needsYou(board());
    assert.deepEqual(
      items.map((i) => i.kind),
      ["proposal", "settings"],
    );
  });

  it("le proposte di progetto vengono dopo quelle di task e di impostazioni, prima delle attenzioni", () => {
    const tasks = [{ id: "t", status: "failed", blocked_by: [], title: "T", note: null, fail_reason: null }];
    const items = needsYou(board({ tasks }), [projectProposal("pp1"), projectProposal("pp2")]);
    assert.deepEqual(
      items.map((i) => i.kind),
      ["proposal", "settings", "project", "project", "failed"],
    );
    assert.equal(items[2].proposal.id, "pp1");
  });

  it("la chiave distingue le proposte di progetto da quelle con lo stesso id di altri tipi", () => {
    const [, , item] = needsYou(board(), [projectProposal("p1")]);
    assert.equal(needsYouKey(item), "project:p1");
    assert.notEqual(needsYouKey(item), needsYouKey({ kind: "proposal", proposal: { id: "p1" } }));
  });
});

describe("needsYou: task falliti", () => {
  it("un fallito elenca chi blocca, anche i task in stand-by", () => {
    const tasks = [
      { id: "f", status: "failed", blocked_by: [], title: "F", note: null, fail_reason: null },
      { id: "q", status: "queued", blocked_by: ["f"], title: "In coda" },
      { id: "s", status: "standby", blocked_by: ["f"], title: "Trattenuto" },
      { id: "d", status: "done", blocked_by: ["f"], title: "Fatto" },
    ];
    const [item] = needsYou({ tasks, proposals: [], settings_proposals: [] });
    assert.equal(item.kind, "failed");
    assert.deepEqual(item.blocking, ["In coda", "Trattenuto"]);
  });
});
