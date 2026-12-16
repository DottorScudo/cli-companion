import { describe, it } from "node:test";
import assert from "node:assert/strict";
import {
  IDLE_SAVE,
  SAVED_VISIBLE_MS,
  commitOnBlur,
  reconcileDraft,
  reconcileField,
  saveFailed,
  saveStarted,
  saveStatusText,
  saveSucceeded,
  savedExpired,
  shouldPersist,
} from "../src/lib/settingsSave.ts";
import { createSettingsSaveStore } from "../src/stores/settingsSave.ts";

describe("settingsSave: stato della conferma", () => {
  it("a riposo non dice nulla", () => {
    assert.equal(saveStatusText(IDLE_SAVE), null);
  });

  it("durante il salvataggio: «Salvataggio…»", () => {
    const s = saveStarted(IDLE_SAVE);
    assert.equal(s.pending, 1);
    assert.equal(saveStatusText(s), "Salvataggio…");
  });

  it("a salvataggio riuscito: «Salvato», poi sparisce", () => {
    const done = saveSucceeded(saveStarted(IDLE_SAVE));
    assert.deepEqual(done, { pending: 0, saved: true, error: null });
    assert.equal(saveStatusText(done), "Salvato");
    assert.equal(saveStatusText(savedExpired(done)), null);
  });

  it("più salvataggi insieme: «Salvato» solo quando finiscono tutti", () => {
    const two = saveStarted(saveStarted(IDLE_SAVE));
    const first = saveSucceeded(two);
    assert.equal(first.saved, false);
    assert.equal(saveStatusText(first), "Salvataggio…");
    assert.equal(saveStatusText(saveSucceeded(first)), "Salvato");
  });

  it("un errore resta finché non c'è un nuovo salvataggio, e vince su «Salvato»", () => {
    const failed = saveFailed(saveStarted(IDLE_SAVE), "porta non valida");
    assert.equal(saveStatusText(failed), "Non salvato: porta non valida");
    // Un secondo salvataggio riuscito mentre il primo era fallito non cancella l'errore.
    const both = saveSucceeded(saveFailed(saveStarted(saveStarted(IDLE_SAVE)), "no"));
    assert.equal(both.saved, false);
    assert.equal(saveStatusText(both), "Non salvato: no");
    // Un nuovo salvataggio parte pulito.
    assert.equal(saveStarted(failed).error, null);
  });

  it("i contatori non vanno sotto zero", () => {
    assert.equal(saveSucceeded(IDLE_SAVE).pending, 0);
    assert.equal(saveFailed(IDLE_SAVE, "x").pending, 0);
  });

  it("savedExpired senza conferma attiva restituisce lo stesso stato", () => {
    assert.equal(savedExpired(IDLE_SAVE), IDLE_SAVE);
    const failed = saveFailed(IDLE_SAVE, "x");
    assert.equal(savedExpired(failed), failed);
  });

  it("la conferma resta visibile un paio di secondi", () => {
    assert.ok(SAVED_VISIBLE_MS >= 1000 && SAVED_VISIBLE_MS <= 5000);
  });
});

describe("settingsSave: campi di testo", () => {
  it("commitOnBlur: salva solo se il testo normalizzato è cambiato", () => {
    assert.deepEqual(commitOnBlur("ciao", "ciao"), { changed: false, value: "ciao" });
    assert.deepEqual(commitOnBlur("  ciao  ", "ciao"), { changed: false, value: "ciao" });
    assert.deepEqual(commitOnBlur("ciao mondo", "ciao"), { changed: true, value: "ciao mondo" });
  });

  it("commitOnBlur: un campo svuotato è una modifica", () => {
    assert.deepEqual(commitOnBlur("", "ciao"), { changed: true, value: "" });
    assert.deepEqual(commitOnBlur("   ", ""), { changed: false, value: "" });
  });

  it("commitOnBlur: la normalizzazione è quella passata", () => {
    const upper = (t) => t.trim().toUpperCase();
    assert.deepEqual(commitOnBlur("a", "A", upper), { changed: false, value: "A" });
    assert.deepEqual(commitOnBlur("b", "A", upper), { changed: true, value: "B" });
  });

  it("shouldPersist: serve una bozza valida e diversa", () => {
    assert.equal(shouldPersist(true, true), true);
    assert.equal(shouldPersist(false, true), false);
    assert.equal(shouldPersist(true, false), false);
    assert.equal(shouldPersist(false, false), false);
  });
});

describe("settingsSave: bozza e salvato", () => {
  it("reconcileField: una bozza non toccata segue il nuovo salvato", () => {
    assert.equal(reconcileField("a", "a", "b"), "b");
    assert.equal(reconcileField(true, true, false), false);
  });

  it("reconcileField: una bozza che si sta scrivendo resta", () => {
    assert.equal(reconcileField("abcd", "", "abc"), "abcd");
  });

  it("reconcileField: una bozza già uguale al nuovo salvato lo adotta", () => {
    assert.equal(reconcileField("abc", "", "abc"), "abc");
    const saved = ["x"];
    assert.equal(reconcileField(["x"], [], saved), saved);
  });

  it("reconcileField: le liste si confrontano per contenuto", () => {
    const next = ["a", "b"];
    assert.equal(reconcileField(["a"], ["a"], next), next);
    const typing = ["a", "c"];
    assert.equal(reconcileField(typing, ["a"], next), typing);
  });

  it("reconcileDraft: riallinea solo i campi il cui salvato è cambiato e che non si stanno scrivendo", () => {
    // Ho salvato il nome ("Nom" → "Nome") e intanto scrivo nel compito: il compito non deve tornare indietro.
    const prev = { name: "Nom", task: "", kinds: ["a"], enabled: true };
    const draft = { name: "Nome", task: "Fa cos", kinds: ["a"], enabled: true };
    const next = { name: "Nome", task: "", kinds: ["a", "b"], enabled: true };
    assert.deepEqual(reconcileDraft(draft, prev, next), {
      name: "Nome",
      task: "Fa cos",
      kinds: ["a", "b"],
      enabled: true,
    });
  });

  it("reconcileDraft: un salvato cambiato altrove sostituisce una bozza non toccata", () => {
    const prev = { name: "A", task: "t" };
    assert.deepEqual(reconcileDraft({ ...prev }, prev, { name: "B", task: "u" }), { name: "B", task: "u" });
  });

  it("reconcileDraft: senza cambiamenti restituisce la stessa bozza", () => {
    const saved = { name: "A", task: "t" };
    const draft = { name: "A", task: "ti" };
    assert.equal(reconcileDraft(draft, saved, { ...saved }), draft);
  });
});

describe("settingsSave: archivio", () => {
  it("segue le transizioni e si azzera", () => {
    const store = createSettingsSaveStore();
    assert.deepEqual(store.getState(), IDLE_SAVE);
    store.started();
    assert.equal(saveStatusText(store.getState()), "Salvataggio…");
    store.succeeded();
    assert.equal(saveStatusText(store.getState()), "Salvato");
    store.expired();
    assert.equal(saveStatusText(store.getState()), null);
    store.started();
    store.failed("errore");
    assert.equal(saveStatusText(store.getState()), "Non salvato: errore");
    store.reset();
    assert.deepEqual(store.getState(), IDLE_SAVE);
  });

  it("notifica solo quando lo stato cambia", () => {
    const store = createSettingsSaveStore();
    let calls = 0;
    store.subscribe(() => calls++);
    store.expired();
    store.reset();
    assert.equal(calls, 0);
    store.started();
    assert.equal(calls, 1);
  });
});
