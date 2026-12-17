import { describe, it } from "node:test";
import assert from "node:assert/strict";
import {
  defaultCommitMessage,
  deliverable,
  effectiveTab,
  pickView,
  pullRequestBody,
  relativeToRoot,
  selectTab,
  setPanelFile,
  showChanges,
  showFile,
  toggleWide,
  workspaceRelative,
} from "../src/lib/reviewPanel.ts";

describe("reviewPanel: stato", () => {
  it("'Modifiche N' apre sulle modifiche, o sui file se non ce ne sono", () => {
    assert.deepEqual(showChanges(null, true), { tab: "changes", wide: false, file: null });
    assert.equal(showChanges(null, false).tab, "files");
  });

  it("riaprire non cambia larghezza e file", () => {
    const open = { tab: "files", wide: true, file: "a.ts" };
    assert.deepEqual(showChanges(open, true), { tab: "changes", wide: true, file: "a.ts" });
  });

  it("un nome della chat apre la scheda File su quel file", () => {
    assert.deepEqual(showFile({ tab: "changes", wide: true, file: null }, "src/a.ts"), {
      tab: "files",
      wide: true,
      file: "src/a.ts",
    });
    assert.equal(showFile(null, "a.ts").file, "a.ts");
  });

  it("scheda, file e larghezza", () => {
    const s = { tab: "changes", wide: false, file: null };
    assert.equal(selectTab(s, "changes"), s);
    assert.equal(selectTab(s, "files").tab, "files");
    assert.equal(setPanelFile(s, null), s);
    assert.equal(setPanelFile(s, "a").file, "a");
    assert.equal(toggleWide(s).wide, true);
  });

  it("senza modifiche resta la scheda File", () => {
    assert.equal(effectiveTab({ tab: "changes", wide: false, file: null }, 0), "files");
    assert.equal(effectiveTab({ tab: "changes", wide: false, file: null }, 2), "changes");
  });
});

describe("reviewPanel: percorsi dei file modificati", () => {
  it("un percorso assoluto Windows diventa relativo alla radice", () => {
    assert.equal(relativeToRoot("C:\\Projects\\app", "C:\\Projects\\app\\src\\a.ts"), "src/a.ts");
    assert.equal(relativeToRoot("C:\\Projects\\app\\", "c:/projects/APP/src/a.ts"), "src/a.ts");
  });

  it("un percorso assoluto POSIX distingue le maiuscole", () => {
    assert.equal(relativeToRoot("/home/u/app", "/home/u/app/src/a.ts"), "src/a.ts");
    assert.equal(relativeToRoot("/home/u/app", "/home/u/App/src/a.ts"), null);
  });

  it("un percorso relativo resta relativo", () => {
    assert.equal(relativeToRoot("/home/u/app", "src/a.ts"), "src/a.ts");
    assert.equal(relativeToRoot("/home/u/app", "./src\\a.ts"), "src/a.ts");
  });

  it("fuori dalla radice o con .. e' null", () => {
    assert.equal(relativeToRoot("/home/u/app", "/etc/hosts"), null);
    assert.equal(relativeToRoot("/home/u/app", "/home/u/app"), null);
    assert.equal(relativeToRoot("/home/u/app", "/home/u/application/a.ts"), null);
    assert.equal(relativeToRoot("/home/u/app", "../a.ts"), null);
    assert.equal(relativeToRoot("/home/u/app", "/home/u/app/../x.ts"), null);
  });

  it("deliverable toglie i doppioni e conta i file fuori radice", () => {
    const result = deliverable("/p", ["/p/a.ts", "/p/a.ts", "/p/b/c.ts", "/altro/x.ts"]);
    assert.deepEqual(result, { paths: ["a.ts", "b/c.ts"], outside: 1 });
  });

  it("il percorso per VS Code: sotto-repository prefissato, worktree di un task no", () => {
    assert.equal(workspaceRelative({ kind: "repo", repo: "." }, "src/a.ts"), "src/a.ts");
    assert.equal(workspaceRelative({ kind: "repo", repo: "api/" }, "src/a.ts"), "api/src/a.ts");
    assert.equal(workspaceRelative({ kind: "task", task_id: "t1" }, "src/a.ts"), null);
  });
});

describe("reviewPanel: vista della sessione", () => {
  const views = [
    { id: "repo:.", rootPath: "C:\\p" },
    { id: "repo:api", rootPath: "C:\\p\\api" },
    { id: "task:1", rootPath: "C:\\p\\.worktrees\\t1" },
  ];

  it("sceglie la radice piu' interna che contiene la cartella di lavoro", () => {
    assert.equal(pickView(views, "C:\\p\\.worktrees\\t1")?.id, "task:1");
    assert.equal(pickView(views, "c:\\p\\api\\src")?.id, "repo:api");
    assert.equal(pickView(views, "C:\\p")?.id, "repo:.");
  });

  it("senza cartella o senza corrispondenza e' la prima", () => {
    assert.equal(pickView(views, null)?.id, "repo:.");
    assert.equal(pickView(views, "D:\\altro")?.id, "repo:.");
    assert.equal(pickView([], null), null);
  });

  it("un prefisso che non e' una cartella non conta", () => {
    assert.equal(pickView(views, "C:\\p\\api2")?.id, "repo:.");
  });
});

describe("reviewPanel: testi della consegna", () => {
  it("il messaggio di commit parte dal titolo della sessione", () => {
    assert.equal(defaultCommitMessage("Barra di stato\nsecondo rigo"), "Barra di stato");
    assert.equal(defaultCommitMessage("   "), "Modifiche della sessione");
    assert.equal(defaultCommitMessage("x".repeat(100)).length, 72);
  });

  it("la descrizione elenca i file", () => {
    assert.equal(pullRequestBody([]), "");
    assert.equal(pullRequestBody(["a.ts", "b.ts"]), "Modifiche della sessione:\n\n- a.ts\n- b.ts\n");
  });
});
