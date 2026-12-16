// fase 4a: chat. Finestra della lista dei messaggi con altezze variabili.
import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { ESTIMATED_BLOCK_PX, blockHeights, isAtBottom, variableWindow } from "../src/lib/chatVirtual.ts";

const heights = Array.from({ length: 100 }, (_, i) => (i % 2 === 0 ? 100 : 50));
const total = heights.reduce((a, b) => a + b, 0);

describe("finestra a altezze variabili", () => {
  it("in cima disegna i primi blocchi, con lo spazio sotto per gli altri", () => {
    const w = variableWindow({ heights, scrollTop: 0, viewportHeight: 300, overscanPx: 0 });
    assert.equal(w.start, 0);
    assert.equal(w.padTop, 0);
    assert.equal(w.total, total);
    // 100+50+100+50 = 300: il blocco che inizia a 300 tocca il bordo e si disegna.
    assert.equal(w.end, 5);
    assert.equal(w.padTop + heights.slice(w.start, w.end).reduce((a, b) => a + b, 0) + w.padBottom, total);
  });

  it("a meta' lista lo spazio sopra e' la somma dei blocchi saltati", () => {
    const w = variableWindow({ heights, scrollTop: 1500, viewportHeight: 300, overscanPx: 150 });
    const before = heights.slice(0, w.start).reduce((a, b) => a + b, 0);
    assert.equal(w.padTop, before);
    assert.ok(before <= 1500 - 150, "il primo blocco disegnato tocca l'overscan");
    assert.ok(before + heights[w.start] >= 1350);
    const shownBottom = before + heights.slice(w.start, w.end).reduce((a, b) => a + b, 0);
    assert.ok(shownBottom >= 1500 + 300 + 150, "copre la parte visibile piu' l'overscan");
    assert.equal(w.padBottom, total - shownBottom);
  });

  it("in fondo disegna gli ultimi blocchi; oltre il fondo almeno l'ultimo", () => {
    const end = variableWindow({ heights, scrollTop: total - 300, viewportHeight: 300, overscanPx: 0 });
    assert.equal(end.end, 100);
    assert.equal(end.padBottom, 0);
    const beyond = variableWindow({ heights, scrollTop: total + 5000, viewportHeight: 300, overscanPx: 0 });
    assert.deepEqual([beyond.start, beyond.end, beyond.padBottom], [99, 100, 0]);
    assert.equal(beyond.padTop, total - heights[99]);
  });

  it("lista vuota e altezze negative", () => {
    assert.deepEqual(variableWindow({ heights: [], scrollTop: 0, viewportHeight: 100, overscanPx: 10 }), {
      start: 0,
      end: 0,
      padTop: 0,
      padBottom: 0,
      total: 0,
    });
    const w = variableWindow({ heights: [-10, 20], scrollTop: 0, viewportHeight: 100, overscanPx: 0 });
    assert.equal(w.total, 20);
  });

  it("le altezze misurate vincono sulla stima", () => {
    const measured = new Map([["b", 240]]);
    assert.deepEqual(blockHeights(["a", "b"], measured), [ESTIMATED_BLOCK_PX, 240]);
  });

  it("in fondo entro la tolleranza", () => {
    assert.equal(isAtBottom(700, 300, 1000), true);
    assert.equal(isAtBottom(660, 300, 1000), true);
    assert.equal(isAtBottom(600, 300, 1000), false);
    assert.equal(isAtBottom(600, 300, 1000, 120), true);
  });
});
