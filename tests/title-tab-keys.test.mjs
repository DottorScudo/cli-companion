import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { tabShiftAnnouncement, titleTabKeyProps } from "../src/lib/titleTabKeys.ts";

/** Preme un tasto sulla tab `w2`: spostamenti richiesti e default annullato. */
function press(key, modifiers = { altKey: true }) {
  const calls = [];
  let prevented = false;
  titleTabKeyProps("w2", (...args) => calls.push(args)).onKeyDown({
    key,
    altKey: false,
    ctrlKey: false,
    shiftKey: false,
    metaKey: false,
    ...modifiers,
    preventDefault: () => (prevented = true),
  });
  return { calls, prevented };
}

describe("titleTabKeyProps", () => {
  it("Alt+freccia sposta nel verso della freccia e annulla il default", () => {
    assert.deepEqual(press("ArrowLeft"), { calls: [["w2", -1]], prevented: true });
    assert.deepEqual(press("ArrowRight"), { calls: [["w2", 1]], prevented: true });
  });

  it("ignora altri tasti e altre combinazioni", () => {
    const ignored = { calls: [], prevented: false };
    assert.deepEqual(press("ArrowUp"), ignored);
    assert.deepEqual(press("Enter"), ignored);
    assert.deepEqual(press("ArrowLeft", {}), ignored);
    for (const extra of ["ctrlKey", "shiftKey", "metaKey"]) {
      assert.deepEqual(press("ArrowLeft", { altKey: true, [extra]: true }), ignored, extra);
    }
  });

  it("dichiara la scorciatoia alle tecnologie assistive", () => {
    assert.equal(titleTabKeyProps("w2", () => {})["aria-keyshortcuts"], "Alt+ArrowLeft Alt+ArrowRight");
  });
});

describe("tabShiftAnnouncement", () => {
  it("dice progetto, posizione e totale", () => {
    assert.equal(tabShiftAnnouncement("X", 3, 5), "Progetto X spostato in posizione 3 di 5");
  });
});
