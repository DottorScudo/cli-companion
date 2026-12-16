import { useEffect } from "react";
import { useOverlayShown } from "../../hooks/useView";
import TaskPanelArea from "./TaskPanelArea";
import TerminalGrid from "./TerminalGrid";

/** Un'altra vista copre i terminali: nessuno deve tenere il focus della tastiera. */
function useBlurTerminalsUnder(overlayShown: boolean): void {
  useEffect(() => {
    if (!overlayShown) return;
    const el = document.activeElement;
    if (el instanceof HTMLElement && el.closest(".xterm")) el.blur();
  }, [overlayShown]);
}

/**
 * Sezione Sessioni: pannello Task a sinistra e area dei pannelli. Resta sempre montata (i terminali non si
 * smontano mai): le altre viste la coprono senza toccarla.
 */
export default function Workbench() {
  useBlurTerminalsUnder(useOverlayShown());

  return (
    <div className="relative flex min-h-0 min-w-0 flex-1">
      <TaskPanelArea />
      <TerminalGrid />
    </div>
  );
}
