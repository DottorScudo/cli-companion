import { useCallback, useEffect, useState } from "react";
import { useStore, useStores } from "../hooks/useStore";
import { useActiveWorld, useWorldRailShown } from "../hooks/useView";
import {
  titleTabDragEnd,
  titleTabDragLeave,
  titleTabDragOver,
  titleTabDragStart,
  titleTabDrop,
  titleTabShift,
} from "../app/actions/titleTabs";
import { selectGlobal, selectWorkspace } from "../app/actions/view";
import type { ShiftStep } from "../lib/layout";
import { tabShiftAnnouncement } from "../lib/titleTabKeys";
import { layoutStore, shownLayout } from "../stores/layout";
import { sameTitleTabs, titleBarTabs } from "../stores/selectors";
import { runtimeStore } from "../stores/tabRuntime";
import { tabsStore } from "../stores/tabs";
import { titleTabDragStore } from "../stores/titleTabDrag";
import { workspacesStore } from "../stores/workspaces";
import TitleBar from "./TitleBar";

const TITLE_STORES = [layoutStore, tabsStore, runtimeStore, workspacesStore] as const;

const TAB_DRAG_HANDLERS = {
  onStart: titleTabDragStart,
  onOver: titleTabDragOver,
  onLeave: titleTabDragLeave,
  onDrop: titleTabDrop,
  onEnd: titleTabDragEnd,
};

const computeTitleTabs = () =>
  titleBarTabs(
    layoutStore.getState().layout,
    tabsStore.getState(),
    runtimeStore.getState(),
    workspacesStore.getState().list,
  );

/**
 * Barra del titolo: tab della vista globale (se ha tab) e di ogni gruppo, o
 * il percorso nel mondo Agents HUB. Il tab attivo è quello del layout mostrato
 * (con un workspace senza terminali a fuoco, nessuno). I tab si ricalcolano a ogni modifica di layout, tab o stato, ma la barra si
 * ridisegna solo se cambia qualcosa di visibile (un titolo OSC non basta).
 */
export default function AppTitleBar() {
  const { globalTab, groups } = useStores(TITLE_STORES, computeTitleTabs, sameTitleTabs);
  const globalActive = useStore(layoutStore, (s) => shownLayout(s).activeView === "global");
  const activeWorkspaceId = useStore(layoutStore, (s) => shownLayout(s).activeWorkspaceId);

  const tabDrag = useStore(titleTabDragStore);
  useEffect(() => titleTabDragStore.retain(groups.map((g) => g.id)), [groups]);

  const [shiftAnnouncement, setShiftAnnouncement] = useState("");
  const shiftGroupTab = useCallback(
    (id: string, step: ShiftStep) => {
      const position = titleTabShift(id, step);
      const name = groups.find((g) => g.id === id)?.name;
      if (position !== null && name !== undefined) {
        setShiftAnnouncement(tabShiftAnnouncement(name, position, groups.length));
      }
    },
    [groups],
  );

  const world = useActiveWorld();
  const railShown = useWorldRailShown();

  return (
    <TitleBar
      world={world}
      railShown={railShown}
      globalTab={globalTab}
      globalActive={globalActive}
      groups={groups}
      activeWorkspaceId={activeWorkspaceId}
      onSelectGlobal={selectGlobal}
      onSelectGroup={selectWorkspace}
      tabDrag={tabDrag}
      tabDragHandlers={TAB_DRAG_HANDLERS}
      onShiftGroup={shiftGroupTab}
      shiftAnnouncement={shiftAnnouncement}
    />
  );
}
