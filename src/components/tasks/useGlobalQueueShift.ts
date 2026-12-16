import { useCallback, useLayoutEffect, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import { entryKey, globalPositionBefore, globalShiftBefore } from "../../lib/globalQueue";
import type { GlobalQueueEntry, TaskRef } from "../../lib/globalQueue";
import { QUEUE_SHIFT_KEYS, queueShiftAnnouncement } from "../../lib/globalQueueKeys";
import { altShiftStep } from "../../lib/shiftKeys";
import type { Workspace } from "../../lib/tauri";

/** La riga spostata da tastiera, finché la lista non la mostra al nuovo posto. */
interface PendingFocus {
  key: string;
  from: number;
  row: HTMLElement;
  focused: HTMLElement;
}

/**
 * Alt+↑/↓ sulle righe della coda globale: chiede lo spostamento, lo annuncia e tiene il focus sulla riga (il
 * DOM lo perde quando React riposiziona il nodo).
 */
export function useGlobalQueueShift(
  entries: GlobalQueueEntry<Workspace>[],
  onMove: (task: TaskRef, before: TaskRef | null) => Promise<boolean>,
) {
  const [announcement, setAnnouncement] = useState("");
  const pending = useRef<PendingFocus | null>(null);

  useLayoutEffect(() => {
    const moved = pending.current;
    if (!moved || entries.findIndex((e) => entryKey(e) === moved.key) === moved.from) return;
    pending.current = null;
    if (document.activeElement !== null && document.activeElement !== document.body) return;
    // L'elemento può essere sparito ("In cima" sul task arrivato primo): allora il titolo della riga.
    const target = moved.focused.isConnected ? moved.focused : moved.row.querySelector("button");
    target?.focus();
  }, [entries]);

  const onKeyDown = useCallback(
    (e: KeyboardEvent<HTMLElement>, key: string) => {
      const step = altShiftStep(e, QUEUE_SHIFT_KEYS);
      if (!step) return;
      e.preventDefault();
      const from = entries.findIndex((x) => entryKey(x) === key);
      const before = globalShiftBefore(entries, key, step);
      if (from < 0 || before === undefined) return;
      const { task, workspace } = entries[from];
      const position = globalPositionBefore(entries, key, before);
      pending.current = { key, from, row: e.currentTarget, focused: e.target as HTMLElement };
      void onMove({ workspaceId: workspace.id, taskId: task.id }, before).then((moved) => {
        if (moved) setAnnouncement(queueShiftAnnouncement(task.title, workspace.name, position, entries.length));
        else pending.current = null;
      });
    },
    [entries, onMove],
  );

  return { onKeyDown, announcement };
}
