import { memo, useEffect } from "react";
import { useStore } from "../../hooks/useStore";
import { openIntake, openProjectManager } from "../../app/actions/tabs";
import { focusTerminal } from "../../app/actions/view";
import { storeBoard } from "../../app/boards";
import type { Workspace } from "../../lib/tauri";
import { boardsStore } from "../../stores/boards";
import { tabsStore } from "../../stores/tabs";
import { uiStore } from "../../stores/ui";
import TasksPage from "../tasks/TasksPage";

/** La sessione del worker esiste ancora? (serve a "Apri la sessione" di un task Fallito) */
const isTabOpen = (id: string): boolean => tabsStore.get(id) !== undefined;

/**
 * Sezione Task del workspace, in pagina sopra le sessioni (che restano montate sotto): Coda, Bacheca e Piano con
 * il dettaglio del task a destra.
 */
function TasksSection({ workspace }: { workspace: Workspace }) {
  const intent = useStore(uiStore, (s) => s.managerIntent);
  const board = useStore(boardsStore, (s) => s.boards[workspace.id]);
  const loadError = useStore(boardsStore, (s) => s.errors[workspace.id]);

  // La richiesta di apertura vale una volta: la pagina l'ha letta al montaggio (gli effect dei figli girano
  // prima), poi si azzera, così una riapertura senza richiesta non riseleziona un task vecchio o riapre
  // "Nuovo task".
  useEffect(() => {
    if (intent) uiStore.consumeIntent();
  }, [intent]);

  return (
    <TasksPage
      key={workspace.id}
      workspace={workspace}
      board={board ?? null}
      loadError={loadError ?? null}
      onBoard={storeBoard}
      onOpenSession={focusTerminal}
      onOpenIntake={() => openIntake(workspace.id)}
      onOpenProjectManager={() => openProjectManager(workspace.id)}
      intent={intent}
      isTabOpen={isTabOpen}
    />
  );
}

export default memo(TasksSection);
