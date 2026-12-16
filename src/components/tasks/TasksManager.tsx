import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import DependencyGraph from "./DependencyGraph";
import KanbanView from "./KanbanView";
import ListView from "./ListView";
import ManagerHeader from "./ManagerHeader";
import NewTaskDialog from "./NewTaskDialog";
import TaskDetail from "./TaskDetail";
import { useCommand } from "./useDetailCommand";
import { useManagerSelection } from "./useManagerSelection";
import { useManagerNow } from "./useManagerNow";
import { useManagerPrefs } from "./useManagerPrefs";
import { useWorkspaceRepos } from "./useWorkspaceRepos";
import InboxSummaryLink from "../inbox/InboxSummaryLink";
import { GoalLinksContext } from "../project/goalLinks";
import ProjectOverview from "../project/ProjectOverview";
import type { GoalFocus } from "../project/ProjectRoadmap";
import { useProjectOf } from "../../hooks/useProject";
import { useTaskAgents } from "../../hooks/useTaskAgents";
import { clampToBounds, deliveryLabel, pendingProposals } from "../../lib/board";
import type { BoardView, Task } from "../../lib/board";
import { repoOptions } from "../../lib/taskForm";
import { goalTitle } from "../../lib/project";
import { availableViews, effectiveView, isTypingTarget } from "../../lib/taskViews";
import type { ManagerView } from "../../lib/taskViews";
import { api } from "../../lib/tauri";
import type { Workspace } from "../../lib/tauri";

/**
 * Richiesta di apertura che arriva da fuori (pannello Task): `nonce` cambia a
 * ogni richiesta, così il manager reagisce anche se è già aperto. App la
 * azzera quando il manager si apre dalla sidebar / Ctrl+Maiusc+B.
 * Il manager la applica in un effect su `intent.nonce` (all'apertura la legge
 * anche come stato iniziale).
 */
export interface TasksManagerIntent {
  nonce: number;
  /** Seleziona il task e apre il dettaglio. */
  taskId?: string;
  /** Apre il dialog "Nuovo task". */
  newTask?: boolean;
}

/**
 * Props del Tasks Manager (ex Board): è la sezione Task del workspace, in pagina
 * sopra le sessioni (i TerminalView restano montati sotto). Montato solo mentre è aperto, con `key = workspace.id`:
 * lo stato locale (vista, ricerca) nasce a ogni apertura; i filtri della Lista
 * vanno ricordati per workspace in localStorage (con try/catch).
 */
export interface TasksManagerProps {
  workspace: Workspace;
  /** Coda corrente; null finché `board_get` non ha risposto. */
  board: BoardView | null;
  /** Errore del caricamento iniziale (`board_get` fallito). */
  loadError: string | null;
  /** Aggiorna la board in App con la risposta di un comando. */
  onBoard: (board: BoardView) => void;
  /** Torna ai terminali e mette a fuoco il tab del worker. */
  onOpenTerminal: (tabId: string) => void;
  /** Apre un nuovo tab Task Intake nel workspace. */
  onOpenIntake: () => void;
  /** Apre un nuovo tab Project Manager nel workspace (stato vuoto della vista Progetto). */
  onOpenProjectManager: () => void;
  intent?: TasksManagerIntent | null;
  /**
   * Il tab del worker esiste ancora? Serve a "Apri terminale" di un task
   * Fallito; assente = si assume di sì.
   */
  isTabOpen?: (tabId: string) => boolean;
}

/**
 * Tasks Manager: barra, viste Kanban | Lista | Dipendenze (più Progetto, se il
 * Progetto è acceso nel workspace), riassunto delle proposte (si decidono in
 * "In attesa di te"), dettaglio agganciato a destra e dialog "Nuovo task".
 */
