import { describe, it } from "node:test";
import assert from "node:assert/strict";
import {
  afterWrite,
  canSave,
  edit,
  eolLabel,
  footerParts,
  isDirty,
  lineCount,
  normalizeEol,
  openModel,
  readOnlyNotice,
  readOnlyReason,
  reloadFrom,
  revert,
  writeArgs,
} from "../src/lib/editorModel.ts";
import { languageOf } from "../src/lib/editorLanguage.ts";

const content = (over = {}) => ({
  size: 12,
  text: "uno\ndue\n",
  binary: false,
  too_large: false,
  openable: false,
  hash: "h1",
  eol: "lf",
  bom: false,
  lossy: false,
  ...over,
});

describe("editorLanguage", () => {
  it("sceglie il linguaggio dall'estensione", () => {
    assert.deepEqual(languageOf("src/App.tsx"), { id: "tsx", label: "TypeScript React" });
    assert.equal(languageOf("a/b/main.ts").id, "typescript");
    assert.equal(languageOf("x.mjs").id, "javascript");
    assert.equal(languageOf("lib.rs").id, "rust");
    assert.equal(languageOf("package.json").id, "json");
    assert.equal(languageOf("README.md").id, "markdown");
    assert.equal(languageOf("index.HTML").id, "html");
    assert.equal(languageOf("a\\b\\tool.py").id, "python");
  });

  it("un tipo sconosciuto o senza estensione e' testo", () => {
    assert.deepEqual(languageOf("Makefile"), { id: "text", label: "Testo" });
    assert.equal(languageOf("notes.xyz").id, "text");
    assert.equal(languageOf(".gitignore").id, "text");
  });

  it("alcuni file nascosti noti sono JSON", () => {
    assert.equal(languageOf(".prettierrc").id, "json");
  });
});

describe("editorModel: apertura e sola lettura", () => {
  it("normalizza le fini riga e parte pulito", () => {
    const m = openModel(content({ text: "a\r\nb\r\n", eol: "crlf" }));
    assert.equal(m.baseText, "a\nb\n");
    assert.equal(m.draft, "a\nb\n");
    assert.equal(m.eol, "crlf");
    assert.equal(isDirty(m), false);
    assert.equal(m.readOnly, null);
    assert.equal(normalizeEol("a\r\nb\rc"), "a\nb\rc");
  });

  it("binario, troppo grande e non UTF-8 non si modificano", () => {
    assert.equal(readOnlyReason(content({ binary: true, text: null })), "binary");
    assert.equal(readOnlyReason(content({ too_large: true, text: null, hash: null })), "too-large");
    assert.equal(readOnlyReason(content({ lossy: true })), "lossy");
    assert.equal(readOnlyReason(content()), null);
  });

  it("solo il file non UTF-8 ha un avviso", () => {
    assert.match(readOnlyNotice("lossy"), /non è in UTF-8/);
    assert.equal(readOnlyNotice(null), null);
    assert.equal(readOnlyNotice("binary"), null);
  });

  it("un file in sola lettura ignora le modifiche", () => {
    const m = openModel(content({ lossy: true }));
    assert.equal(edit(m, "altro"), m);
    assert.equal(canSave(m), false);
  });
});

describe("editorModel: bozza", () => {
  it("modificare rende 'modificato', Annulla torna al disco", () => {
    const m = openModel(content());
    const changed = edit(m, "uno\ndue\ntre\n");
    assert.equal(isDirty(changed), true);
    assert.equal(canSave(changed), true);
    assert.equal(edit(changed, "uno\ndue\ntre\n"), changed);
    const back = revert(changed);
    assert.equal(back.draft, "uno\ndue\n");
    assert.equal(isDirty(back), false);
    assert.equal(revert(back), back);
  });

  it("riscrivere il testo originale non e' una modifica", () => {
    const m = edit(edit(openModel(content()), "x"), "uno\ndue\n");
    assert.equal(isDirty(m), false);
    assert.equal(canSave(m), false);
  });
});

