// fase 4a: chat. Raggruppamento delle attivita', schede dei file modificati e
// modifiche della sessione.
import { describe, it } from "node:test";
import assert from "node:assert/strict";
import {
  activitySummary,
  changedFiles,
  chatBlocks,
  sessionChanges,
  toolCategory,
  toolLine,
  toolName,
} from "../src/lib/chatBlocks.ts";

const tool = (id, name, title = null, extra = {}) => ({
  kind: "tool",
  id,
  name,
  title,
  input: "",
  status: "done",
  output: null,
  diffs: [],
  truncated: false,
  ...extra,
});
const diff = (path, added, removed) => ({
  path,
  patch: ["@@ -1 +1 @@", ...Array(added).fill("+a"), ...Array(removed).fill("-b")].join("\n"),
  truncated: false,
});
const user = (id, text = "ciao") => ({ kind: "user", id, text, origin: "chat", truncated: false });
const assistant = (id, text = "ok") => ({ kind: "assistant", id, text, streaming: false, truncated: false });
const reasoning = (id) => ({ kind: "reasoning", id, text: "penso", streaming: false, truncated: false });
const turnEnd = (id, outcome = "ok") => ({ kind: "turn-end", id, outcome, usage: null });

function blocksOf(items) {
  const byId = Object.fromEntries(items.map((i) => [i.id, i]));
  return chatBlocks(
    items.map((i) => i.id),
    byId,
  );
}

const kinds = (blocks) => blocks.map((b) => b.kind);

describe("categorie degli strumenti", () => {
  it("riconosce gli strumenti di agenti diversi dal nome", () => {
    const cases = {
      Read: "read",
      read: "read",
      Grep: "search",
      Glob: "search",
      list: "search",
      Bash: "run",
      shell: "run",
      Edit: "edit",
      MultiEdit: "edit",
      Write: "edit",
      apply_patch: "edit",
      WebFetch: "web",
      WebSearch: "web",
      Task: "agent",
      TodoWrite: "plan",
      update_plan: "plan",
      mcp__cli_companion__get_task: "other",
    };
    for (const [name, category] of Object.entries(cases)) assert.equal(toolCategory(name), category, name);
  });

  it("toglie il prefisso del server MCP", () => {
    assert.equal(toolName("mcp__server__get_task"), "get_task");
    assert.equal(toolName("Read"), "Read");
  });
});

describe("riassunto di un gruppo", () => {
  it("letture e ricerche", () => {
    const tools = [tool("1", "Read", "a.ts"), tool("2", "Read", "b.ts"), tool("3", "Read", "c.ts"), tool("4", "Grep")];
    assert.equal(activitySummary(tools), "Ha letto 3 file e ha cercato nel codice");
  });

  it("modifiche e comandi, con i file distinti dai diff", () => {
    const tools = [
      tool("1", "Write", "x.tsx", { diffs: [diff("src/x.tsx", 3, 0)] }),
      tool("2", "Edit", "y.ts", { diffs: [diff("src/y.ts", 1, 1)] }),
      tool("3", "Edit", "y.ts", { diffs: [diff("src/y.ts", 1, 0)] }),
      tool("4", "Bash", "npm test"),
      tool("5", "Bash", "npm run lint"),
    ];
    assert.equal(activitySummary(tools), "Ha modificato 2 file e ha eseguito comandi");
  });

  it("singolari, elenchi e strumenti sconosciuti", () => {
    assert.equal(activitySummary([tool("1", "Read")]), "Ha letto un file");
    assert.equal(activitySummary([tool("1", "Bash")]), "Ha eseguito un comando");
    assert.equal(activitySummary([tool("1", "mcp__x__get_task")]), "Ha usato get_task");
    assert.equal(
      activitySummary([tool("1", "Read"), tool("2", "foo"), tool("3", "bar")]),
      "Ha letto un file e ha usato 2 strumenti",
    );
    assert.equal(
      activitySummary([tool("1", "Edit", "a"), tool("2", "Read"), tool("3", "Grep")]),
      "Ha modificato un file, ha letto un file e ha cercato nel codice",
    );
  });

  it("la riga del dettaglio ha nome, titolo e righe cambiate", () => {
    assert.equal(toolLine(tool("1", "Read", "src/lib/usage.ts")), "Read src/lib/usage.ts");
    assert.equal(
      toolLine(tool("1", "Edit", "src/lib/usage.ts", { diffs: [diff("src/lib/usage.ts", 41, 3)] })),
      "Edit src/lib/usage.ts   +41 −3",
    );
  });
});

