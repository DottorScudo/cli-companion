import { memo, useEffect, useLayoutEffect, useRef, useState } from "react";
import { appWindow } from "../lib/appWindow";
import type { AppWindow } from "../lib/appWindow";
import { report } from "../lib/errors";
import { startSubscription } from "../lib/subscription";
import { Star } from "lucide-react";
import Logo from "./Logo";
import HubTitlePath from "./HubTitlePath";
import StatusIcon from "./StatusIcon";
import WorkspaceFavicon from "./WorkspaceFavicon";
import { titleTabDragProps } from "../lib/titleTabDragProps";
import type { TitleTabDragHandlers } from "../lib/titleTabDragProps";
import { TAB_SHIFT_HINT, titleTabKeyProps } from "../lib/titleTabKeys";
import type { ShiftStep } from "../lib/layout";
import type { TitleTab } from "../stores/selectors";
import type { TitleTabDragState } from "../stores/titleTabDrag";
import type { World } from "../stores/ui";
import { cn } from "../lib/utils";
import type { DropPosition } from "../lib/workspaceOrder";

interface Props {
  world: World;
  /** C'è la barra dei mondi (64px): il riquadro del logo si allarga per restare allineato alla colonna sotto. */
  railShown: boolean;
  /** Vista globale: presente solo con almeno un tab fissato. */
  globalTab: TitleTab | null;
  globalActive: boolean;
  groups: TitleTab[];
  activeWorkspaceId: string | null;
  onSelectGlobal: () => void;
  onSelectGroup: (id: string) => void;
  /** Trascinamento in corso delle tab dei progetti (la vista globale resta fissa). */
  tabDrag: TitleTabDragState;
  tabDragHandlers: TitleTabDragHandlers;
  /** Sposta da tastiera la tab di un progetto. */
  onShiftGroup: (id: string, step: ShiftStep) => void;
  /** Ultimo spostamento da tastiera, letto dallo screen reader. */
  shiftAnnouncement: string;
}

/** Esegue un'azione sulla finestra; fuori da Tauri (anteprima nel browser) non fa nulla. */
function withWindow(fn: (w: AppWindow) => Promise<unknown>) {
  const win = appWindow();
  if (win) void fn(win).catch((e) => report("azione sulla finestra", e));
}

const CTRL =
  "flex w-[46px] items-center justify-center text-muted-foreground transition-colors hover:bg-surface-2 hover:text-foreground";

