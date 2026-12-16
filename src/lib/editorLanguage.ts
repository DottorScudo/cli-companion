// Linguaggio di un file dell'editor, scelto dal nome. Funzioni pure a zero dipendenze, importabili sia
// dall'app sia dai test `node --test`. Il caricamento della grammatica di CodeMirror e' in
// `components/editor/languages.ts`: qui c'e' solo la scelta.

export type EditorLanguage =
  "javascript" | "jsx" | "typescript" | "tsx" | "rust" | "json" | "markdown" | "css" | "html" | "python" | "text";

export interface LanguageInfo {
  id: EditorLanguage;
  /** Nome mostrato nel piede dell'editor. */
  label: string;
}

const LABELS: Record<EditorLanguage, string> = {
  javascript: "JavaScript",
  jsx: "JavaScript React",
  typescript: "TypeScript",
  tsx: "TypeScript React",
  rust: "Rust",
  json: "JSON",
  markdown: "Markdown",
  css: "CSS",
  html: "HTML",
  python: "Python",
  text: "Testo",
};

const BY_EXTENSION: Record<string, EditorLanguage> = {
  js: "javascript",
  mjs: "javascript",
  cjs: "javascript",
  jsx: "jsx",
  ts: "typescript",
  mts: "typescript",
  cts: "typescript",
  tsx: "tsx",
  rs: "rust",
  json: "json",
  jsonc: "json",
  md: "markdown",
  markdown: "markdown",
  css: "css",
  html: "html",
  htm: "html",
  py: "python",
  pyi: "python",
};

/** File con un nome speciale riconosciuti per intero, in minuscolo. */
const BY_NAME: Record<string, EditorLanguage> = {
  ".babelrc": "json",
  ".eslintrc": "json",
  ".prettierrc": "json",
};

/** Il nome del file, senza cartelle (separatore `/` o `\`). */
function baseName(relPath: string): string {
  return relPath.slice(Math.max(relPath.lastIndexOf("/"), relPath.lastIndexOf("\\")) + 1);
}

/** Il linguaggio di `relPath`; un tipo sconosciuto e' `text` (nessuna evidenziazione). */
export function languageOf(relPath: string): LanguageInfo {
  const name = baseName(relPath).toLowerCase();
  const dot = name.lastIndexOf(".");
  const id = BY_NAME[name] ?? (dot > 0 ? BY_EXTENSION[name.slice(dot + 1)] : undefined) ?? "text";
  return { id, label: LABELS[id] };
}
