import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { STATUS_HINT, STATUS_ORDER, STATUS_WORD, statusLegend, statusWord } from "../src/lib/status.ts";

describe("parole di stato", () => {
  it("ogni stato ha la sua parola, in italiano semplice", () => {
    assert.deepEqual(STATUS_WORD, {
      run: "al lavoro",
      wait: "aspetta te",
      idle: "ferma",
      ok: "finita",
      err: "fallita",
    });
  });

  it("la parola porta il tempo, con o senza maiuscola", () => {
    assert.equal(statusWord("run", "1m"), "al lavoro · 1m");
    assert.equal(statusWord("run", "1m 12s", true), "Al lavoro · 1m 12s");
    assert.equal(statusWord("wait"), "aspetta te");
    assert.equal(statusWord("err", null, true), "Fallita");
    assert.equal(statusWord("ok", ""), "finita");
  });

  it("la legenda ha una voce per stato, con parola e spiegazione", () => {
    const legend = statusLegend();
    assert.deepEqual(
      legend.map((l) => l.tone),
      [...STATUS_ORDER],
    );
    assert.deepEqual(
      legend.map((l) => l.word),
      ["Al lavoro", "Aspetta te", "Ferma", "Finita", "Fallita"],
    );
    for (const l of legend) assert.equal(l.hint, STATUS_HINT[l.tone]);
  });
});
