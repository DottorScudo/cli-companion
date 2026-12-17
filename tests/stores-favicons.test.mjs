import { describe, it } from "node:test";
import assert from "node:assert/strict";
import {
  INITIAL_FAVICONS,
  createFaviconsStore,
  faviconSrcOf,
  hasFavicon,
  retain,
  setFavicon,
} from "../src/stores/favicons.ts";

const favicon = (extra = {}) => ({
  revision: "r1",
  mime: "image/png",
  data: "iVBORw0KGgo=",
  source: "public/favicon.png",
  ...extra,
});

describe("stores/favicons: transizioni", () => {
  it("setFavicon memorizza l'URL data: per workspace", () => {
    const s = setFavicon(INITIAL_FAVICONS, "a", favicon());
    assert.equal(faviconSrcOf(s, "a"), "data:image/png;base64,iVBORw0KGgo=");
    assert.equal(faviconSrcOf(s, "b"), undefined);
    assert.ok(hasFavicon(s, "a"));
    assert.ok(!hasFavicon(s, "b"));
  });

  it("la stessa revisione non cambia lo stato, una nuova sì", () => {
    const s = setFavicon(INITIAL_FAVICONS, "a", favicon());
    assert.equal(setFavicon(s, "a", favicon({ source: "favicon.png" })), s);
    const changed = setFavicon(s, "a", favicon({ revision: "r2", data: "AAAA" }));
    assert.notEqual(changed, s);
    assert.equal(faviconSrcOf(changed, "a"), "data:image/png;base64,AAAA");
  });

  it("null toglie la favicon; senza favicon lo stato non cambia", () => {
    const s = setFavicon(INITIAL_FAVICONS, "a", favicon());
    const cleared = setFavicon(s, "a", null);
    assert.equal(faviconSrcOf(cleared, "a"), undefined);
    assert.equal(setFavicon(cleared, "a", null), cleared);
    assert.equal(setFavicon(INITIAL_FAVICONS, "x", null), INITIAL_FAVICONS);
  });

  it("un tipo o un contenuto non mostrabile vale come nessuna favicon", () => {
    const s = setFavicon(INITIAL_FAVICONS, "a", favicon());
    assert.equal(faviconSrcOf(setFavicon(s, "a", favicon({ revision: "r2", mime: "text/html" })), "a"), undefined);
    assert.equal(faviconSrcOf(setFavicon(s, "a", favicon({ revision: "r3", data: 'x" onerror="' })), "a"), undefined);
  });

  it("retain toglie i workspace non più visibili e altrimenti restituisce lo stesso stato", () => {
    let s = setFavicon(INITIAL_FAVICONS, "a", favicon());
    s = setFavicon(s, "b", favicon());
    assert.equal(retain(s, new Set(["a", "b", "c"])), s);
    const kept = retain(s, new Set(["b"]));
    assert.deepEqual(Object.keys(kept.icons), ["b"]);
  });
});

describe("stores/favicons: archivio", () => {
  it("set e retain notificano solo se lo stato cambia", () => {
    const store = createFaviconsStore();
    let calls = 0;
    store.subscribe(() => calls++);
    store.setFavicon("a", favicon());
    store.setFavicon("a", favicon());
    store.retain(new Set(["a"]));
    assert.equal(calls, 1);
    store.retain(new Set());
    assert.equal(calls, 2);
    assert.equal(faviconSrcOf(store.getState(), "a"), undefined);
  });
});