export default function TasksManager({
  workspace,
  board,
  loadError,
  onBoard,
  onOpenTerminal,
  onOpenIntake,
  onOpenProjectManager,
  intent = null,
  isTabOpen,
}: TasksManagerProps) {
  const { prefs, setView, setList } = useManagerPrefs(workspace.id);
  const [query, setQuery] = useState("");
  const [newTaskOpen, setNewTaskOpen] = useState(intent?.newTask === true);
  const now = useManagerNow();
  const detected = useWorkspaceRepos(workspace.id);
  const searchRef = useRef<HTMLInputElement>(null);
  const header = useCommand(onBoard);
  const agents = useTaskAgents(workspace);
  const projectEnabled = workspace.project_enabled === true;
  const { view: project, error: projectError } = useProjectOf(workspace.id);
  const currentView = effectiveView(prefs.view, projectEnabled);
  const [focusGoal, setFocusGoal] = useState<GoalFocus | null>(null);

  const repoChoices = useMemo(() => repoOptions(board?.tasks ?? [], detected), [board?.tasks, detected]);
  const multiRepo = repoChoices.length > 1;
  const { taskId: selectedId, selectTask, clear } = useManagerSelection(board, intent, intent?.nonce);
  const selected = board?.tasks.find((t) => t.id === selectedId) ?? null;

  // Richieste da fuori (pannello Task) anche a manager già aperto.
  useEffect(() => {
    if (!intent) return;
    if (intent.newTask) setNewTaskOpen(true);
  }, [intent?.nonce]); // eslint-disable-line react-hooks/exhaustive-deps

  // `/` mette a fuoco la ricerca, se il fuoco non è in un campo di testo (né nel terminale).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "/" || e.ctrlKey || e.metaKey || e.altKey || e.defaultPrevented) return;
      if (isTypingTarget(e.target as HTMLElement | null) || newTaskOpen) return;
      e.preventDefault();
      searchRef.current?.focus();
      searchRef.current?.select();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [newTaskOpen]);

  const showAllDone = useCallback(() => {
    setList({ ...prefs.list, statuses: ["done"], repos: [] });
    setView("list");
    setQuery("");
  }, [prefs.list, setList, setView]);

  const onCreated = useCallback(
    (task: Task | null) => {
      if (task) selectTask(task.id);
    },
    [selectTask],
  );

  const changeView = (v: ManagerView) => setView(v);

  // I chip dei task portano alla vista Progetto, dove l'obiettivo si evidenzia. Senza Progetto acceso non c'è
  // contesto: nessun chip.
  const goalLinks = useMemo(
    () =>
      projectEnabled
        ? {
            titleOf: (id: string) => goalTitle(project, id),
            open: (id: string) => {
              setView("project");
              setFocusGoal((prev) => ({ id, nonce: (prev?.nonce ?? 0) + 1 }));
            },
          }
        : null,
    [projectEnabled, project, setView],
  );
  const clearFocusGoal = useCallback(() => setFocusGoal(null), []);

  return (
    <GoalLinksContext.Provider value={goalLinks}>
      <div className="flex h-full w-full min-w-0 flex-col bg-pane-area text-foreground">
        <ManagerHeader
          workspaceName={workspace.name}
          delivery={board ? deliveryLabel(board.delivery.mode) : null}
          board={board}
          views={availableViews(projectEnabled)}
          view={currentView}
          onView={changeView}
          projectProposals={projectEnabled ? (project?.proposals.length ?? 0) : 0}
          query={query}
          onQuery={setQuery}
          searchRef={searchRef}
          busy={header.busy}
          onMaxParallel={(n) =>
            board &&
            void header.run(() =>
              api.boardSet(workspace.id, { maxParallel: clampToBounds(n, board.limits.max_parallel) }),
            )
          }
          onTogglePause={() => board && void header.run(() => api.boardSet(workspace.id, { paused: !board.paused }))}
          onNewTask={() => setNewTaskOpen(true)}
          onOpenIntake={onOpenIntake}
        />

        {(loadError || header.error) && (
          <p role="alert" className="flex-shrink-0 border-b px-4 py-1.5 text-xs text-destructive">
            {header.error ?? loadError}
          </p>
        )}
        {board?.schedule_blocked && (
          <p className="flex-shrink-0 border-b px-4 py-1.5 text-xs text-status-running">
            Fuori fascia oraria: nessun nuovo task parte finché la fascia non riapre.
          </p>
        )}
        {board?.paused && (
          <p className="flex-shrink-0 border-b px-4 py-1.5 text-xs text-muted-foreground">
            Coda in pausa: i task in corso finiscono, nessun nuovo task parte.
          </p>
        )}
        {board && pendingProposals(board) > 0 && (
          <div className="flex flex-shrink-0 border-b px-4 py-2">
            <InboxSummaryLink
              workspaceId={workspace.id}
              count={pendingProposals(board)}
              text={(n) => (n === 1 ? "1 proposta da decidere" : `${n} proposte da decidere`)}
            />
          </div>
        )}

        <div className="flex min-h-0 flex-1">
          <main className="min-h-0 min-w-0 flex-1 overflow-hidden">
            {!board ? (
              <div className="flex h-full items-center justify-center p-6">
                <p className="text-[13px] text-muted-foreground">
                  {loadError ? "Coda non disponibile." : "Caricamento…"}
                </p>
              </div>
            ) : currentView === "project" ? (
              <ProjectOverview
                workspaceId={workspace.id}
                view={project}
                error={projectError}
                tasks={board.tasks}
                now={now}
                focusGoal={focusGoal}
                onGoalFocused={clearFocusGoal}
                onSelectTask={selectTask}
                onOpenProjectManager={onOpenProjectManager}
              />
            ) : currentView === "kanban" ? (
              <KanbanView
                workspaceId={workspace.id}
                board={board}
                agents={agents}
                query={query}
                selectedId={selectedId}
                onSelect={selectTask}
                onBoard={onBoard}
                showRepo={multiRepo}
                now={now}
                onShowAllDone={showAllDone}
              />
            ) : currentView === "list" ? (
              <ListView
                board={board}
                agents={agents}
                query={query}
                onQuery={setQuery}
                prefs={prefs.list}
                onPrefs={setList}
                repoChoices={repoChoices}
                selectedId={selectedId}
                onSelect={selectTask}
                now={now}
                onNewTask={() => setNewTaskOpen(true)}
              />
            ) : (
              <DependencyGraph board={board} selectedId={selectedId} onSelect={selectTask} />
            )}
          </main>
          {board && selected && (
            <TaskDetail
              key={selected.id}
              workspaceId={workspace.id}
              task={selected}
              board={board}
              agents={agents}
              onBoard={onBoard}
              onClose={clear}
              onOpenTerminal={onOpenTerminal}
              onSelectTask={selectTask}
              repos={detected}
              repoConfigs={workspace.repos}
              isTabOpen={isTabOpen}
              now={now}
            />
          )}
        </div>

        <NewTaskDialog
          open={newTaskOpen}
          workspace={workspace}
          board={board}
          agents={agents}
          onBoard={onBoard}
          onClose={() => setNewTaskOpen(false)}
          onOpenIntake={onOpenIntake}
          repos={detected}
          onCreated={onCreated}
        />
      </div>
    </GoalLinksContext.Provider>
  );
}
