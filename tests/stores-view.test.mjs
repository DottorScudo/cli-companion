import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { managerShown, overlayShown } from "../src/stores/view.ts";
import { INITIAL_LAYOUT_STATE } from "../src/stores/layout.ts";
import { INITIAL_UI } from "../src/stores/ui.ts";

const layoutOf = (activeWorkspaceId, activeView = "workspace", focusedWorkspaceId = null) => ({
  layout: { ...INITIAL_LAYOUT_STATE.layout, activeWorkspaceId, activeView },
  focusedWorkspaceId,
});

describe("view: managerShown", () => {
  const ui = { ...INITIAL_UI, managerOpen: { a: true, b: false } };

  it("segue il workspace mostrato", () => {
    assert.equal(managerShown(layoutOf("a"), ui), true);
    assert.equal(managerShown(layoutOf("b"), ui), false);
    assert.equal(managerShown(layoutOf("c"), ui), false);
  });

  it("il workspace a fuoco senza gruppo ha la precedenza", () => {
    assert.equal(managerShown(layoutOf("b", "workspace", "a"), ui), true);
  });

  it("mai nella vista globale", () => {
    assert.equal(managerShown(layoutOf("a", "global"), ui), false);
  });

  it("nessun workspace: niente manager", () => {
    assert.equal(managerShown(layoutOf(null), ui), false);
  });
});

describe("view: overlayShown", () => {
  it("solo il Tasks Manager copre i terminali", () => {
    const ui = { ...INITIAL_UI, managerOpen: { a: true } };
    assert.equal(overlayShown(layoutOf("a"), ui), true);
    assert.equal(overlayShown(layoutOf("b"), ui), false);
    assert.equal(overlayShown(layoutOf("a", "global"), ui), false);
  });
});
