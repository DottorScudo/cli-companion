// Modello dell'editor di un file: testo su disco, bozza, impronta, conflitto e sola lettura. Funzioni pure
// a zero dipendenze (solo i tipi dei bindings), importabili sia dall'app sia dai test `node --test`.
//
// L'editor lavora sempre con `\n`: il backend riapplica la fine riga e il BOM del file in scrittura
// (`files_write`), quindi il testo letto si normalizza una volta qui e "modificato" e "Annulla"
// confrontano testi omogenei.

import type { FilesContent } from "../bindings/FilesContent.ts";
import type { FilesEol } from "../bindings/FilesEol.ts";
import type { FilesWriteOutcome } from "../bindings/FilesWriteOutcome.ts";

/** Perche' un file non si modifica. `binary` e `too-large` non hanno nemmeno un testo da mostrare. */
export type ReadOnlyReason = "binary" | "too-large" | "lossy";

/** Il file su disco e' cambiato dopo l'apertura: cosa si sa del suo stato attuale. */
export interface Conflict {
  /** Impronta attuale; `null` se il file non c'e' piu' (o non si legge piu'). */
  currentHash: string | null;
  /** Il file e' sparito: "Sovrascrivi" lo ricrea. */
  deleted: boolean;
}

export interface EditorModel {
  /** Testo su disco come lo conosce l'editor (con `\n`). */
  baseText: string;
  /** Impronta letta all'apertura (o dopo l'ultimo salvataggio); `null` = non si puo' salvare. */
  baseHash: string | null;
  /** Testo nell'editor. */
  draft: string;
  /** Dimensione reale del file in byte. */
  size: number;
  eol: FilesEol;
  bom: boolean;
  readOnly: ReadOnlyReason | null;
  conflict: Conflict | null;
}

/** Il testo con le fini riga `\n`. */
export function normalizeEol(text: string): string {
  return text.replace(/\r\n/g, "\n");
}

/** Il motivo per cui il file non si modifica, o `null` se si puo'. */
export function readOnlyReason(
  content: Pick<FilesContent, "binary" | "too_large" | "lossy" | "text" | "hash">,
): ReadOnlyReason | null {
  if (content.binary) return "binary";
  if (content.too_large || content.text === null) return "too-large";
  // Senza impronta il backend non saprebbe se il file e' cambiato: si legge soltanto.
  if (content.lossy || content.hash === null) return "lossy";
  return null;
}

/** L'avviso sopra l'editor per un file in sola lettura; `null` se non serve. */
export function readOnlyNotice(reason: ReadOnlyReason | null): string | null {
  if (reason === "lossy") return "Il file non è in UTF-8: puoi solo leggerlo. Salvarlo lo rovinerebbe.";
  return null;
}

/** Il modello di un file appena letto. */
export function openModel(content: FilesContent): EditorModel {
  const text = normalizeEol(content.text ?? "");
  return {
    baseText: text,
    baseHash: content.hash,
    draft: text,
    size: content.size,
    eol: content.eol,
    bom: content.bom,
    readOnly: readOnlyReason(content),
    conflict: null,
  };
}

export function isDirty(model: Pick<EditorModel, "baseText" | "draft">): boolean {
  return model.draft !== model.baseText;
}

/** Si puo' salvare: modificabile e modificato. */
export function canSave(model: EditorModel): boolean {
  return model.readOnly === null && isDirty(model);
}

export function edit(model: EditorModel, draft: string): EditorModel {
  return model.readOnly === null && draft !== model.draft ? { ...model, draft } : model;
}

/** "Annulla": la bozza torna al testo su disco. */
export function revert(model: EditorModel): EditorModel {
  return model.draft === model.baseText ? model : { ...model, draft: model.baseText };
}

/** Argomenti di `files_write` a parte percorso e testo. */
export interface WriteArgs {
  expectedHash: string | null;
  create: boolean;
}

/**
 * Cosa mandare al salvataggio. Con un conflitto aperto e' il "Sovrascrivi": si scrive sopra lo stato attuale
 * del file, noto dall'ultima risposta (il suo nuovo hash, o la creazione se e' sparito).
 */
export function writeArgs(model: EditorModel): WriteArgs {
  const { conflict } = model;
  if (conflict === null) return { expectedHash: model.baseHash, create: false };
  return conflict.deleted
    ? { expectedHash: null, create: true }
    : { expectedHash: conflict.currentHash, create: false };
}

/**
 * Applica la risposta di `files_write`. `savedText` e' la bozza mandata (nel frattempo l'utente puo' aver
 * scritto altro: la bozza non si tocca, si aggiorna solo cio' che e' su disco).
 */
export function afterWrite(model: EditorModel, savedText: string, outcome: FilesWriteOutcome): EditorModel {
  if (outcome.result === "saved") {
    const { file } = outcome;
    return { ...model, baseText: savedText, baseHash: file.hash, eol: file.eol, bom: file.bom, conflict: null };
  }
  const { current } = outcome;
  const hash = current === null ? null : current.hash;
  return { ...model, conflict: { currentHash: hash, deleted: hash === null } };
}

/** "Ricarica": si butta la bozza e si riparte dal file com'e' ora. `null` (file sparito) lascia il modello com'e'. */
export function reloadFrom(model: EditorModel, current: FilesContent | null): EditorModel {
  return current === null ? model : openModel(current);
}

/** Messaggio del conflitto, accanto a Ricarica e Sovrascrivi. */
export const CONFLICT_MESSAGE = "Il file è cambiato su disco: ricarica o sovrascrivi.";

/** Fine riga per il piede dell'editor. */
export function eolLabel(eol: FilesEol): string {
  if (eol === "crlf") return "CRLF";
  if (eol === "mixed") return "Misto";
  return "LF";
}

/** Righe del testo: un file vuoto ne ha 1, come l'editor. */
export function lineCount(text: string): number {
  let lines = 1;
  for (let i = 0; i < text.length; i++) if (text.charCodeAt(i) === 10) lines++;
  return lines;
}

export function linesLabel(count: number): string {
  return count === 1 ? "1 riga" : `${count} righe`;
}

/** Il piede dell'editor: linguaggio, codifica, fine riga, righe. */
export function footerParts(model: EditorModel, languageLabel: string): string[] {
  const encoding = model.readOnly === "lossy" ? "Non UTF-8" : model.bom ? "UTF-8 con BOM" : "UTF-8";
  return [languageLabel, encoding, eolLabel(model.eol), linesLabel(lineCount(model.draft))];
}
