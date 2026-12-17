import { useEffect, useRef } from "react";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { bracketMatching, indentOnInput } from "@codemirror/language";
import { Compartment, EditorState } from "@codemirror/state";
import { drawSelection, EditorView, highlightActiveLine, keymap, lineNumbers } from "@codemirror/view";
import type { EditorLanguage } from "../../lib/editorLanguage";
import { report } from "../../lib/errors";
import { loadLanguage } from "./languages";
import { editorTheme } from "./theme";

interface CodeEditorProps {
  /** Il testo: quando cambia da fuori (Annulla, Ricarica) l'editor lo adotta; le digitazioni risalgono con `onChange`. */
  value: string;
  language: EditorLanguage;
  /** Sola lettura: si legge e si seleziona, non si scrive. */
  readOnly: boolean;
  /** Nome accessibile dell'area di testo (il file). */
  label: string;
  onChange: (text: string) => void;
  /** Ctrl+S (o Cmd+S) dentro l'editor. */
  onSave: () => void;
}

/**
 * Editor CodeMirror 6 di un file: numeri di riga, evidenziazione per linguaggio, annulla/ripeti e Ctrl+S.
 * Da usare con una `key` per file: cambiando file l'editor riparte da zero (storia dell'annulla compresa).
 */
export default function CodeEditor({ value, language, readOnly, label, onChange, onSave }: CodeEditorProps) {
  const hostRef = useRef<HTMLDivElement>(null);
  const viewRef = useRef<EditorView | null>(null);
  const languageSlot = useRef(new Compartment());
  const readOnlySlot = useRef(new Compartment());
  // Le callback cambiano a ogni render del genitore: l'editor legge sempre l'ultima.
  const onChangeRef = useRef(onChange);
  const onSaveRef = useRef(onSave);
  useEffect(() => {
    onChangeRef.current = onChange;
    onSaveRef.current = onSave;
  });

  useEffect(() => {
    const host = hostRef.current;
    if (!host) return;
    const view = new EditorView({
      parent: host,
      state: EditorState.create({
        doc: value,
        extensions: [
          lineNumbers(),
          highlightActiveLine(),
          drawSelection(),
          history(),
          indentOnInput(),
          bracketMatching(),
          keymap.of([
            {
              key: "Mod-s",
              preventDefault: true,
              run: () => {
                onSaveRef.current();
                return true;
              },
            },
            ...defaultKeymap,
            ...historyKeymap,
          ]),
          editorTheme,
          languageSlot.current.of([]),
          readOnlySlot.current.of(EditorState.readOnly.of(readOnly)),
          EditorView.contentAttributes.of({ "aria-label": label }),
          EditorView.updateListener.of((update) => {
            if (update.docChanged) onChangeRef.current(update.state.doc.toString());
          }),
        ],
      }),
    });
    viewRef.current = view;
    return () => {
      view.destroy();
      viewRef.current = null;
    };
    // L'editor si crea una volta per `key`: il resto passa dai compartimenti e dagli effetti sotto.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Il testo cambiato da fuori (Annulla, Ricarica) sostituisce il documento; le digitazioni non passano di qui.
  useEffect(() => {
    const view = viewRef.current;
    if (!view || view.state.doc.toString() === value) return;
    view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: value } });
  }, [value]);

  useEffect(() => {
    viewRef.current?.dispatch({ effects: readOnlySlot.current.reconfigure(EditorState.readOnly.of(readOnly)) });
  }, [readOnly]);

  // La grammatica arriva in un secondo momento; una risposta tardiva dopo un cambio di linguaggio si scarta.
  useEffect(() => {
    let current = true;
    loadLanguage(language).then(
      (extension) => {
        if (current) viewRef.current?.dispatch({ effects: languageSlot.current.reconfigure(extension) });
      },
      (e: unknown) => report("caricamento dell'evidenziazione", e),
    );
    return () => {
      current = false;
    };
  }, [language]);

  return <div ref={hostRef} className="min-h-0 flex-1 overflow-hidden" />;
}
