import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { FAVICON_RETRY_MS, faviconChecksDue, faviconSrc, nameInitial } from "../src/lib/favicons.ts";

describe("lib/favicons: faviconSrc", () => {
  it("costruisce un URL data: solo per le immagini riconosciute", () => {
    const f = { revision: "r", data: "PHN2Zz4=", source: "favicon.svg" };
    assert.equal(faviconSrc({ ...f, mime: "image/svg+xml" }), "data:image/svg+xml;base64,PHN2Zz4=");
    for (const mime of ["image/png", "image/x-icon", "image/jpeg", "image/gif", "image/webp"]) {
      assert.ok(faviconSrc({ ...f, mime })?.startsWith(`data:${mime};base64,`), mime);
    }
    for (const mime of ["text/html", "image/svg+xml;charset=utf-8", "application/javascript", ""]) {
      assert.equal(faviconSrc({ ...f, mime }), null, mime);
    }
  });

  it("rifiuta un contenuto vuoto o che non è base64", () => {
    const f = { revision: "r", mime: "image/png", source: "x" };
    assert.equal(faviconSrc({ ...f, data: "" }), null);
    assert.equal(faviconSrc({ ...f, data: 'AAAA"><script>' }), null);
    assert.equal(faviconSrc({ ...f, data: "AA AA" }), null);
  });
});

describe("lib/favicons: nameInitial", () => {
  it("prende il primo carattere intero, in maiuscolo", () => {
    assert.equal(nameInitial("cli-companion"), "C");
    assert.equal(nameInitial("  ècole"), "È");
    assert.equal(nameInitial("𝒜lpha"), "𝒜");
    assert.equal(nameInitial("   "), "?");
    assert.equal(nameInitial(""), "?");
  });
});

describe("lib/favicons: faviconChecksDue", () => {
  const now = 10 * FAVICON_RETRY_MS;
  const has = (ids) => (id) => ids.includes(id);

  it("un progetto mai controllato si cerca subito, con o senza favicon", () => {
    assert.deepEqual(faviconChecksDue(["a", "b"], has(["a"]), {}, now), ["a", "b"]);
  });

  it("un progetto senza favicon si ricerca solo a periodo scaduto", () => {
    assert.deepEqual(faviconChecksDue(["a"], has([]), { a: now - FAVICON_RETRY_MS + 1 }, now), []);
    assert.deepEqual(faviconChecksDue(["a"], has([]), { a: now - FAVICON_RETRY_MS }, now), ["a"]);
  });

  it("una favicon già trovata non si ricontrolla a tempo", () => {
    assert.deepEqual(faviconChecksDue(["a"], has(["a"]), { a: 0 }, now), []);
  });

  it("mantiene l'ordine dato", () => {
    const checked = { b: 0, c: now };
    assert.deepEqual(faviconChecksDue(["c", "b", "a"], has([]), checked, now), ["b", "a"]);
  });
});
