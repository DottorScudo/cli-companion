// fase 4a: chat. Dalla lista delle voci della chat ai blocchi che la vista
// disegna, come nel prototipo: le chiamate agli strumenti consecutive diventano
// una riga grigia espandibile ("Ha letto 3 file e ha cercato nel codice"), le
// modifiche ai file di un turno una scheda "N file modificati +a −d", i turni
// conclusi bene non lasciano righe. Logica pura: nessun React, nessun agente
// in particolare (i nomi degli strumenti si classificano per parole chiave).

import type { ChatItem } from "../bindings/ChatItem.ts";
import type { FileDiff } from "../bindings/FileDiff.ts";
import { diffStats } from "./chatFormat.ts";

type Of<K extends ChatItem["kind"]> = Extract<ChatItem, { kind: K }>;
export type ToolItem = Of<"tool">;

/** Che cosa ha fatto uno strumento, per il riassunto del gruppo. */
export type ToolCategory = "read" | "search" | "edit" | "run" | "web" | "agent" | "plan" | "other";

/** Un file modificato in un turno (o in tutta la sessione), con i suoi diff. */
export interface FileChange {
  path: string;
  added: number;
  removed: number;
  patches: FileDiff[];
}

export type ChatBlock =
  | { kind: "user"; key: string; item: Of<"user"> }
  | { kind: "assistant"; key: string; item: Of<"assistant"> }
  | { kind: "reasoning"; key: string; item: Of<"reasoning"> }
  | { kind: "activity"; key: string; tools: ToolItem[]; summary: string; running: boolean; failed: number }
  | { kind: "files"; key: string; files: FileChange[]; added: number; removed: number }
  | { kind: "todo"; key: string; item: Of<"todo"> }
  | { kind: "permission"; key: string; item: Of<"permission"> }
  | { kind: "question"; key: string; item: Of<"question"> }
  | { kind: "notice"; key: string; item: Of<"notice"> }
  | { kind: "turn-end"; key: string; item: Of<"turn-end"> };

const CATEGORY_WORDS: [ToolCategory, RegExp][] = [
  ["plan", /todo|plan/i],
  ["agent", /^(task|agent)$|subagent/i],
  ["web", /web|fetch|browse|url/i],
  ["edit", /edit|write|patch|replace|create|delete|move|rename|notebook/i],
  ["run", /bash|shell|exec|command|terminal|powershell|run|cmd/i],
  ["search", /grep|glob|search|find|ls$|^ls|list|codesearch/i],
  ["read", /read|view|cat|open|get_?file/i],
];

/** Il nome di uno strumento senza il prefisso del server MCP (`mcp__server__get_task` -> `get_task`). */
export function toolName(name: string): string {
  if (!name.startsWith("mcp__")) return name;
  const parts = name.split("__");
  return parts[parts.length - 1] || name;
}

/** La categoria di uno strumento dal suo nome (Read, Bash, apply_patch, grep…). */
export function toolCategory(name: string): ToolCategory {
  const plain = toolName(name);
  for (const [category, words] of CATEGORY_WORDS) if (words.test(plain)) return category;
  return "other";
}

const fileCount = (n: number) => (n === 1 ? "un file" : `${n} file`);
const timesCount = (n: number, one: string, many: string) => (n === 1 ? one : many);

/** I file distinti toccati da strumenti di modifica: dai diff, altrimenti dal titolo. */
function editedFiles(tools: readonly ToolItem[]): number {
  const paths = new Set<string>();
  let anonymous = 0;
  for (const tool of tools) {
    if (tool.diffs.length > 0) tool.diffs.forEach((d) => paths.add(d.path));
    else if (tool.title) paths.add(tool.title);
    else anonymous += 1;
  }
  return paths.size + anonymous;
}

/**
 * Riassunto di un gruppo di strumenti, in italiano e al passato: "Ha letto 3
 * file e ha cercato nel codice", "Ha modificato 2 file e ha eseguito comandi".
 */
