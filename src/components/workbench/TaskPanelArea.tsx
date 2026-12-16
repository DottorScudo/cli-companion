import { memo } from "react";
import { useStore } from "../../hooks/useStore";
import { useOverlayShown, useViewWorkspaceId } from "../../hooks/useView";
import { openIntake } from "../../app/actions/tabs";
import { focusTerminal, openManager } from "../../app/actions/view";
import { storeBoard } from "../../app/boards";
import { boardsStore } from "../../stores/boards";
import { visibleWorkspaces, workspacesStore } from "../../stores/workspaces";
import TaskPanel from "../tasks/TaskPanel";
import { useTaskPanelCollapsed } from "../tasks/useTaskPanelCollapsed";
import { useInertRef } from "./useInertRef";

/**
 * Pannello Task (a sinistra della griglia) del workspace mostrato; si toglie nella fase 3. Il contenitore
 * resta sempre al suo posto, prima dell'area dei pannelli: cambiare pannello non tocca i terminali.
 */
function TaskPanelArea() {
  const viewId = useViewWorkspaceId();
  const visible = useStore(workspacesStore, visibleWorkspaces);
  const boards = useStore(boardsStore);
  const overlayShown = useOverlayShown();
  const inertRef = useInertRef(overlayShown);
  const taskPanel = useTaskPanelCollapsed();

  // Workspace del pannello Task: quello mostrato (anche senza terminali).
  const panelWorkspace = visible.find((w) => w.id === viewId);

  return (
    // Il pannello è una scheda arrotondata nello sfondo dell'area terminali:
    // stesso margine esterno dei pannelli (6px), e 8px di distanza dalla
    // griglia (2px qui + 6px di margine della griglia).
    <div
      className={`flex flex-shrink-0 ${panelWorkspace ? "bg-pane-area py-[6px] pl-[6px] pr-[2px]" : ""}`}
      aria-hidden={overlayShown || undefined}
      // Coperto da un'altra vista: non raggiungibile con Tab (solo attributo).
      ref={inertRef}
    >
      {panelWorkspace && (
        <TaskPanel
          key={panelWorkspace.id}
          workspace={panelWorkspace}
          board={boards.boards[panelWorkspace.id] ?? null}
          loadError={boards.errors[panelWorkspace.id] ?? null}
          collapsed={taskPanel.isCollapsed(panelWorkspace.id)}
          onToggleCollapsed={() => taskPanel.toggle(panelWorkspace.id)}
          onBoard={storeBoard}
          onOpenManager={(taskId) => openManager(panelWorkspace.id, taskId ? { taskId } : undefined)}
          onOpenIntake={() => openIntake(panelWorkspace.id)}
          onNewTask={() => openManager(panelWorkspace.id, { newTask: true })}
          onFocusTab={focusTerminal}
        />
      )}
    </div>
  );
}

export default memo(TaskPanelArea);
