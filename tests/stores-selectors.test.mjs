import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { EMPTY_LAYOUT, openTab, setActivePane } from "../src/lib/layout.ts";
import { homeLead, overviewStats } from "../src/lib/overview.ts";
import {
  allSessions,
  attentionCount,
  manualFirst,
  sameSidebarTerminals,
  sidebarTerminals,
  tabLabel,
} from "../src/stores/selectors.ts";

const BUILTINS = [
  { id: "builtin:claude", name: "Claude Code", command: "claude", restore_command: "claude", agent_id: "claude-code" },
];

const ws = (id, extra = {}) => ({
  id,
  name: `WS ${id}`,
  launches: [{ id: "dev", name: "Dev server", command: "npm run dev" }],
  ...extra,
});
const WORKSPACES = [ws("w1"), ws("w2")];
const tab = (key, workspaceId = "w1", extra = {}) => ({
  key,
  workspaceId,
  command: "",
  startCommand: "",
  bot: "Bolt",
  ...extra,
});

/** w1: a, b, c — w2: d. */
const TABS = [tab("a"), tab("b"), tab("c"), tab("d", "w2")];
const layout = () => TABS.reduce((l, t) => openTab(l, t.workspaceId, t.key), EMPTY_LAYOUT);

describe("tabLabel", () => {
  const w = WORKSPACES[0];

  it("priorità: titolo del task > titolo OSC > nome dell'avvio > nome del workspace", () => {
    const t = tab("a", "w1", { launchId: "dev" });
    assert.equal(
      tabLabel(
        t,
        { busy: false, title: "vim", automation: { title: "Task X", status: "running", agentId: "x" } },
        w,
        BUILTINS,
      ),
      "Task X",
    );
    assert.equal(tabLabel(t, { busy: false, title: "vim" }, w, BUILTINS), "vim");
    assert.equal(tabLabel(t, { busy: false }, w, BUILTINS), "Dev server");
    assert.equal(tabLabel(tab("a"), { busy: false }, w, BUILTINS), "WS w1");
    assert.equal(tabLabel(tab("a"), undefined, w, BUILTINS), "WS w1");
  });

  it("il nome dell'avvio viene anche dagli integrati", () => {
    assert.equal(tabLabel(tab("a", "w1", { launchId: "builtin:claude" }), undefined, w, BUILTINS), "Claude Code");
  });

  it("avvio sconosciuto: ripiega sul workspace", () => {
    assert.equal(tabLabel(tab("a", "w1", { launchId: "sparito" }), undefined, w, BUILTINS), "WS w1");
  });

  it("workspace mancante: stringa vuota, ma il titolo OSC vince", () => {
    assert.equal(tabLabel(tab("a", "gone", { launchId: "dev" }), undefined, undefined, BUILTINS), "");
    assert.equal(tabLabel(tab("a"), { busy: false, title: "vim" }, undefined, BUILTINS), "vim");
  });

  it("un titolo del task vuoto non conta", () => {
    const rt = { busy: false, automation: { title: "", status: "running", agentId: "x" } };
    assert.equal(tabLabel(tab("a"), rt, WORKSPACES[0], BUILTINS), "WS w1");
  });
});