function Tab({
  tab,
  active,
  global,
  onClick,
  dragProps,
  keyProps,
  position,
  dragging,
  drop,
}: {
  tab: TitleTab;
  active: boolean;
  global?: boolean;
  onClick: () => void;
  /** Assente sulla tab che non si riordina (vista globale). */
  dragProps?: ReturnType<typeof titleTabDragProps>;
  keyProps?: ReturnType<typeof titleTabKeyProps>;
  /** Indice tra le tab dei progetti: cambia quando la tab viene spostata. */
  position?: number;
  dragging?: boolean;
  /** Lato su cui disegnare la barra di rilascio. */
  drop?: DropPosition | null;
}) {
  const attention = tab.status?.icon === "alert";
  const ref = useRef<HTMLButtonElement>(null);

  // Una tab spostata da tastiera tiene il focus: resta anche in vista se la barra scorre.
  useLayoutEffect(() => {
    if (ref.current === document.activeElement) ref.current?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [position]);

  return (
    <button
      ref={ref}
      type="button"
      {...dragProps}
      {...keyProps}
      onClick={onClick}
      title={global ? "Vista globale: terminali fissati di tutti i workspace" : `${tab.name} (${TAB_SHIFT_HINT})`}
      aria-label={global ? `Vista globale: ${tab.count} terminali` : `${tab.name}: ${tab.count} terminali`}
      aria-current={active ? "page" : undefined}
      className={cn(
        "relative z-10 flex h-9 flex-shrink-0 cursor-pointer select-none items-center gap-2 rounded-t-lg border border-b-0 px-3 text-[13px] transition-colors",
        active
          ? "border-border bg-pane-area text-foreground"
          : "border-transparent text-muted-foreground hover:text-foreground",
        attention && !active && "bg-status-attention/10 text-foreground",
        dragging && "opacity-50",
      )}
    >
      {drop && (
        <span
          aria-hidden="true"
          className={cn(
            "pointer-events-none absolute bottom-1 top-1 w-0.5 rounded bg-primary",
            drop === "before" ? "-left-[2px]" : "-right-[2px]",
          )}
        />
      )}
      {global ? (
        <Star className="h-3.5 w-3.5" aria-hidden="true" />
      ) : (
        <>
          {active && <span className="h-1.5 w-1.5 rounded-full bg-primary" aria-hidden="true" />}
          <WorkspaceFavicon workspaceId={tab.id} name={tab.name} />
        </>
      )}
      <span className={cn("whitespace-nowrap", active && "font-medium")}>{global ? "Globale" : tab.name}</span>
      <span className={cn("font-mono text-[11px]", active ? "text-muted-foreground" : "text-faint")}>{tab.count}</span>
      {tab.status && <StatusIcon status={tab.status} />}
    </button>
  );
}

/**
 * Barra del titolo personalizzata (la finestra non ha decorazioni native):
 * logo, tab dei gruppi di terminali (nel mondo Agents HUB, il percorso del
 * canale) e pulsanti della finestra. Le zone libere sono `data-tauri-drag-region` (trascinamento + doppio clic = massimizza);
 * i controlli interattivi no.
 */
function TitleBar({
  world,
  railShown,
  globalTab,
  globalActive,
  groups,
  activeWorkspaceId,
  onSelectGlobal,
  onSelectGroup,
  tabDrag,
  tabDragHandlers,
  onShiftGroup,
  shiftAnnouncement,
}: Props) {
  const [maximized, setMaximized] = useState(false);

  // Segue lo stato di massimizzazione per scambiare l'icona.
  useEffect(() => {
    const win = appWindow();
    if (!win) return;
    let cancelled = false;
    const sync = () => {
      void win
        .isMaximized()
        .then((m) => {
          if (!cancelled) setMaximized(m);
        })
        .catch((e) => report("lettura dello stato della finestra", e));
    };
    sync();
    const stop = startSubscription(
      () => win.onResized(sync),
      (e) => report("ascolto del ridimensionamento della finestra", e),
    );
    return () => {
      cancelled = true;
      stop();
    };
  }, []);

  return (
    <div data-tauri-drag-region className="relative flex h-11 flex-shrink-0 select-none items-stretch bg-base">
      {/* Linea di base: i tab attivi la coprono per fondersi col contenuto. */}
      <div className="pointer-events-none absolute inset-x-0 bottom-0 h-px bg-border" />

      <div
        data-tauri-drag-region
        className={cn("flex flex-shrink-0 items-center gap-2.5 border-r px-4", railShown ? "w-[324px]" : "w-[260px]")}
      >
        <Logo size={20} className="pointer-events-none" />
        <span className="pointer-events-none text-[13px] font-semibold tracking-tight">cli-companion</span>
      </div>

      {world === "hub" ? (
        <div data-tauri-drag-region className="flex min-w-0 flex-1 items-center px-4">
          <HubTitlePath />
        </div>
      ) : (
        <div
          data-tauri-drag-region
          onWheel={(e) => {
            e.currentTarget.scrollLeft += e.deltaY;
          }}
          className="flex min-w-0 flex-1 items-end gap-0.5 overflow-x-auto px-2 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
        >
          {globalTab && <Tab tab={globalTab} global active={globalActive} onClick={onSelectGlobal} />}
          {groups.map((g, index) => (
            <Tab
              key={g.id}
              tab={g}
              active={!globalActive && g.id === activeWorkspaceId}
              onClick={() => onSelectGroup(g.id)}
              dragProps={titleTabDragProps(g.id, tabDragHandlers)}
              keyProps={titleTabKeyProps(g.id, onShiftGroup)}
              position={index}
              dragging={tabDrag.dragId === g.id}
              drop={tabDrag.dropTarget?.id === g.id ? tabDrag.dropTarget.pos : null}
            />
          ))}
          {/* Resto della barra: area di trascinamento anche con molti tab. */}
          <div data-tauri-drag-region className="h-full min-w-4 flex-1" />
        </div>
      )}

      {/* Sempre montata: uno screen reader annuncia solo le modifiche di una regione già presente. */}
      <span role="status" aria-live="polite" className="sr-only">
        {shiftAnnouncement}
      </span>

      <div className="flex items-stretch">
        <button
          type="button"
          aria-label="Riduci a icona"
          title="Riduci a icona"
          onClick={() => withWindow((w) => w.minimize())}
          className={CTRL}
        >
          <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
            <path d="M1 6h10" stroke="currentColor" strokeWidth="1" />
          </svg>
        </button>
        <button
          type="button"
          aria-label={maximized ? "Ripristina" : "Ingrandisci"}
          title={maximized ? "Ripristina" : "Ingrandisci"}
          onClick={() => withWindow((w) => w.toggleMaximize())}
          className={CTRL}
        >
          {maximized ? (
            <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
              <rect x="1.5" y="3.5" width="7" height="7" fill="none" stroke="currentColor" strokeWidth="1" />
              <path d="M3.5 3.5v-2h7v7h-2" fill="none" stroke="currentColor" strokeWidth="1" />
            </svg>
          ) : (
            <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
              <rect x="1.5" y="1.5" width="9" height="9" fill="none" stroke="currentColor" strokeWidth="1" />
            </svg>
          )}
        </button>
        {/* close() passa dal flusso onCloseRequested di App (salvataggio
            sessione e scrollback), mai destroy() diretto. */}
        <button
          type="button"
          aria-label="Chiudi"
          title="Chiudi"
          onClick={() => withWindow((w) => w.close())}
          className="flex w-[46px] items-center justify-center text-muted-foreground transition-colors hover:bg-[#e81123] hover:text-white"
        >
          <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
            <path d="M1.5 1.5l9 9M10.5 1.5l-9 9" stroke="currentColor" strokeWidth="1" />
          </svg>
        </button>
      </div>
    </div>
  );
}

/** Memoizzata: le prop sono stabili, si ridisegna solo se cambia un tab o la selezione. */
export default memo(TitleBar);
