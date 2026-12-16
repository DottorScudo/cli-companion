import { useEffect, useRef, useState } from "react";
import { Loader2, Plus, X } from "lucide-react";
import { Button } from "../ui/button";
import { Input } from "../ui/input";
import { Switch } from "../ui/switch";
import { api } from "../../lib/tauri";
import { trackSave } from "../../app/actions/settingsSave";
import { useTauriEvent } from "../../hooks/useTauriEvent";
import {
  MAX_WINDOWS,
  addWindow,
  crossesMidnight,
  normalizeSchedule,
  removeWindow,
  sameSchedule,
  scheduleError,
  scheduleStatusText,
  updateWindow,
  windowDescription,
  windowError,
} from "../../lib/schedule";
import type { Schedule, ScheduleState } from "../../lib/schedule";
import { shouldPersist } from "../../lib/settingsSave";
import { SettingRow } from "./shared";

/**
 * App › Orari: interruttore, fasce e “tieni sveglio il computer”. Gli interruttori e le fasce aggiunte o tolte
 * si salvano al cambio, gli orari quando esci dal campo; una bozza non valida non si salva.
 */
export default function HoursPage() {
  const [state, setState] = useState<ScheduleState | null>(null);
  const [draft, setDraft] = useState<Schedule | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  // La bozza segue gli eventi del backend solo finché non è stata modificata.
  const draftRef = useRef<Schedule | null>(null);
  const stateRef = useRef<ScheduleState | null>(null);
  draftRef.current = draft;
  stateRef.current = state;

  useTauriEvent("schedule-state", (s) => {
    const dirty =
      draftRef.current !== null &&
      stateRef.current !== null &&
      !sameSchedule(draftRef.current, stateRef.current.schedule);
    setState(s);
    if (!dirty) setDraft(s.schedule);
  });

  useEffect(() => {
    let cancelled = false;
    api
      .scheduleGet()
      .then((s) => {
        if (cancelled) return;
        setState(s);
        setDraft(s.schedule);
      })
      .catch((e) => !cancelled && setLoadError(String(e)));
    return () => {
      cancelled = true;
    };
  }, []);

  if (loadError) return <p className="text-xs text-destructive">{loadError}</p>;
  if (!state || !draft) {
    return (
      <div className="flex items-center gap-2 text-sm text-muted-foreground">
        <Loader2 className="h-4 w-4 animate-spin" />
        Caricamento…
      </div>
    );
  }

  const problem = scheduleError(draft);

  /** Salva `next` se è valida e diversa da quella salvata. */
  const persist = (next: Schedule) => {
    if (!shouldPersist(scheduleError(next) === null, !sameSchedule(next, state.schedule))) return;
    void trackSave("salvataggio degli orari", async () => {
      const saved = await api.scheduleSet(normalizeSchedule(next));
      setState(saved);
      setDraft(saved.schedule);
    });
  };

  /** Cambia la bozza e salva subito (interruttori, fasce aggiunte o tolte). */
  const change = (next: Schedule) => {
    setDraft(next);
    persist(next);
  };

  return (
    <div className="flex flex-col">
      <SettingRow
        title="Avvia task solo in queste fasce"
        help="Fuori fascia i task in corso finiscono, i nuovi aspettano. Ogni workspace può ignorare gli orari."
      >
        <Switch
          checked={draft.enabled}
          onCheckedChange={(enabled) => change({ ...draft, enabled })}
          label="Avvia task solo nelle fasce orarie"
        />
      </SettingRow>

      <SettingRow
        title="Fasce"
        help="Ora locale. Una fascia può superare la mezzanotte; quelle sovrapposte valgono insieme."
        stack
      >
        {draft.windows.length === 0 && <p className="text-xs text-muted-foreground">Nessuna fascia configurata.</p>}
        {draft.windows.map((w, i) => {
          const err = windowError(w);
          return (
            <div key={i} className="flex flex-col gap-1">
              <div className="flex flex-wrap items-center gap-2">
                <span className="w-9 text-[12px] text-muted-foreground">dalle</span>
                <Input
                  type="time"
                  value={w.start}
                  onChange={(e) =>
                    setDraft({ ...draft, windows: updateWindow(draft.windows, i, { start: e.target.value }) })
                  }
                  onBlur={() => persist(draft)}
                  className="h-8 w-28 font-mono text-[12px]"
                  aria-label={`Inizio della fascia ${i + 1}`}
                />
                <span className="text-[12px] text-muted-foreground">alle</span>
                <Input
                  type="time"
                  value={w.end}
                  onChange={(e) =>
                    setDraft({ ...draft, windows: updateWindow(draft.windows, i, { end: e.target.value }) })
                  }
                  onBlur={() => persist(draft)}
                  className="h-8 w-28 font-mono text-[12px]"
                  aria-label={`Fine della fascia ${i + 1}`}
                />
                {crossesMidnight(w) && !err && (
                  <span className="text-[12px] text-muted-foreground">{windowDescription(w)}: fino al giorno dopo</span>
                )}
                <Button
                  size="icon"
                  variant="ghost"
                  className="ml-auto h-7 w-7"
                  title="Togli la fascia"
                  aria-label={`Togli la fascia ${i + 1}`}
                  onClick={() => change({ ...draft, windows: removeWindow(draft.windows, i) })}
                >
                  <X />
                </Button>
              </div>
              {err && <p className="text-[11px] text-destructive">{err}</p>}
            </div>
          );
        })}
        <div>
          <Button
            size="sm"
            variant="outline"
            disabled={draft.windows.length >= MAX_WINDOWS}
            onClick={() => change({ ...draft, windows: addWindow(draft.windows) })}
          >
            <Plus />
            Aggiungi fascia
          </Button>
        </div>
        {problem && !draft.windows.some((w) => windowError(w) !== null) && (
          <p className="text-[11px] text-destructive">{problem}</p>
        )}
      </SettingRow>

      <SettingRow
        title="Tieni sveglio il computer"
        help="Impedisce lo standby finché c’è un task in corso in un workspace."
      >
        <Switch
          checked={draft.keep_awake}
          onCheckedChange={(keep_awake) => change({ ...draft, keep_awake })}
          label="Impedisci lo standby"
        />
      </SettingRow>

      <p className="mt-4 rounded-md bg-surface-2 px-2.5 py-1.5 text-xs" aria-live="polite">
        {scheduleStatusText(state)}
      </p>
    </div>
  );
}
