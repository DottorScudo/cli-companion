import { useEffect } from "react";
import { useOverlayShown } from "../../hooks/useView";
import ManagerOverlay from "./ManagerOverlay";
import TaskPanelArea from "./TaskPanelArea";
import TerminalGrid from "./TerminalGrid";

/** Il Tasks Manager copre i terminali: nessuno deve tenere il focus della tastiera. */
function useBlurTerminalsUnder(overlayShown: boolean): void {
  useEffect(() => {
    if (!overlayShown) return;
    const el = document.activeElement;
    if (el instanceof HTMLElement && el.closest(".xterm")) el.blur();
  }, [overlayShown]);
}

/** Area di lavoro: pannello Task a sinistra, area dei pannelli e, sopra, il Tasks Manager. */
export default function Workbench() {
  useBlurTerminalsUnder(useOverlayShown());

  return (
    <div className="relative flex min-w-0 flex-1">
      <TaskPanelArea />
      <TerminalGrid />
      <ManagerOverlay />
    </div>
  );
}
