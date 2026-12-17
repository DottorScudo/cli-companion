import { useEffect, useState } from "react";
import { api } from "../lib/tauri";
import { report } from "../lib/errors";
import type { ScheduleState } from "../lib/schedule";
import { useTauriEvent } from "./useTauriEvent";

/**
 * Lo stato delle impostazioni globali dell'esecuzione (fasce orarie, modalità della coda): letto
 * all'apertura e aggiornato dall'evento `schedule-state`. `null` finché non è arrivato.
 */
export function useScheduleState(): ScheduleState | null {
  const [state, setState] = useState<ScheduleState | null>(null);

  useTauriEvent("schedule-state", setState);

  useEffect(() => {
    let cancelled = false;
    api
      .scheduleGet()
      // Un evento arrivato nel frattempo è più recente della risposta: non lo si sovrascrive.
      .then((s) => !cancelled && setState((current) => current ?? s))
      .catch((err) => report("lettura delle impostazioni della coda", err));
    return () => {
      cancelled = true;
    };
  }, []);

  return state;
}
