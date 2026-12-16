import { Gauge, SlidersHorizontal } from "lucide-react";
import { Button } from "../ui/button";
import UpdateDot from "../UpdateDot";
import { useStore } from "../../hooks/useStore";
import { useHeadroomEnabled } from "../../hooks/useView";
import { openHeadroomDashboard } from "../../app/actions/headroom";
import { openSettings } from "../../app/actions/settings";
import { configStore } from "../../stores/config";
import { uiStore } from "../../stores/ui";

/** Piede della sidebar: Impostazioni (con il pallino se c'è un aggiornamento), Headroom e versione. */
export default function SidebarFooter() {
  const updateAvailable = useStore(uiStore, (s) => s.updateAvailable);
  const appVersion = useStore(configStore, (s) => s.appVersion);
  const headroomEnabled = useHeadroomEnabled();

  return (
    <div className="flex items-center gap-2 border-t px-3 py-2.5">
      <Button
        variant="ghost"
        onClick={openSettings}
        className="h-auto flex-1 justify-start gap-2 px-2 py-[7px] text-[13px] font-normal text-text-secondary hover:text-foreground"
      >
        <SlidersHorizontal className="!size-[15px]" />
        Impostazioni
        {updateAvailable && <UpdateDot />}
      </Button>
      {headroomEnabled && (
        <Button
          type="button"
          variant="ghost"
          size="icon"
          onClick={openHeadroomDashboard}
          aria-label="Headroom"
          title="Dashboard di Headroom"
          className="h-8 w-8 flex-shrink-0 text-text-secondary hover:text-foreground"
        >
          <Gauge className="!size-[15px]" />
        </Button>
      )}
      {appVersion && <span className="font-mono text-[11px] text-faint">v{appVersion}</span>}
    </div>
  );
}
