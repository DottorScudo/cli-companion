import { describe, it } from "node:test";
import assert from "node:assert/strict";
import {
  INITIAL_TITLE_TAB_DRAG,
  createTitleTabDragStore,
  dragOver,
  endDrag,
  leaveDrag,
  retainDrag,
  startDrag,
} from "../src/stores/titleTabDrag.ts";

const dragging = () => startDrag(INITIAL_TITLE_TAB_DRAG, "w1");

describe("titleTabDrag", () => {
  it("start imposta l'origine senza bersaglio", () => {
    const s = dragging();
    assert.deepEqual(s, { dragId: "w1", dropTarget: null });
    assert.equal(startDrag(s, "w1"), s);
  });

  it("dragOver senza una tab trascinata non fa nulla", () => {
    assert.equal(dragOver(INITIAL_TITLE_TAB_DRAG, "w2", "before"), INITIAL_TITLE_TAB_DRAG);
  });

  it("dragOver segue tab e lato; stesso bersaglio = stesso stato", () => {
    const over = dragOver(dragging(), "w2", "before");
    assert.deepEqual(over.dropTarget, { id: "w2", pos: "before" });
    assert.equal(dragOver(over, "w2", "before"), over);
    assert.deepEqual(dragOver(over, "w2", "after").dropTarget, { id: "w2", pos: "after" });
  });

  it("sulla tab trascinata il bersaglio si spegne", () => {
    const s = dragging();
    assert.equal(dragOver(s, "w1", "after"), s);
    assert.equal(dragOver(dragOver(s, "w2", "after"), "w1", "after").dropTarget, null);
  });

  it("leave spegne solo il bersaglio corrente", () => {
    const over = dragOver(dragging(), "w2", "after");
    assert.equal(leaveDrag(over, "w3"), over);
    assert.deepEqual(leaveDrag(over, "w2"), { dragId: "w1", dropTarget: null });
  });

  it("end azzera tutto; già a riposo = stesso stato", () => {
    assert.deepEqual(endDrag(dragOver(dragging(), "w2", "after")), INITIAL_TITLE_TAB_DRAG);
    assert.equal(endDrag(INITIAL_TITLE_TAB_DRAG), INITIAL_TITLE_TAB_DRAG);
  });

  it("il trascinamento decade se la tab trascinata sparisce", () => {
    const s = dragging();
    assert.equal(retainDrag(s, ["w2", "w1"]), s);
    assert.deepEqual(retainDrag(s, ["w2"]), INITIAL_TITLE_TAB_DRAG);
    assert.equal(retainDrag(INITIAL_TITLE_TAB_DRAG, []), INITIAL_TITLE_TAB_DRAG);
  });

  it("lo store: ciclo completo e nessuna notifica a vuoto", () => {
    const store = createTitleTabDragStore();
    let calls = 0;
    store.subscribe(() => calls++);
    store.end();
    store.leave("w2");
    store.dragOver("w2", "before");
    store.retain([]);
    assert.equal(calls, 0);
    store.start("w1");
    store.dragOver("w2", "before");
    assert.deepEqual(store.getState(), { dragId: "w1", dropTarget: { id: "w2", pos: "before" } });
    store.end();
    assert.equal(calls, 3);
  });
});
