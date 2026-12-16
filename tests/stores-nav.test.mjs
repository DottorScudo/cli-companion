import { describe, it } from "node:test";
import assert from "node:assert/strict";
import {
  INITIAL_NAV,
  createNavStore,
  expand,
  goHome,
  goInbox,
  parseNav,
  retainWorkspaces,
  sessionsInView,
  setCodeTab,
  setInboxFilter,
  showWorkspace,
  toSessionNav,
  toggleExpanded,
} from "../src/stores/nav.ts";

describe("nav: viste e sezioni", () => {
  it("si parte dalle sessioni del workspace mostrato", () => {
    assert.equal(INITIAL_NAV.view, "workspace");
    assert.equal(INITIAL_NAV.section, "sessions");
    assert.equal(sessionsInView(INITIAL_NAV), true);
  });

  it("Home e In attesa di te cambiano la vista ma ricordano la sezione", () => {
    const tasks = showWorkspace(INITIAL_NAV, "tasks");
    const home = goHome(tasks);
    assert.equal(home.view, "home");
    assert.equal(home.section, "tasks");
    assert.equal(sessionsInView(home), false);
    assert.equal(showWorkspace(home).section, "tasks", "tornando al workspace si riapre la sezione di prima");
  });

  it("In attesa di te con o senza filtro", () => {
    const filtered = goInbox(INITIAL_NAV, "w1");
    assert.deepEqual([filtered.view, filtered.inboxFilter], ["inbox", "w1"]);
    assert.equal(goInbox(filtered).inboxFilter, "w1", "senza argomento il filtro resta");
    assert.equal(goInbox(filtered, null).inboxFilter, null);
    assert.equal(setInboxFilter(filtered, "w1"), filtered);
  });

  it("transizioni senza effetto: stesso stato", () => {
    assert.equal(showWorkspace(INITIAL_NAV, "sessions"), INITIAL_NAV);
    assert.equal(showWorkspace(INITIAL_NAV), INITIAL_NAV);
    assert.equal(setCodeTab(INITIAL_NAV, "git"), INITIAL_NAV);
    assert.equal(setInboxFilter(INITIAL_NAV, null), INITIAL_NAV);
    const home = goHome(INITIAL_NAV);
    assert.equal(goHome(home), home);
  });
});

describe("nav: albero della sidebar", () => {
  it("più workspace aperti insieme, nell'ordine di apertura", () => {
    const s = expand(expand(INITIAL_NAV, "b"), "a");
    assert.deepEqual(s.expanded, ["b", "a"]);
    assert.equal(expand(s, "a"), s);
  });

  it("la freccia apre e chiude solo il suo workspace", () => {
    const s = toggleExpanded(toggleExpanded(INITIAL_NAV, "a"), "b");
    assert.deepEqual(s.expanded, ["a", "b"]);
    assert.deepEqual(toggleExpanded(s, "a").expanded, ["b"]);
  });

  it("i workspace che non ci sono più escono dall'albero e dal filtro", () => {
    const s = { ...expand(expand(INITIAL_NAV, "a"), "b"), inboxFilter: "b" };
    const next = retainWorkspaces(s, new Set(["a"]));
    assert.deepEqual(next.expanded, ["a"]);
    assert.equal(next.inboxFilter, null);
    assert.equal(retainWorkspaces(next, new Set(["a", "c"])), next);
  });
});

describe("nav: salvataggio con la sessione", () => {
  it("roundtrip con il workspace mostrato", () => {
    const s = setCodeTab(expand(showWorkspace(INITIAL_NAV, "code"), "w1"), "files");
    const saved = toSessionNav(s, "w1");
    assert.deepEqual(saved, {
      view: "workspace",
      section: "code",
      codeTab: "files",
      workspaceId: "w1",
      expanded: ["w1"],
    });
    const back = parseNav(JSON.parse(JSON.stringify(saved)), ["w1", "w2"]);
    assert.deepEqual(back, { nav: s, workspaceId: "w1" });
  });

  it("il filtro di In attesa di te non si salva", () => {
    const back = parseNav(toSessionNav(goInbox(INITIAL_NAV, "w1"), null), ["w1"]);
    assert.equal(back.nav.view, "inbox");
    assert.equal(back.nav.inboxFilter, null);
  });

  it("sessione senza navigazione (fino alla 0.31, anche con la vista Globale): sessioni dell'ultimo workspace", () => {
    for (const raw of [undefined, null, "x", 5, []]) {
      assert.deepEqual(parseNav(raw, ["w1"]), { nav: INITIAL_NAV, workspaceId: null }, String(raw));
    }
  });

  it("valori sconosciuti tornano a quelli iniziali; workspace inesistenti si scartano", () => {
    const back = parseNav(
      { view: "global", section: "office", codeTab: 3, workspaceId: "gone", expanded: ["w1", "gone", 7, "w1"] },
      ["w1"],
    );
    assert.deepEqual(back.nav, { ...INITIAL_NAV, expanded: ["w1"] });
    assert.equal(back.workspaceId, null);
  });
});

describe("nav: archivio", () => {
  it("notifica solo se cambia", () => {
    const store = createNavStore();
    let calls = 0;
    store.subscribe(() => calls++);
    store.showWorkspace("sessions");
    store.setInboxFilter(null);
    assert.equal(calls, 0);
    store.goInbox("w1");
    store.toggleExpanded("w1");
    store.toggleExpanded("w1");
    assert.equal(calls, 3);
    assert.deepEqual(store.getState().expanded, []);
  });
});
