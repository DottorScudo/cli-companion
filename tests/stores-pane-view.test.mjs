import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { INITIAL_PANE_VIEWS, createPaneViewStore, forgetTab, paneViewOf, setPaneView } from "../src/stores/paneView.ts";

describe("paneView: transizioni", () => {
  it("senza voce la vista e' la chat (predefinita per gli agenti che la supportano)", () => {
    assert.equal(paneViewOf(INITIAL_PANE_VIEWS, "t"), "chat");
  });

  it("setPaneView sceglie il terminale per un tab, senza toccare gli altri", () => {
    const s = setPaneView(setPaneView(INITIAL_PANE_VIEWS, "a", "terminal"), "b", "terminal");
    assert.equal(paneViewOf(s, "a"), "terminal");
    assert.equal(paneViewOf(s, "b"), "terminal");
    assert.equal(paneViewOf(s, "c"), "chat");
  });

  it("stessa vista = stesso stato", () => {
    const s = setPaneView(INITIAL_PANE_VIEWS, "a", "terminal");
    assert.equal(setPaneView(s, "a", "terminal"), s);
    assert.equal(setPaneView(INITIAL_PANE_VIEWS, "a", "chat"), INITIAL_PANE_VIEWS);
  });

  it("tornare alla chat toglie la voce", () => {
    const s = setPaneView(INITIAL_PANE_VIEWS, "a", "terminal");
    assert.deepEqual(setPaneView(s, "a", "chat"), {});
  });

  it("forgetTab toglie la voce; tab senza voce = stesso stato", () => {
    const s = setPaneView(INITIAL_PANE_VIEWS, "a", "terminal");
    assert.deepEqual(forgetTab(s, "a"), {});
    assert.equal(forgetTab(s, "zzz"), s);
    assert.equal(forgetTab(s, "toString"), s);
  });
});

describe("paneView: archivio", () => {
  it("notifica solo se cambia qualcosa", () => {
    const store = createPaneViewStore();
    let calls = 0;
    store.subscribe(() => calls++);
    store.choose("a", "terminal");
    store.choose("a", "terminal");
    assert.equal(calls, 1);
    store.forget("a");
    store.forget("a");
    assert.equal(calls, 2);
    assert.equal(paneViewOf(store.getState(), "a"), "chat");
  });
});
