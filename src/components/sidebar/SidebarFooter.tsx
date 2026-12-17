import { Gauge, Settings } from "lucide-react";
import UpdateDot from "../UpdateDot";
import { useStore } from "../../hooks/useStore";
import { useHeadroomEnabled } from "../../hooks/useView";
import { openHeadroomDashboard } from "../../app/actions/headroom";
import { openSettings } from "../../app/actions/settings";
import { configStore } from "../../stores/config";
import { uiStore } from "../../stores/ui";
import StatusLegend from "./StatusLegend";
import UsageMeters from "./UsageMeters";
import { ICON_BTN } from "./styles";

/**
 * Piede della sidebar: limiti di utilizzo (prima stavano nella barra di stato), poi Impostazioni con il
 * pallino dell'aggiornamento e la versione, la legenda degli stati (?) e Headroom se è attivo.
 */
export default function SidebarFooter() {
  const updateAvailable = useStore(uiStore, (s) => s.updateAvailable);
  const appVersion = useStore(configStore, (s) => s.appVersion);
  const headroomEnabled = useHeadroomEnabled();

  return (
    <div className="flex flex-col gap-2 border-t px-2 pb-2 pt-2.5">
      <UsageMeters />
      <div className="flex items-center gap-1">
        <button
          type="button"
          onClick={openSettings}
          className="flex h-[30px] min-w-0 flex-1 items-center gap-2.5 rounded-md px-2.5 text-left text-[13px] text-text-secondary transition-colors hover:bg-surface hover:text-foreground focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
        >
          <Settings className="h-4 w-4 flex-shrink-0" aria-hidden="true" />
          <span className="truncate">Impostazioni</span>
          {updateAvailable && <UpdateDot />}
          {appVersion && <span className="ml-auto font-mono text-[11px] text-faint">v{appVersion}</span>}
        </button>
        <StatusLegend />
        {headroomEnabled && (
          <button
            type="button"
            onClick={openHeadroomDashboard}
            aria-label="Headroom"
            title="Dashboard di Headroom"
            className={`${ICON_BTN} h-[30px] w-[30px]`}
          >
            <Gauge />
          </button>
        )}
      </div>
    </div>
  );
}
