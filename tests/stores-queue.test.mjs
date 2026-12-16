import { describe, it } from "node:test";
import assert from "node:assert/strict";
import {
  INITIAL_QUEUE_UI,
  QUEUE_UI_STORAGE_KEY,
  createQueueStore,
  parseQueueUi,
  readQueueUi,
  setOverlayOpen,
  setView,
  writeQueueUi,
} from "../src/stores/queue.ts";

const memory = (initial) => {
  const data = new Map(initial === undefined ? [] : [[QUEUE_UI_STORAGE_KEY, initial]]);
  return { getItem: (k) => data.get(k) ?? null, setItem: (k, v) => void data.set(k, v), data };
};

describe("coda: stato dell'interfaccia", () => {
  it("si parte dalla Coda, con l'overlay aperto", () => {
    assert.deepEqual(INITIAL_QUEUE_UI, { view: "queue", overlayOpen: true });
  });

  it("le transizioni ritornano lo stesso stato se non cambia nulla", () => {
    assert.equal(setView(INITIAL_QUEUE_UI, "queue"), INITIAL_QUEUE_UI);
    assert.equal(setOverlayOpen(INITIAL_QUEUE_UI, true), INITIAL_QUEUE_UI);
    assert.deepEqual(setView(INITIAL_QUEUE_UI, "plan"), { view: "plan", overlayOpen: true });
    assert.deepEqual(setOverlayOpen(INITIAL_QUEUE_UI, false), { view: "queue", overlayOpen: false });
  });

  it("lo stato salvato si valida: valori sconosciuti tornano a quelli iniziali", () => {
    assert.deepEqual(parseQueueUi({ view: "board", overlayOpen: false }), { view: "board", overlayOpen: false });
    assert.deepEqual(parseQueueUi({ view: "kanban", overlayOpen: "no" }), INITIAL_QUEUE_UI);
    assert.deepEqual(parseQueueUi({ view: "plan" }), { view: "plan", overlayOpen: true });
    assert.equal(parseQueueUi(null), INITIAL_QUEUE_UI);
    assert.equal(parseQueueUi([]), INITIAL_QUEUE_UI);
    assert.equal(parseQueueUi("x"), INITIAL_QUEUE_UI);
  });

  it("lettura e scrittura nello storage; storage assente, vuoto, rotto o che lancia = stato iniziale", () => {
    assert.equal(readQueueUi(null), INITIAL_QUEUE_UI);
    assert.equal(readQueueUi(memory()), INITIAL_QUEUE_UI);
    assert.equal(readQueueUi(memory("{non json")), INITIAL_QUEUE_UI);
    const m = memory();
    writeQueueUi(m, { view: "board", overlayOpen: false });
    assert.deepEqual(readQueueUi(m), { view: "board", overlayOpen: false });
    const throwing = {
      getItem: () => {
        throw new Error("no");
      },
      setItem: () => {
        throw new Error("no");
      },
    };
    assert.equal(readQueueUi(throwing), INITIAL_QUEUE_UI);
    assert.doesNotThrow(() => writeQueueUi(throwing, INITIAL_QUEUE_UI));
  });

  it("l'archivio parte da ciò che è salvato, notifica solo se cambia qualcosa e salva", () => {
    const m = memory(JSON.stringify({ view: "board", overlayOpen: false }));
    const store = createQueueStore(m);
    assert.deepEqual(store.getState(), { view: "board", overlayOpen: false });
    let calls = 0;
    store.subscribe(() => calls++);
    store.setView("board");
    store.setOverlayOpen(false);
    assert.equal(calls, 0);
    store.setOverlayOpen(true);
    store.setView("plan");
    assert.equal(calls, 2);
    assert.deepEqual(JSON.parse(m.data.get(QUEUE_UI_STORAGE_KEY)), { view: "plan", overlayOpen: true });
  });

  it("senza storage l'archivio funziona lo stesso", () => {
    const store = createQueueStore();
    store.setOverlayOpen(false);
    assert.equal(store.getState().overlayOpen, false);
  });
});