describe("editorModel: salvataggio e conflitto", () => {
  const saved = (text, hash) => ({ result: "saved", file: content({ text, hash, eol: "crlf" }) });

  it("un salvataggio riuscito aggiorna disco e impronta", () => {
    const m = edit(openModel(content()), "nuovo\n");
    assert.deepEqual(writeArgs(m), { expectedHash: "h1", create: false });
    const after = afterWrite(m, "nuovo\n", saved("nuovo\r\n", "h2"));
    assert.equal(after.baseText, "nuovo\n");
    assert.equal(after.baseHash, "h2");
    assert.equal(after.eol, "crlf");
    assert.equal(isDirty(after), false);
    assert.equal(after.conflict, null);
  });

  it("quel che si e' scritto mentre si salvava resta nella bozza", () => {
    const m = edit(openModel(content()), "A");
    const typed = edit(m, "AB");
    const after = afterWrite(typed, "A", saved("A", "h2"));
    assert.equal(after.draft, "AB");
    assert.equal(after.baseText, "A");
    assert.equal(isDirty(after), true);
  });

  it("un conflitto tiene la bozza e ricorda il nuovo hash", () => {
    const m = edit(openModel(content()), "mio\n");
    const after = afterWrite(m, "mio\n", { result: "conflict", current: content({ text: "loro\n", hash: "h9" }) });
    assert.equal(after.draft, "mio\n");
    assert.equal(after.baseText, "uno\ndue\n");
    assert.deepEqual(after.conflict, { currentHash: "h9", deleted: false });
  });

  it("Sovrascrivi scrive con il nuovo hash", () => {
    const m = edit(openModel(content()), "mio\n");
    const conflicted = afterWrite(m, "mio\n", { result: "conflict", current: content({ hash: "h9" }) });
    assert.deepEqual(writeArgs(conflicted), { expectedHash: "h9", create: false });
    const done = afterWrite(conflicted, "mio\n", saved("mio\n", "h10"));
    assert.equal(done.conflict, null);
    assert.equal(done.baseHash, "h10");
  });

  it("se il file e' sparito Sovrascrivi lo ricrea", () => {
    const m = edit(openModel(content()), "mio\n");
    const gone = afterWrite(m, "mio\n", { result: "conflict", current: null });
    assert.deepEqual(gone.conflict, { currentHash: null, deleted: true });
    assert.deepEqual(writeArgs(gone), { expectedHash: null, create: true });
  });

  it("Ricarica butta la bozza e riparte dal file attuale", () => {
    const m = edit(openModel(content()), "mio\n");
    const conflicted = afterWrite(m, "mio\n", { result: "conflict", current: content({ text: "loro\n", hash: "h9" }) });
    const reloaded = reloadFrom(conflicted, content({ text: "loro\n", hash: "h9" }));
    assert.equal(reloaded.draft, "loro\n");
    assert.equal(reloaded.baseHash, "h9");
    assert.equal(reloaded.conflict, null);
    assert.equal(reloadFrom(conflicted, null), conflicted);
  });
});

describe("editorModel: piede", () => {
  it("righe e fine riga", () => {
    assert.equal(lineCount(""), 1);
    assert.equal(lineCount("a\nb"), 2);
    assert.equal(lineCount("a\nb\n"), 3);
    assert.equal(eolLabel("crlf"), "CRLF");
    assert.equal(eolLabel("mixed"), "Misto");
    assert.equal(eolLabel("none"), "LF");
  });

  it("linguaggio, codifica, fine riga, righe", () => {
    const m = openModel(content({ text: "a\nb", bom: true, eol: "crlf" }));
    assert.deepEqual(footerParts(m, "Rust"), ["Rust", "UTF-8 con BOM", "CRLF", "2 righe"]);
    assert.equal(footerParts(openModel(content({ text: "x" })), "JSON")[3], "1 riga");
    assert.equal(footerParts(openModel(content({ lossy: true })), "Testo")[1], "Non UTF-8");
  });
});
