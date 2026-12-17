// fase 4a: chat. Titolo automatico delle sessioni, tempi e stato dell'intestazione.
import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { ATTACHMENTS_HEADER } from "../src/lib/chatAttachments.ts";
import {
  TITLE_MAX,
  elapsedPrecise,
  elapsedShort,
  firstPromptTitle,
  sessionDot,
  sessionDotLabel,
  sessionTitle,
  truncateTitle,
} from "../src/lib/chatSession.ts";

const user = (id, text) => ({ kind: "user", id, text, origin: "chat", truncated: false });
const assistant = (id, text) => ({ kind: "assistant", id, text, streaming: false, truncated: false });

describe("titolo dal primo messaggio", () => {
  it("prende la prima riga non vuota del primo messaggio dell'utente", () => {
    const items = [
      assistant("a", "benvenuto"),
      user("u1", "\n  Sposta il calcolo   dei limiti\nin usage.ts"),
      user("u2", "altro"),
    ];
    assert.equal(firstPromptTitle(items), "Sposta il calcolo dei limiti");
  });

  it("accorcia i messaggi lunghi sugli spazi, con i puntini", () => {
    const long = "Nella barra di stato i limiti si sovrappongono quando la finestra è stretta, vedi screenshot";
    const title = firstPromptTitle([user("u", long)]);
    assert.ok([...title].length <= TITLE_MAX, title);
    assert.ok(title.endsWith("…") && !title.endsWith(" …"), title);
    assert.ok(long.startsWith(title.slice(0, -1)), title);
    assert.equal(truncateTitle("corto"), "corto");
    assert.equal(truncateTitle("x".repeat(80), 10), `${"x".repeat(9)}…`);
  });

  it("non mostra l'elenco degli allegati; con i soli allegati usa i loro nomi", () => {
    const withFiles = `Guarda\n\n${ATTACHMENTS_HEADER}\n- C:\\d\\attachments\\sessions\\t\\att-1-1\\a.png — a.png (image/png, 1 bytes)`;
    assert.equal(firstPromptTitle([user("u", withFiles)]), "Guarda");
    const onlyFiles = `${ATTACHMENTS_HEADER}\n- /d/attachments/sessions/t/att-1-1/a.png — a.png (image/png, 1 bytes)`;
    assert.equal(firstPromptTitle([user("u", onlyFiles)]), "a.png");
  });

  it("senza messaggi dell'utente non c'e' titolo", () => {
    assert.equal(firstPromptTitle([assistant("a", "ciao")]), null);
    assert.equal(firstPromptTitle([user("u", "   \n  ")]), null);
  });
});

describe("titolo automatico della sessione", () => {
  it("worker: il titolo del task, prima di tutto", () => {
    assert.equal(
      sessionTitle({ workerTitle: "Barra di stato", chatTitle: "x", launchName: "Claude Code" }),
      "Barra di stato",
    );
  });

  it("chat: il primo messaggio", () => {
    assert.equal(
      sessionTitle({ chatTitle: "Correggi i test", launchName: "Claude Code", terminalTitle: "claude" }),
      "Correggi i test",
    );
  });

  it("solo terminale: nome dell'avvio piu' titolo del terminale, senza doppioni", () => {
    assert.equal(
      sessionTitle({ launchName: "PowerShell", terminalTitle: "C:\\Projects\\app" }),
      "PowerShell · C:\\Projects\\app",
    );
    assert.equal(sessionTitle({ launchName: "bash", terminalTitle: "BASH" }), "bash");
    assert.equal(sessionTitle({ terminalTitle: "vim" }), "vim");
    assert.equal(sessionTitle({ launchName: "Dev server" }), "Dev server");
    assert.equal(sessionTitle({ workspaceName: "lampo" }), "lampo");
    assert.equal(sessionTitle({}), "Sessione");
    assert.equal(sessionTitle({ workerTitle: "  ", chatTitle: null, launchName: "  shell " }), "shell");
  });
});

describe("tempi", () => {
  it("compatto per l'intestazione", () => {
    assert.equal(elapsedShort(42_000), "42s");
    assert.equal(elapsedShort(18 * 60_000 + 30_000), "18m");
    assert.equal(elapsedShort(2 * 3_600_000 + 5 * 60_000), "2h 05m");
    assert.equal(elapsedShort(-5), "0s");
  });

  it("preciso per 'Al lavoro'", () => {
    assert.equal(elapsedPrecise(9_000), "9s");
    assert.equal(elapsedPrecise(72_000), "1m 12s");
    assert.equal(elapsedPrecise(3_600_000 + 60_000), "1h 01m");
  });
});

describe("stato dell'intestazione", () => {
  it("i quattro stati dal tono del tab", () => {
    assert.equal(sessionDot("busy"), "run");
    assert.equal(sessionDot("attention"), "wait");
    assert.equal(sessionDot("done"), "ok");
    assert.equal(sessionDot("idle"), "idle");
  });

  it("lo stato del worker vince sul tono dell'agente", () => {
    assert.equal(sessionDot("idle", "failed"), "err");
    assert.equal(sessionDot("busy", "completed"), "ok");
    assert.equal(sessionDot("busy", "awaiting_answer"), "wait");
    assert.equal(sessionDot("busy", "running"), "run");
    assert.equal(sessionDotLabel("wait"), "Aspetta te");
  });

  it("un worker che lavora e' al lavoro anche se il tab e' fermo (il prompt non passa dall'Invio)", () => {
    for (const status of ["starting", "running", "background", "delivering"]) {
      assert.equal(sessionDot("idle", status), "run", status);
    }
    assert.equal(sessionDotLabel(sessionDot("idle", "running")), "Al lavoro");
  });

  it("per un worker la richiesta di risposta vince sul lavoro; fermo o chiuso seguono il tab", () => {
    assert.equal(sessionDot("attention", "running"), "wait");
    assert.equal(sessionDot("idle", "needs_input"), "wait");
    assert.equal(sessionDot("idle", "idle"), "idle");
    assert.equal(sessionDot("done", "closed"), "ok");
    assert.equal(sessionDot("idle", null), "idle");
    assert.equal(sessionDot("idle", "sconosciuto"), "idle");
  });
});
