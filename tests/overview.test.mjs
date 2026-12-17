import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { homeLead, nextText, nowBar, overviewStats, waitingText } from "../src/lib/overview.ts";

const s = (workspaceId, tone) => ({ workspaceId, tone });

describe("quadro d'insieme", () => {
  it("conta gli agenti al lavoro e in quanti workspace", () => {
    const stats = overviewStats([s("a", "run"), s("a", "run"), s("b", "run"), s("b", "wait"), s("c", "idle")], 3);
    assert.deepEqual(stats, { running: 3, runningWorkspaces: 2, waiting: 3 });
    assert.deepEqual(overviewStats([], 0), { running: 0, runningWorkspaces: 0, waiting: 0 });
  });

  it("singolare e plurale di chi aspetta", () => {
    assert.equal(waitingText(1), "1 aspetta te");
    assert.equal(waitingText(3), "3 aspettano te");
    assert.equal(waitingText(0), "0 aspettano te");
  });

  it("la frase della Home", () => {
    const lead = homeLead({ running: 2, runningWorkspaces: 2, waiting: 3 });
    assert.equal(lead.text, "3 cose aspettano te. 2 agenti al lavoro in 2 workspace.");
    assert.equal(lead.waits, true);
    assert.equal(
      homeLead({ running: 1, runningWorkspaces: 1, waiting: 1 }).text,
      "1 cosa aspetta te. 1 agente al lavoro in 1 workspace.",
    );
    const quiet = homeLead({ running: 0, runningWorkspaces: 0, waiting: 0 });
    assert.equal(quiet.text, "Niente aspetta te. Nessun agente al lavoro.");
    assert.equal(quiet.waits, false);
  });

  it("la barra Adesso: agenti, attese e coda del workspace corrente", () => {
    const board = {
      tasks: [
        { id: "7", status: "running", waiting_on: [], blocked_by: [] },
        { id: "8", status: "queued", waiting_on: [], blocked_by: [] },
      ],
      max_parallel: 2,
      delivery: { mode: "local_merge", parallel: true, merge_method: "squash" },
      paused: false,
      schedule_blocked: false,
    };
    const model = nowBar({ sessions: [s("a", "run"), s("b", "wait")], waiting: 2, workspaceName: "api", board });
    assert.equal(model.running, 1);
    assert.equal(model.waiting, 2);
    assert.equal(model.waitingWord, "aspettano te");
    assert.deepEqual(model.queue, { workspaceName: "api", counts: "1/2", hint: "prossimo #8" });
  });

  it("senza workspace non c'è la coda; senza coda caricata c'è solo il nome", () => {
    assert.equal(nowBar({ sessions: [], waiting: 1, workspaceName: null, board: undefined }).queue, null);
    const model = nowBar({ sessions: [], waiting: 1, workspaceName: "api", board: undefined });
    assert.equal(model.waitingWord, "aspetta te");
    assert.deepEqual(model.queue, { workspaceName: "api", counts: null, hint: null });
  });
});

describe("Home: piede della scheda di un workspace", () => {
  const q = (id) => ({ id, title: `Task ${id}` });
  it("il prossimo in coda, gli altri e gli stand-by", () => {
    assert.equal(nextText([], 0), "Niente in coda");
    assert.equal(nextText([q("7")], 0), "Poi: #7 Task 7");
    assert.equal(nextText([q("7"), q("8"), q("9")], 0), "Poi: #7 Task 7 · altri 2");
    assert.equal(nextText([q("7")], 2), "Poi: #7 Task 7 · 2 in stand-by");
    assert.equal(nextText([], 1), "Niente in coda · 1 in stand-by");
  });
});
