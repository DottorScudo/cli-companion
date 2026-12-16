import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { titleTabDragProps } from "../src/lib/titleTabDragProps.ts";

function recorder() {
  const calls = [];
  const record =
    (name) =>
    (...args) =>
      calls.push([name, ...args]);
  const handlers = {
    onStart: record("start"),
    onOver: record("over"),
    onLeave: record("leave"),
    onDrop: record("drop"),
    onEnd: record("end"),
  };
  return { calls, props: titleTabDragProps("w2", handlers) };
}

/** Evento di trascinamento finto: tab larga 100px a partire da x = 300. */
function dragEvent({ types = [], clientX = 0, inside = false } = {}) {
  const data = new Map(types.map((t) => [t, ""]));
  const e = {
    prevented: false,
    preventDefault: () => (e.prevented = true),
    clientX,
    relatedTarget: {},
    currentTarget: { contains: () => inside, getBoundingClientRect: () => ({ left: 300, width: 100 }) },
    dataTransfer: {
      get types() {
        return [...data.keys()];
      },
      setData: (type, value) => data.set(type, value),
    },
  };
  return e;
}

/** Tipi dei dati di un trascinamento iniziato da una tab. */
function tabTypes() {
  const e = dragEvent();
  recorder().props.onDragStart(e);
  return e.dataTransfer.types;
}

describe("titleTabDragProps", () => {
  it("l'avvio non usa text/plain (pannelli, sidebar e campi di testo)", () => {
    const { calls, props } = recorder();
    const e = dragEvent();
    props.onDragStart(e);
    assert.equal(e.dataTransfer.types.length, 1);
    assert.ok(!e.dataTransfer.types.includes("text/plain"));
    assert.deepEqual(calls, [["start", "w2"]]);
  });

  it("sopra la tab: accetta il rilascio e dice il lato", () => {
    const { calls, props } = recorder();
    const left = dragEvent({ types: tabTypes(), clientX: 320 });
    const right = dragEvent({ types: tabTypes(), clientX: 380 });
    props.onDragOver(left);
    props.onDragOver(right);
    assert.ok(left.prevented && right.prevented);
    assert.deepEqual(calls, [
      ["over", "w2", "before"],
      ["over", "w2", "after"],
    ]);
  });

  it("il trascinamento di un pannello o di un workspace non è accettato", () => {
    const { calls, props } = recorder();
    const over = dragEvent({ types: ["text/plain"], clientX: 320 });
    const drop = dragEvent({ types: ["text/plain"] });
    props.onDragOver(over);
    props.onDrop(drop);
    assert.ok(!over.prevented && !drop.prevented);
    assert.deepEqual(calls, []);
  });

  it("il rilascio di una tab arriva al gestore", () => {
    const { calls, props } = recorder();
    const drop = dragEvent({ types: tabTypes() });
    props.onDrop(drop);
    assert.ok(drop.prevented);
    assert.deepEqual(calls, [["drop"]]);
  });

  it("uscire dalla tab conta, passare sul suo contenuto no", () => {
    const { calls, props } = recorder();
    props.onDragLeave(dragEvent({ inside: true }));
    assert.deepEqual(calls, []);
    props.onDragLeave(dragEvent());
    assert.deepEqual(calls, [["leave", "w2"]]);
  });
});
