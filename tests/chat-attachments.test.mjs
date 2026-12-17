// fase 4a: chat. Allegati -> messaggio: cosa parte all'invio, come l'elenco in
// fondo al messaggio (scritto dal backend) torna allegato sopra il fumetto.
import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import {
  ATTACHMENTS_HEADER,
  ATTACHMENTS_MAX,
  attachmentRejection,
  formatSize,
  isPreviewableImage,
  locateAttachment,
  pastedImageName,
  sendPayload,
  splitAttachments,
} from "../src/lib/chatAttachments.ts";

const root = path.dirname(path.dirname(fileURLToPath(import.meta.url)));
const WIN = "C:\\Users\\Me\\AppData\\Roaming\\app\\attachments\\sessions\\tab-1\\att-1-2\\shot.png";
const WSL = "/mnt/c/Users/Me/AppData/Roaming/app/attachments/sessions/tab-1/att-1-3/console errori.log";

describe("elenco degli allegati nel messaggio", () => {
  it("l'intestazione e' la stessa del backend", () => {
    const rust = readFileSync(path.join(root, "src-tauri", "src", "chat", "outgoing.rs"), "utf8");
    const match = rust.match(/pub const ATTACHMENTS_HEADER: &str = "([^"]+)";/);
    assert.ok(match, "costante non trovata in outgoing.rs");
    assert.equal(match[1], ATTACHMENTS_HEADER);
  });

  it("separa il testo dagli allegati, con percorsi Windows e WSL", () => {
    const text = `Guarda lo screenshot\n\n${ATTACHMENTS_HEADER}\n- ${WIN} — shot.png (image/png, 2.0 KB)\n- ${WSL} — console errori.log (text/plain, 4.0 KB)`;
    const { body, attachments } = splitAttachments(text);
    assert.equal(body, "Guarda lo screenshot");
    assert.deepEqual(attachments, [
      { name: "shot.png", mime: "image/png", sizeText: "2.0 KB", path: WIN, session: "tab-1", id: "att-1-2" },
      {
        name: "console errori.log",
        mime: "text/plain",
        sizeText: "4.0 KB",
        path: WSL,
        session: "tab-1",
        id: "att-1-3",
      },
    ]);
  });

  it("un percorso che il backend non ha ricavato resta senza anteprima", () => {
    const text = `${ATTACHMENTS_HEADER}\n- (path unavailable) — a.pdf (application/pdf, 1 bytes)`;
    const { body, attachments } = splitAttachments(text);
    assert.equal(body, "");
    assert.deepEqual(attachments, [
      { name: "a.pdf", mime: "application/pdf", sizeText: "1 bytes", path: null, session: null, id: null },
    ]);
  });

  it("senza intestazione o con un elenco diverso il testo resta intero", () => {
    assert.deepEqual(splitAttachments("solo testo"), { body: "solo testo", attachments: [] });
    const odd = `prima\n${ATTACHMENTS_HEADER}\nqualcos'altro`;
    assert.deepEqual(splitAttachments(odd), { body: odd, attachments: [] });
    const empty = `prima\n${ATTACHMENTS_HEADER}\n`;
    assert.deepEqual(splitAttachments(empty), { body: empty, attachments: [] });
  });

  it("sessione e id solo da un percorso con la forma della cartella degli allegati", () => {
    assert.deepEqual(locateAttachment(WIN, "shot.png"), { session: "tab-1", id: "att-1-2" });
    assert.equal(locateAttachment(WIN, "altro.png"), null);
    assert.equal(locateAttachment("C:\\x\\sessions\\tab-1\\att-1\\a.png", "a.png"), null);
    assert.equal(locateAttachment("/d/attachments/sessions/../att-1/a.png", "a.png"), null);
  });
});

describe("dal composer all'invio", () => {
  const att = (status, id, key = id ?? status) => ({ key, name: "a", size: 1, mime: "text/plain", status, id });

  it("partono il testo ripulito e gli id degli allegati pronti, nell'ordine", () => {
    assert.deepEqual(sendPayload("  ciao  ", [att("ready", "att-2"), att("error"), att("ready", "att-1")]), {
      text: "ciao",
      ids: ["att-2", "att-1"],
    });
    assert.deepEqual(sendPayload("", [att("ready", "att-1")]), { text: "", ids: ["att-1"] });
  });

  it("niente da inviare senza testo ne' allegati pronti", () => {
    assert.equal(sendPayload("   ", []), null);
    assert.equal(sendPayload("", [att("uploading"), att("error", undefined, "e")]), null);
  });

  it("limiti di numero e dimensione, come il backend", () => {
    assert.equal(attachmentRejection(0, { name: "a", size: 10 }), null);
    assert.match(attachmentRejection(ATTACHMENTS_MAX, { name: "a", size: 1 }), /5 allegati/);
    assert.match(attachmentRejection(0, { name: "grande.zip", size: 10 * 1024 * 1024 + 1 }), /grande\.zip.*10 MB/);
  });
});

describe("dettagli", () => {
  it("dimensioni leggibili come nel backend", () => {
    assert.equal(formatSize(0), "0 bytes");
    assert.equal(formatSize(1023), "1023 bytes");
    assert.equal(formatSize(1536), "1.5 KB");
    assert.equal(formatSize(10 * 1024 * 1024), "10.0 MB");
  });

  it("anteprima solo per le immagini bitmap", () => {
    assert.equal(isPreviewableImage("image/png"), true);
    assert.equal(isPreviewableImage("image/svg+xml"), false);
    assert.equal(isPreviewableImage("application/pdf"), false);
  });

  it("nome di uno screenshot incollato", () => {
    const at = new Date(2026, 11, 16, 9, 5, 7);
    assert.equal(pastedImageName(at), "screenshot-20261216-090507.png");
    assert.equal(pastedImageName(at, "image/jpeg"), "screenshot-20261216-090507.jpg");
  });
});
