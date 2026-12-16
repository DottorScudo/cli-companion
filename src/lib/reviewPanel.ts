// Pannello destro della sessione (Modifiche e File): stato, percorsi dei file modificati e testi della
// consegna. Funzioni pure a zero dipendenze (solo i tipi dei bindings), importabili sia dall'app sia dai
// test `node --test`.

import type { FilesRoot } from "../bindings/FilesRoot.ts";

export type PanelTab = "changes" | "files";

export interface ReviewPanelState {
  tab: PanelTab;
  /** Pannello allargato (circa meta' della sessione) invece che stretto. */
  wide: boolean;
  /** File aperto nella scheda File (percorso relativo alla radice); `null` = si vede l'albero. */
  file: string | null;
}

const INITIAL: ReviewPanelState = { tab: "changes", wide: false, file: null };

/** "Modifiche N" dell'intestazione: apre il pannello sulle modifiche, o sui file se non ce ne sono. */
export function showChanges(prev: ReviewPanelState | null, hasChanges: boolean): ReviewPanelState {
  return { ...(prev ?? INITIAL), tab: hasChanges ? "changes" : "files" };
}

/** Un nome file della chat: il pannello si apre sul file. */
export function showFile(prev: ReviewPanelState | null, relPath: string): ReviewPanelState {
  return { ...(prev ?? INITIAL), tab: "files", file: relPath };
}

export function selectTab(prev: ReviewPanelState, tab: PanelTab): ReviewPanelState {
  return prev.tab === tab ? prev : { ...prev, tab };
}

export function setPanelFile(prev: ReviewPanelState, file: string | null): ReviewPanelState {
  return prev.file === file ? prev : { ...prev, file };
}

export function toggleWide(prev: ReviewPanelState): ReviewPanelState {
  return { ...prev, wide: !prev.wide };
}

/** Senza modifiche non c'e' la scheda Modifiche: resta File. */
export function effectiveTab(state: ReviewPanelState, changes: number): PanelTab {
  return changes > 0 ? state.tab : "files";
}

/** Larghezza del pannello nella sessione, in percentuale: stretto o allargato. */
export function panelWidthPercent(wide: boolean): number {
  return wide ? 58 : 40;
}

const WINDOWS_ABSOLUTE = /^([A-Za-z]:\/|\/\/)/;

function slashed(path: string): string {
  return path.replace(/\\/g, "/");
}

/**
 * Il percorso di un file modificato dall'agente relativo alla radice dell'editor, con `/`. L'agente puo'
 * riferirsi al file con un percorso assoluto (Windows o POSIX) o relativo alla sua cartella di lavoro.
 * `null` se il file e' fuori dalla radice. Su una radice Windows le maiuscole non contano.
 */
export function relativeToRoot(rootPath: string, filePath: string): string | null {
  const root = slashed(rootPath).replace(/\/+$/, "");
  const file = slashed(filePath).replace(/^(\.\/)+/, "");
  const absolute = file.startsWith("/") || WINDOWS_ABSOLUTE.test(file);
  if (!absolute) {
    const parts = file.split("/").filter((p) => p !== "" && p !== ".");
    return parts.length === 0 || parts.includes("..") ? null : parts.join("/");
  }
  const insensitive = WINDOWS_ABSOLUTE.test(root);
  const same = (a: string, b: string) => (insensitive ? a.toLowerCase() === b.toLowerCase() : a === b);
  const prefix = `${root}/`;
  if (file.length <= prefix.length || !same(file.slice(0, prefix.length), prefix)) return null;
  const rel = file.slice(prefix.length);
  return rel.split("/").includes("..") ? null : rel;
}

/**
 * Il percorso di un file della radice relativo al workspace, per "Apri in VS Code": il checkout di un
 * sotto-repository lo prefissa; il worktree di un task non e' dentro il workspace (`null`).
 */
export function workspaceRelative(root: FilesRoot, relPath: string): string | null {
  if (root.kind === "task") return null;
  return root.repo === "." || root.repo === "" ? relPath : `${root.repo.replace(/\/+$/, "")}/${relPath}`;
}

/** Messaggio di commit proposto: la prima riga del titolo della sessione. */
export function defaultCommitMessage(sessionTitle: string): string {
  const first = sessionTitle.split("\n")[0]?.trim() ?? "";
  const clipped = first.length > 72 ? `${first.slice(0, 71).trimEnd()}…` : first;
  return clipped === "" ? "Modifiche della sessione" : clipped;
}

/** Quanti file si consegnano: i modificati che stanno dentro la radice. */
export interface Deliverable {
  /** Percorsi relativi alla radice, senza doppioni. */
  paths: string[];
  /** File modificati ma fuori dalla radice (non si consegnano da qui). */
  outside: number;
}

export function deliverable(rootPath: string, filePaths: readonly string[]): Deliverable {
  const paths: string[] = [];
  let outside = 0;
  for (const filePath of filePaths) {
    const rel = relativeToRoot(rootPath, filePath);
    if (rel === null) outside += 1;
    else if (!paths.includes(rel)) paths.push(rel);
  }
  return { paths, outside };
}

/**
 * La vista (radice dell'editor) della sessione: quella con la cartella piu' interna che contiene la cartella
 * di lavoro della sessione (il worktree di un worker, il checkout di un repository); senza una cartella di
 * lavoro o senza corrispondenze, la prima.
 */
export function pickView<T extends { rootPath: string }>(views: readonly T[], cwd: string | null): T | null {
  if (views.length === 0) return null;
  if (cwd === null) return views[0];
  const dir = slashed(cwd).replace(/\/+$/, "");
  const insensitive = WINDOWS_ABSOLUTE.test(dir);
  const norm = (p: string) => (insensitive ? p.toLowerCase() : p);
  let best: T | null = null;
  let bestLength = -1;
  for (const view of views) {
    const root = slashed(view.rootPath).replace(/\/+$/, "");
    const inside = norm(dir) === norm(root) || norm(dir).startsWith(`${norm(root)}/`);
    if (inside && root.length > bestLength) {
      best = view;
      bestLength = root.length;
    }
  }
  return best ?? views[0];
}

/** Descrizione della pull request: i file consegnati. */
export function pullRequestBody(paths: readonly string[]): string {
  return paths.length === 0 ? "" : `Modifiche della sessione:\n\n${paths.map((p) => `- ${p}`).join("\n")}\n`;
}

/** Esito di una consegna, per il messaggio sotto i bottoni. */
export type DeliveryStep = "commit" | "push" | "pr";

export function deliveryDone(step: DeliveryStep, detail: string): string {
  if (step === "commit") return `Commit ${detail} creato e pubblicato`;
  if (step === "push") return `Branch ${detail} pubblicato`;
  return "Pull request aperta";
}

export function deliveryBusy(step: DeliveryStep): string {
  if (step === "commit") return "Commit in corso…";
  if (step === "push") return "Pubblico il branch…";
  return "Apro la pull request…";
}
