import { useEffect } from "react";
import { toggleMaximizeActivePane, toggleManager } from "../app/actions/view";
import { layoutStore, viewWorkspaceId } from "../stores/layout";
import { modalOpen, uiStore } from "../stores/ui";

/** Ctrl+Maiusc+<key> senza altri modificatori. */
function isChord(e: KeyboardEvent, key: string): boolean {
  return e.ctrlKey && e.shiftKey && !e.altKey && !e.metaKey && e.key.toLowerCase() === key;
}

/** Ascolta la tastiera in fase di cattura, così xterm non vede il tasto. */
function useCaptureShortcut(handler: (e: KeyboardEvent) => void): void {
  useEffect(() => {
    window.addEventListener("keydown", handler, true);
    return () => window.removeEventListener("keydown", handler, true);
  }, [handler]);
}

/** Ctrl+Maiusc+B: apre la sezione Task del workspace mostrato, o torna alle sue Sessioni. */
function onToggleManagerKey(e: KeyboardEvent): void {
  if (!isChord(e, "b")) return;
  // Con un dialogo aperto la scorciatoia non fa nulla.
  if (modalOpen(uiStore.getState())) return;
  e.preventDefault();
  e.stopPropagation();
  const id = viewWorkspaceId(layoutStore.getState());
  if (id) toggleManager(id);
}

/** Ctrl+Maiusc+M: massimizza/ripristina il pannello attivo della vista mostrata. Niente Esc: serve alle CLI. */
function onToggleMaximizeKey(e: KeyboardEvent): void {
  if (!isChord(e, "m")) return;
  e.preventDefault();
  e.stopPropagation();
  toggleMaximizeActivePane();
}

/** Scorciatoie globali di sempre: Ctrl+Maiusc+B (sezione Task) e +M (massimizza). */
export function useShortcuts(): void {
  useCaptureShortcut(onToggleManagerKey);
  useCaptureShortcut(onToggleMaximizeKey);
}