describe("sidebarTerminals", () => {
  const derive = (workspaceId, over = {}) =>
    sidebarTerminals(
      workspaceId,
      over.layout ?? layout(),
      over.tabs ?? TABS,
      over.runtime ?? {},
      over.workspaces ?? WORKSPACES,
      BUILTINS,
    );

  it("terminali del workspace nell'ordine della griglia, con etichetta e stato", () => {
    const list = derive("w1", { runtime: { b: { busy: true, title: "vim" } } });
    assert.deepEqual(
      list.map((t) => [t.key, t.label, t.status.tone]),
      [
        ["a", "WS w1", "idle"],
        ["b", "vim", "busy"],
        ["c", "WS w1", "idle"],
      ],
    );
  });

  it("segue l'ordine del layout, non quello di creazione", () => {
    const l = {
      ...layout(),
      groups: layout().groups.map((g) => (g.workspaceId === "w1" ? { ...g, order: ["c", "a", "b"] } : g)),
    };
    assert.deepEqual(
      derive("w1", { layout: l }).map((t) => t.key),
      ["c", "a", "b"],
    );
  });

  it("attivo, worker e apertura", () => {
    const tabs = TABS.map((t) =>
      t.key === "a" ? { ...t, automated: true } : t.key === "b" ? { ...t, openedAt: 1000 } : t,
    );
    const l = setActivePane(layout(), "b");
    const byKey = Object.fromEntries(derive("w1", { layout: l, tabs }).map((t) => [t.key, t]));
    assert.deepEqual([byKey.a.active, byKey.b.active, byKey.c.active], [false, true, false]);
    assert.deepEqual([byKey.a.worker, byKey.b.worker, byKey.c.worker], [true, false, false]);
    assert.equal(byKey.b.openedAt, 1000);
    assert.equal("openedAt" in byKey.c, false);
    assert.equal(byKey.a.workspaceId, "w1");
    assert.equal("pinned" in byKey.a, false);
  });

  it("il tono viene dal tab; per un worker dal suo stato (il prompt arriva dalla riga di comando)", () => {
    const tabs = TABS.map((t) => (t.key === "a" || t.key === "b" ? { ...t, automated: true } : t));
    const worker = (status) => ({ busy: false, automation: { title: "Task", status, agentId: "x" } });
    const tones = (runtime) => Object.fromEntries(derive("w1", { tabs, runtime }).map((t) => [t.key, t.tone]));
    assert.deepEqual(tones({ a: worker("running"), b: worker("completed"), c: { busy: true } }), {
      a: "run",
      b: "ok",
      c: "run",
    });
    assert.equal(tones({ a: worker("failed") }).a, "err");
    assert.equal(tones({ a: worker("needs_input") }).a, "wait");
    assert.equal(tones({ a: worker("starting") }).a, "run");
    // Il tab fermo senza stato del worker resta fermo, come una sessione dell'utente.
    assert.deepEqual(tones({}), { a: "idle", b: "idle", c: "idle" });
  });

  it("il nome interno della sessione (bot) non si mostra", () => {
    const [terminal] = derive("w2");
    assert.equal("bot" in terminal, false);
    assert.equal(terminal.label, "WS w2");
  });

  it("workspace senza gruppo: elenco vuoto; tab sparito dai tab: saltato", () => {
    assert.deepEqual(derive("w9"), []);
    assert.deepEqual(
      derive("w1", { tabs: TABS.filter((t) => t.key !== "b") }).map((t) => t.key),
      ["a", "c"],
    );
  });

  it("l'etichetta usa il nome corrente del workspace dall'elenco", () => {
    const [first] = derive("w1", { workspaces: [ws("w1", { name: "Nuovo nome" })] });
    assert.equal(first.label, "Nuovo nome");
  });
});

describe("sameSidebarTerminals", () => {
  const list = (runtime = {}) => sidebarTerminals("w1", layout(), TABS, runtime, WORKSPACES, BUILTINS);

  it("elenchi ricalcolati con gli stessi dati sono uguali", () => {
    assert.ok(sameSidebarTerminals(list({ a: { busy: true } }), list({ a: { busy: true } })));
  });

  it("cambia con stato, etichetta, lunghezza", () => {
    const base = list();
    assert.ok(!sameSidebarTerminals(base, list({ a: { busy: true } })));
    assert.ok(!sameSidebarTerminals(base, list({ a: { busy: false, title: "x" } })));
    assert.ok(!sameSidebarTerminals(base, base.slice(1)));
  });

  it("cambia con il tono del worker, anche a stato del tab invariato", () => {
    const tabs = TABS.map((t) => (t.key === "a" ? { ...t, automated: true } : t));
    const worker = (status) => ({ a: { busy: false, automation: { title: "Task", status, agentId: "x" } } });
    const of = (runtime) => sidebarTerminals("w1", layout(), tabs, runtime, WORKSPACES, BUILTINS);
    assert.ok(sameSidebarTerminals(of(worker("running")), of(worker("running"))));
    assert.ok(sameSidebarTerminals(of(worker("running")), of(worker("background"))));
    assert.ok(!sameSidebarTerminals(of(worker("running")), of(worker("completed"))));
    assert.ok(!sameSidebarTerminals(of(worker("running")), of({})));
  });

  it("cambia con attivo, worker e apertura", () => {
    const base = list();
    assert.ok(
      !sameSidebarTerminals(
        base,
        base.map((t, i) => (i === 0 ? { ...t, active: !t.active } : t)),
      ),
    );
    assert.ok(
      !sameSidebarTerminals(
        base,
        base.map((t, i) => (i === 0 ? { ...t, worker: !t.worker } : t)),
      ),
    );
    assert.ok(
      !sameSidebarTerminals(
        base,
        base.map((t, i) => (i === 0 ? { ...t, openedAt: 5 } : t)),
      ),
    );
  });
});

