import { useCallback, useEffect, useRef, useState } from "react";
import type { FilesRoot } from "../../bindings/FilesRoot";
import { afterWrite, edit, isDirty, openModel, reloadFrom, revert, writeArgs } from "../../lib/editorModel";
import type { EditorModel } from "../../lib/editorModel";
import { errorMessage, report } from "../../lib/errors";
import { api } from "../../lib/tauri";

export type EditorFileState =
  { status: "loading" } | { status: "error"; message: string } | { status: "ready"; model: EditorModel };

export interface EditorFile {
  state: EditorFileState;
  saving: boolean;
  /** La bozza digitata nell'editor. */
  change: (draft: string) => void;
  /** "Annulla": la bozza torna al testo su disco. */
  undo: () => void;
  /** Salva la bozza; con un conflitto aperto e' il "Sovrascrivi". */
  save: () => void;
  /** "Ricarica": butta la bozza e rilegge il file. */
  reload: () => void;
}

/**
 * Lo stato di un file aperto nell'editor: lettura, bozza, salvataggio e conflitto (logica in `editorModel`).
 * `stored` e' il modello gia' aperto (con una bozza) per questo file: si riparte da quello invece di rileggerlo.
 * `refreshKey` rilegge il file (il pulsante "Aggiorna" dell'albero) solo se non ci sono modifiche non salvate.
 * `onModel` riceve ogni nuovo modello: chi lo tiene decide se conservarlo (una bozza) o scartarlo.
 */
export function useEditorFile(
  workspaceId: string,
  root: FilesRoot,
  relPath: string,
  refreshKey: number,
  stored: EditorModel | undefined,
  onModel: (model: EditorModel) => void,
): EditorFile {
  const [state, setState] = useState<EditorFileState>(
    stored ? { status: "ready", model: stored } : { status: "loading" },
  );
  const [saving, setSaving] = useState(false);
  // Lo stato corrente in un ref, aggiornato insieme a ogni `setState`: i salvataggi e le riletture
  // asincrone partono dall'ultimo modello, non da quello del render che li ha creati.
  const stateRef = useRef(state);
  const onModelRef = useRef(onModel);
  useEffect(() => {
    onModelRef.current = onModel;
  });
  const savingRef = useRef(false);

  const apply = useCallback((update: (model: EditorModel) => EditorModel) => {
    const current = stateRef.current;
    if (current.status !== "ready") return;
    const next = update(current.model);
    if (next === current.model) return;
    stateRef.current = { status: "ready", model: next };
    setState(stateRef.current);
    onModelRef.current(next);
  }, []);

  // Prima lettura, e riletture su richiesta (non sopra una bozza).
  const firstRead = useRef(true);
  useEffect(() => {
    const first = firstRead.current;
    firstRead.current = false;
    const current = stateRef.current;
    if (first && current.status === "ready") return;
    if (current.status === "ready" && isDirty(current.model)) return;
    let live = true;
    if (current.status !== "ready") setState({ status: "loading" });
    api.filesRead(workspaceId, root, relPath).then(
      (content) => {
        if (!live) return;
        const model = openModel(content);
        stateRef.current = { status: "ready", model };
        setState(stateRef.current);
        onModelRef.current(model);
      },
      (e: unknown) => {
        if (!live) return;
        report("lettura del file", e);
        if (stateRef.current.status !== "ready") setState({ status: "error", message: errorMessage(e) });
      },
    );
    return () => {
      live = false;
    };
  }, [workspaceId, root, relPath, refreshKey]);

  const change = useCallback((draft: string) => apply((m) => edit(m, draft)), [apply]);
  const undo = useCallback(() => apply(revert), [apply]);

  const save = useCallback(() => {
    const current = stateRef.current;
    if (current.status !== "ready" || savingRef.current) return;
    const { model } = current;
    if (model.readOnly !== null || (!isDirty(model) && model.conflict === null)) return;
    const text = model.draft;
    const { expectedHash, create } = writeArgs(model);
    savingRef.current = true;
    setSaving(true);
    api
      .filesWrite(workspaceId, root, relPath, text, expectedHash, create)
      .then(
        (outcome) => apply((m) => afterWrite(m, text, outcome)),
        (e: unknown) => report("salvataggio del file", e, { notify: true }),
      )
      .finally(() => {
        savingRef.current = false;
        setSaving(false);
      });
  }, [workspaceId, root, relPath, apply]);

  const reload = useCallback(() => {
    api.filesRead(workspaceId, root, relPath).then(
      (content) => apply((m) => reloadFrom(m, content)),
      (e: unknown) => report("lettura del file", e, { notify: true }),
    );
  }, [workspaceId, root, relPath, apply]);

  return { state, saving, change, undo, save, reload };
}
