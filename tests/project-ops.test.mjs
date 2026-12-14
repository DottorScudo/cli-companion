import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { describeOps, isReplanProposal, replanReasons } from "../src/lib/projectOps.ts";

const view = {
  milestones: [{ id: "m1", title: "Beta", description: "", state: "frozen" }],
  goals: [{ id: "g1", title: "Login", description: "", state: "open", milestone: "m1", completions: [] }],
  backlog: [
    {
      id: "b1",
      title: "Crash all'avvio",
      kind: "bug",
      body: "",
      state: "inbox",
      source: { kind: "pm" },
      created_at: 1,
    },
  ],
  decisions: [
    { id: "d1", title: "Usare SQLite", context: "", decision: "x", alternatives: "", goals: [], decided_at: 1 },
  ],
};
const lines = (operations) => describeOps({ operations }, view);
const texts = (operations) => lines(operations).map((l) => l.text);

describe("describeOps", () => {
  it("milestone", () => {
    assert.deepEqual(
      texts([
        { op: "create_milestone", id: "m2", title: "GA", target_date: "2027-03-01" },
        { op: "create_milestone", id: "m3", title: "Senza data" },
        { op: "set_milestone_state", id: "m1", state: "frozen" },
        { op: "set_milestone_state", id: "m1", state: "draft" },
        { op: "set_milestone_state", id: "m1", state: "done" },
        { op: "remove_milestone", id: "m1" },
        { op: "reorder_roadmap", order: ["m2", "m1"] },
      ]),
      [
        "Crea la milestone «GA» (data obiettivo 1 mar 2027)",
        "Crea la milestone «Senza data»",
        "Congela la milestone «Beta»",
        "Scongela la milestone «Beta»",
        "Chiudi la milestone «Beta»",
        "Rimuovi la milestone «Beta»",
        "Riordina la roadmap: «GA» → «Beta»",
      ],
    );
  });

  it("modifica di una milestone: solo i campi toccati", () => {
    assert.deepEqual(
      texts([
        { op: "update_milestone", id: "m1", set: { target_date: "2027-02-01" } },
        { op: "update_milestone", id: "m1", set: { target_date: null } },
        { op: "update_milestone", id: "m1", set: { title: "Release", description: "nuova" } },
      ]),
      [
        "Modifica la milestone «Beta»: data obiettivo 1 feb 2027",
        "Modifica la milestone «Beta»: senza data obiettivo",
        "Modifica la milestone «Beta»: titolo «Release», descrizione",
      ],
    );
  });

  it("obiettivi", () => {
    assert.deepEqual(
      texts([
        { op: "create_goal", id: "g2", title: "Pagamenti", milestone: "m1" },
        { op: "create_goal", id: "g3", title: "Libero" },
        { op: "update_goal", id: "g1", set: { milestone: null, state: "done" } },
        { op: "update_goal", id: "g1", set: { milestone: "m1", state: "dropped", title: "Accesso" } },
        { op: "remove_goal", id: "g1" },
      ]),
      [
        "Crea l'obiettivo «Pagamenti» nella milestone «Beta»",
        "Crea l'obiettivo «Libero»",
        "Modifica l'obiettivo «Login»: tolto dalla milestone, segnato come fatto",
        "Modifica l'obiettivo «Login»: titolo «Accesso», spostato nella milestone «Beta», abbandonato",
        "Rimuovi l'obiettivo «Accesso»",
      ],
    );
  });

  it("backlog", () => {
    assert.deepEqual(
      texts([
        { op: "create_backlog_item", id: "b2", kind: "feature", title: "Dark mode" },
        { op: "create_backlog_item", id: "b3", kind: "debt", title: "Refactor", state: "backlog", goal: "g1" },
        { op: "update_backlog_item", id: "b1", set: { state: "closed" } },
        { op: "update_backlog_item", id: "b1", set: { kind: "idea", goal: "g1", state: "backlog" } },
        { op: "update_backlog_item", id: "b1", set: { goal: null, body: "x" } },
        { op: "remove_backlog_item", id: "b1" },
      ]),
      [
        "Aggiungi all'inbox feature «Dark mode»",
        "Aggiungi al backlog debito «Refactor», per l'obiettivo «Login»",
        "Modifica l'elemento del backlog «Crash all'avvio»: chiuso",
        "Modifica l'elemento del backlog «Crash all'avvio»: tipo idea, promosso all'obiettivo «Login», accolto nel backlog",
        "Modifica l'elemento del backlog «Crash all'avvio»: testo, tolto dall'obiettivo",
        "Rimuovi dal backlog «Crash all'avvio»",
      ],
    );
  });

  it("decisioni", () => {
    assert.deepEqual(
      texts([
        { op: "add_decision", id: "d2", title: "Usare Postgres", decision: "si" },
        { op: "supersede_decision", id: "d1", by: "d2" },
      ]),
      ["Registra la decisione «Usare Postgres»", "La decisione «Usare SQLite» è sostituita da «Usare Postgres»"],
    );
  });

  it("una proposta si riferisce a cio' che crea nelle righe precedenti", () => {
    assert.deepEqual(
      texts([
        { op: "create_milestone", id: "nuova", title: "Alpha" },
        { op: "create_goal", id: "ng", title: "Setup", milestone: "nuova" },
        { op: "update_goal", id: "ng", set: { state: "done" } },
      ]),
      [
        "Crea la milestone «Alpha»",
        "Crea l'obiettivo «Setup» nella milestone «Alpha»",
        "Modifica l'obiettivo «Setup»: segnato come fatto",
      ],
    );
  });

  it("un id sconosciuto resta com'e', anche senza progetto", () => {
    assert.deepEqual(
      describeOps({ operations: [{ op: "remove_goal", id: "g9" }] }, null).map((l) => l.text),
      ["Rimuovi l'obiettivo «g9»"],
    );
  });

  it("una patch senza campi leggibili da' solo il verbo", () => {
    assert.deepEqual(texts([{ op: "update_goal", id: "g1", set: {} }]), ["Modifica l'obiettivo «Login»"]);
  });

  it("non modifica il progetto che legge", () => {
    const before = JSON.stringify(view);
    lines([{ op: "create_goal", id: "g2", title: "Nuovo" }]);
    assert.equal(JSON.stringify(view), before);
  });
});