describe("manualFirst", () => {
  it("prima le sessioni dell'utente, poi i worker, ciascun gruppo nel suo ordine", () => {
    const tabs = TABS.map((t) => (t.key === "a" ? { ...t, automated: true } : t));
    const list = sidebarTerminals("w1", layout(), tabs, {}, WORKSPACES, BUILTINS);
    assert.deepEqual(
      list.map((t) => t.key),
      ["a", "b", "c"],
    );
    const ordered = manualFirst(list);
    assert.deepEqual(
      ordered.map((t) => [t.key, t.worker]),
      [
        ["b", false],
        ["c", false],
        ["a", true],
      ],
    );
    // Non tocca l'elenco originale e non perde nessuna sessione (il conteggio delle Sessioni include i worker).
    assert.equal(list.length, ordered.length);
    assert.deepEqual(manualFirst([]), []);
  });
});

describe("worker al lavoro nei conteggi", () => {
  const tabs = TABS.map((t) => (t.key === "a" ? { ...t, automated: true } : t));
  const worker = (status) => ({ a: { busy: false, automation: { title: "Task", status, agentId: "x" } } });
  const stats = (runtime) => overviewStats(allSessions(layout(), tabs, runtime, WORKSPACES, BUILTINS), 0);

  it("un worker che lavora conta come agente al lavoro, in Home e nella barra Adesso", () => {
    assert.deepEqual(stats(worker("running")), { running: 1, runningWorkspaces: 1, waiting: 0 });
    assert.equal(homeLead(stats(worker("running"))).working, "1 agente al lavoro in 1 workspace.");
  });

  it("insieme a una sessione dell'utente al lavoro in un altro workspace", () => {
    const runtime = { ...worker("delivering"), d: { busy: true } };
    assert.deepEqual(stats(runtime), { running: 2, runningWorkspaces: 2, waiting: 0 });
  });

  it("un worker completato, fallito o in attesa non conta come al lavoro", () => {
    for (const status of ["completed", "failed", "needs_input", "awaiting_answer", "idle"]) {
      assert.equal(stats(worker(status)).running, 0, status);
    }
    assert.equal(homeLead(stats({})).working, "Nessun agente al lavoro.");
  });
});

describe("allSessions", () => {
  it("le sessioni di tutti i workspace, nell'ordine dell'elenco e poi della griglia", () => {
    const list = allSessions(layout(), TABS, {}, [ws("w2"), ws("w1")], BUILTINS);
    assert.deepEqual(
      list.map((t) => [t.workspaceId, t.key]),
      [
        ["w2", "d"],
        ["w1", "a"],
        ["w1", "b"],
        ["w1", "c"],
      ],
    );
  });

  it("un workspace fuori dall'elenco (archiviato) non conta", () => {
    assert.deepEqual(
      allSessions(layout(), TABS, {}, [ws("w2")], BUILTINS).map((t) => t.key),
      ["d"],
    );
  });
});

describe("attentionCount", () => {
  it("conta i tab che aspettano una risposta", () => {
    const runtime = {
      a: { busy: false, agent: { phase: "needs-input" } },
      b: { busy: false, agent: { phase: "finished" } },
      c: { busy: false, agent: { phase: "needs-input" } },
    };
    assert.equal(attentionCount(TABS, runtime), 2);
    assert.equal(attentionCount(TABS, {}), 0);
    assert.equal(attentionCount([], runtime), 0);
  });

  it("un agente terminato (session-end) non conta", () => {
    assert.equal(attentionCount(TABS, { a: { busy: false, agent: { phase: "needs-input", ended: true } } }), 0);
  });
});
