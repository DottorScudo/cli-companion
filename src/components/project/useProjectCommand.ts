import { useCallback, useEffect, useRef, useState } from "react";
import { storeProject } from "../../app/project";
import type { ProjectView } from "../../lib/project";

/**
 * Esegue un comando Tauri che restituisce il progetto: lo memorizza, tiene `busy` ed espone l'errore del backend
 * (già in italiano) da mostrare in linea. `run` risolve a true se il comando è riuscito.
 */
export function useProjectCommand() {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const alive = useRef(true);
  useEffect(() => {
    alive.current = true;
    return () => {
      alive.current = false;
    };
  }, []);

  const run = useCallback(async (command: () => Promise<ProjectView>): Promise<boolean> => {
    setBusy(true);
    setError(null);
    try {
      storeProject(await command());
      return true;
    } catch (e) {
      if (alive.current) setError(String(e));
      return false;
    } finally {
      if (alive.current) setBusy(false);
    }
  }, []);

  const clearError = useCallback(() => setError(null), []);
  return { run, busy, error, clearError };
}
