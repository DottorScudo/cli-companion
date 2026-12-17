import { HighlightStyle, syntaxHighlighting } from "@codemirror/language";
import type { Extension } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { tags as t } from "@lezer/highlight";

// Tema scuro dell'editor, costruito sui token CSS dell'app (index.css): cambiando la palette cambia anche
// l'editor. Colori solo da `var(--…)`, nessun valore fisso.

const view = EditorView.theme(
  {
    "&": {
      height: "100%",
      color: "var(--foreground)",
      backgroundColor: "var(--background)",
      fontSize: "12px",
    },
    "&.cm-focused": { outline: "none" },
    ".cm-scroller": { fontFamily: "var(--font-mono)", lineHeight: "1.6", overflow: "auto" },
    ".cm-content": { caretColor: "var(--foreground)", padding: "4px 0" },
    ".cm-line": { padding: "0 12px 0 6px" },
    ".cm-cursor, .cm-dropCursor": { borderLeftColor: "var(--foreground)" },
    "&.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground, .cm-selectionBackground, .cm-content ::selection":
      { backgroundColor: "color-mix(in srgb, var(--ring) 30%, transparent)" },
    ".cm-activeLine": { backgroundColor: "color-mix(in srgb, var(--surface-2) 55%, transparent)" },
    ".cm-gutters": {
      backgroundColor: "var(--background)",
      color: "var(--faint)",
      border: "none",
      borderRight: "1px solid var(--border)",
    },
    ".cm-lineNumbers .cm-gutterElement": { padding: "0 10px 0 12px", minWidth: "3ch" },
    ".cm-activeLineGutter": { backgroundColor: "transparent", color: "var(--text-secondary)" },
    "&.cm-focused .cm-matchingBracket": {
      backgroundColor: "color-mix(in srgb, var(--ring) 22%, transparent)",
      outline: "1px solid color-mix(in srgb, var(--ring) 45%, transparent)",
    },
    ".cm-placeholder": { color: "var(--faint)" },
  },
  { dark: true },
);

const highlight = HighlightStyle.define([
  { tag: [t.keyword, t.operatorKeyword, t.modifier, t.controlKeyword, t.moduleKeyword], color: "var(--chart-1)" },
  { tag: [t.string, t.special(t.string), t.regexp, t.inserted], color: "var(--chart-2)" },
  { tag: [t.number, t.bool, t.null, t.atom, t.unit], color: "var(--chart-3)" },
  { tag: [t.comment, t.lineComment, t.blockComment, t.docComment], color: "var(--faint)", fontStyle: "italic" },
  {
    tag: [t.typeName, t.className, t.namespace, t.definition(t.typeName)],
    color: "color-mix(in srgb, var(--chart-1) 55%, var(--foreground))",
  },
  { tag: [t.function(t.variableName), t.function(t.propertyName), t.macroName], color: "var(--foreground)" },
  { tag: [t.definition(t.variableName), t.definition(t.propertyName)], color: "var(--foreground)" },
  { tag: [t.propertyName, t.attributeName], color: "var(--text-secondary)" },
  { tag: [t.tagName, t.deleted], color: "var(--chart-5)" },
  { tag: [t.operator, t.punctuation, t.bracket, t.separator, t.meta], color: "var(--muted-foreground)" },
  { tag: t.heading, color: "var(--foreground)", fontWeight: "600" },
  { tag: t.strong, fontWeight: "600" },
  { tag: t.emphasis, fontStyle: "italic" },
  { tag: [t.link, t.url], color: "var(--chart-1)", textDecoration: "underline" },
  { tag: t.invalid, color: "var(--destructive)" },
]);

/** Aspetto dell'editor: tema e colori della sintassi. */
export const editorTheme: Extension = [view, syntaxHighlighting(highlight)];