export function activitySummary(tools: readonly ToolItem[]): string {
  const by = new Map<ToolCategory, ToolItem[]>();
  for (const tool of tools) {
    const category = toolCategory(tool.name);
    by.set(category, [...(by.get(category) ?? []), tool]);
  }
  const parts: string[] = [];
  const edits = by.get("edit");
  const reads = by.get("read");
  if (edits) parts.push(`ha modificato ${fileCount(editedFiles(edits))}`);
  if (reads) parts.push(`ha letto ${fileCount(reads.length)}`);
  if (by.has("search")) parts.push("ha cercato nel codice");
  const runs = by.get("run");
  if (runs) parts.push(timesCount(runs.length, "ha eseguito un comando", "ha eseguito comandi"));
  if (by.has("web")) parts.push("ha consultato il web");
  if (by.has("plan")) parts.push("ha aggiornato il piano");
  const agents = by.get("agent");
  if (agents) parts.push(timesCount(agents.length, "ha avviato un sottoagente", "ha avviato sottoagenti"));
  const others = by.get("other");
  if (others) {
    const names = [...new Set(others.map((t) => toolName(t.name)))];
    parts.push(names.length === 1 ? `ha usato ${names[0]}` : `ha usato ${names.length} strumenti`);
  }
  const sentence =
    parts.length <= 1 ? (parts[0] ?? "") : `${parts.slice(0, -1).join(", ")} e ${parts[parts.length - 1]}`;
  return sentence.charAt(0).toUpperCase() + sentence.slice(1);
}

/** Una riga del dettaglio di un gruppo: nome, titolo e righe cambiate. */
export function toolLine(tool: ToolItem): string {
  const stats = tool.diffs.reduce(
    (sum, d) => {
      const s = diffStats(d.patch);
      return { added: sum.added + s.added, removed: sum.removed + s.removed };
    },
    { added: 0, removed: 0 },
  );
  const diff = tool.diffs.length > 0 ? `   +${stats.added} −${stats.removed}` : "";
  return `${toolName(tool.name)}${tool.title ? ` ${tool.title}` : ""}${diff}`;
}

/** I file modificati dagli strumenti, nell'ordine della prima modifica, con le righe sommate. */
export function changedFiles(tools: Iterable<ToolItem>): FileChange[] {
  const byPath = new Map<string, FileChange>();
  for (const tool of tools) {
    if (tool.status === "error") continue;
    for (const diff of tool.diffs) {
      const stats = diffStats(diff.patch);
      const prev = byPath.get(diff.path);
      if (prev) {
        prev.added += stats.added;
        prev.removed += stats.removed;
        prev.patches.push(diff);
      } else {
        byPath.set(diff.path, { path: diff.path, added: stats.added, removed: stats.removed, patches: [diff] });
      }
    }
  }
  return [...byPath.values()];
}

/** I file modificati in tutta la conversazione ("Modifiche N" dell'intestazione). */
export function sessionChanges(items: Iterable<ChatItem>): FileChange[] {
  const tools: ToolItem[] = [];
  for (const item of items) if (item.kind === "tool") tools.push(item);
  return changedFiles(tools);
}

function filesBlock(key: string, files: FileChange[]): ChatBlock {
  const added = files.reduce((n, f) => n + f.added, 0);
  const removed = files.reduce((n, f) => n + f.removed, 0);
  return { kind: "files", key, files, added, removed };
}

/**
 * I blocchi della vista, in ordine. Gli strumenti consecutivi (anche con un
 * ragionamento in mezzo) formano un gruppo; i file modificati in un turno
 * compaiono in una scheda alla sua fine (o in fondo, se il turno e' in corso);
 * un turno concluso bene non lascia righe.
 */
export function chatBlocks(order: readonly string[], byId: Readonly<Record<string, ChatItem>>): ChatBlock[] {
  const blocks: ChatBlock[] = [];
  let group: ToolItem[] = [];
  let turnTools: ToolItem[] = [];

  const flushGroup = () => {
    if (group.length === 0) return;
    blocks.push({
      kind: "activity",
      key: `act:${group[0].id}`,
      tools: group,
      summary: activitySummary(group),
      running: group.some((t) => t.status === "running" || t.status === "pending"),
      failed: group.filter((t) => t.status === "error").length,
    });
    group = [];
  };
  const flushTurn = (key: string) => {
    flushGroup();
    const files = changedFiles(turnTools);
    if (files.length > 0) blocks.push(filesBlock(`files:${key}`, files));
    turnTools = [];
  };

  for (const id of order) {
    const item = byId[id];
    if (!item) continue;
    switch (item.kind) {
      case "tool":
        group.push(item);
        turnTools.push(item);
        break;
      case "reasoning":
        // Il ragionamento fra due strumenti non spezza il gruppo: si mostra dopo.
        if (group.length === 0) blocks.push({ kind: "reasoning", key: item.id, item });
        break;
      case "user":
        flushTurn(item.id);
        blocks.push({ kind: "user", key: item.id, item });
        break;
      case "turn-end":
        flushTurn(item.id);
        if (item.outcome !== "ok") blocks.push({ kind: "turn-end", key: item.id, item });
        break;
      default:
        flushGroup();
        blocks.push({ kind: item.kind, key: item.id, item } as ChatBlock);
    }
  }
  flushTurn("open");
  return blocks;
}