describe("ripianificazioni", () => {
  const replanned = {
    op: "update_milestone",
    id: "m1",
    set: { target_date: "2027-04-01" },
    replan: { reason: "Slitta per la migrazione" },
  };
  const plain = { op: "create_goal", id: "g5", title: "Altro" };

  it("la riga porta il motivo della ripianificazione, le altre no", () => {
    const [a, b] = lines([replanned, plain]);
    assert.equal(a.replan, "Slitta per la migrazione");
    assert.equal(b.replan, null);
  });

  it("il motivo vale anche per le operazioni degli obiettivi e dello stato", () => {
    const l = lines([
      { op: "set_milestone_state", id: "m1", state: "draft", replan: { reason: "uno" } },
      { op: "create_goal", id: "g6", title: "x", milestone: "m1", replan: { reason: "due" } },
      { op: "remove_goal", id: "g1", replan: { reason: "tre" } },
    ]);
    assert.deepEqual(
      l.map((x) => x.replan),
      ["uno", "due", "tre"],
    );
  });

  it("isReplanProposal e replanReasons", () => {
    assert.equal(isReplanProposal({ operations: [plain] }), false);
    assert.equal(isReplanProposal({ operations: [plain, replanned] }), true);
    assert.deepEqual(replanReasons({ operations: [plain] }), []);
    assert.deepEqual(replanReasons({ operations: [replanned, { ...replanned }, plain] }), ["Slitta per la migrazione"]);
  });
});