describe("blocchi della chat", () => {
  it("gli strumenti consecutivi formano un gruppo; un messaggio lo chiude", () => {
    const blocks = blocksOf([user("u1"), tool("t1", "Read"), tool("t2", "Grep"), assistant("a1"), tool("t3", "Read")]);
    assert.deepEqual(kinds(blocks), ["user", "activity", "assistant", "activity"]);
    assert.equal(blocks[1].tools.length, 2);
    assert.equal(blocks[1].summary, "Ha letto un file e ha cercato nel codice");
  });

  it("il ragionamento fra due strumenti non spezza il gruppo", () => {
    const blocks = blocksOf([tool("t1", "Read"), reasoning("r1"), tool("t2", "Read")]);
    assert.deepEqual(kinds(blocks), ["activity"]);
    assert.equal(blocks[0].tools.length, 2);
    // Senza strumenti prima, il ragionamento ha la sua riga.
    assert.deepEqual(kinds(blocksOf([reasoning("r1"), assistant("a1")])), ["reasoning", "assistant"]);
  });

  it("i file modificati di un turno compaiono in una scheda alla sua fine", () => {
    const blocks = blocksOf([
      user("u1"),
      tool("t1", "Write", "x", { diffs: [diff("src/x.tsx", 118, 0)] }),
      tool("t2", "Edit", "y", { diffs: [diff("src/y.ts", 9, 1)] }),
      assistant("a1"),
      turnEnd("e1"),
      user("u2"),
    ]);
    assert.deepEqual(kinds(blocks), ["user", "activity", "assistant", "files", "user"]);
    const files = blocks[3];
    assert.deepEqual([files.added, files.removed, files.files.length], [127, 1, 2]);
  });

  it("un turno in corso mostra i file in fondo; un turno ok non lascia righe, uno interrotto si'", () => {
    const open = blocksOf([user("u1"), tool("t1", "Edit", "x", { diffs: [diff("a.ts", 1, 0)] })]);
    assert.deepEqual(kinds(open), ["user", "activity", "files"]);
    assert.deepEqual(kinds(blocksOf([user("u1"), assistant("a1"), turnEnd("e1", "ok")])), ["user", "assistant"]);
    assert.deepEqual(kinds(blocksOf([user("u1"), turnEnd("e1", "interrupted")])), ["user", "turn-end"]);
  });

  it("lo stato del gruppo: in corso ed errori", () => {
    const [group] = blocksOf([
      tool("t1", "Bash", null, { status: "running" }),
      tool("t2", "Bash", null, { status: "error" }),
    ]);
    assert.equal(group.running, true);
    assert.equal(group.failed, 1);
  });

  it("voci mancanti e chiavi stabili", () => {
    const blocks = chatBlocks(["x", "u1"], { u1: user("u1") });
    assert.deepEqual(
      blocks.map((b) => b.key),
      ["u1"],
    );
    assert.equal(blocksOf([tool("t1", "Read")])[0].key, "act:t1");
  });
});

describe("modifiche della sessione", () => {
  it("somma le righe per file, nell'ordine della prima modifica, senza gli strumenti falliti", () => {
    const tools = [
      tool("1", "Edit", null, { diffs: [diff("b.ts", 2, 1)] }),
      tool("2", "Edit", null, { diffs: [diff("a.ts", 1, 0)] }),
      tool("3", "Edit", null, { diffs: [diff("b.ts", 3, 0)] }),
      tool("4", "Edit", null, { status: "error", diffs: [diff("c.ts", 9, 9)] }),
    ];
    assert.deepEqual(
      changedFiles(tools).map((f) => [f.path, f.added, f.removed, f.patches.length]),
      [
        ["b.ts", 5, 1, 2],
        ["a.ts", 1, 0, 1],
      ],
    );
    assert.deepEqual(
      sessionChanges([user("u"), ...tools]).map((f) => f.path),
      ["b.ts", "a.ts"],
    );
  });
});
