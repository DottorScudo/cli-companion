import { useMemo } from "react";
import { Loader2 } from "lucide-react";
import ProjectBacklog from "./ProjectBacklog";
import ProjectDecisions from "./ProjectDecisions";
import ProjectEmpty from "./ProjectEmpty";
import ProjectHistory from "./ProjectHistory";
import ProjectProposalCard from "./ProjectProposalCard";
import ProjectRoadmap from "./ProjectRoadmap";
import type { GoalFocus } from "./ProjectRoadmap";
import { loadProject } from "../../app/project";
import { buildRoadmap, isProjectEmpty, localDate } from "../../lib/project";
import type { LinkedTask, ProjectView } from "../../lib/project";

const NO_TASKS: readonly LinkedTask[] = [];

/** Griglia delle sezioni: tante colonne quante ne stanno, ciascuna larga almeno 26rem. */
const SECTIONS_GRID = "grid grid-cols-[repeat(auto-fit,minmax(min(100%,26rem),1fr))] items-start gap-4";

interface Props {
  workspaceId: string;
  /** Il progetto; null finché `project_get` non ha risposto. */
  view: ProjectView | null;
  /** Errore del caricamento iniziale. */
  error: string | null;
  /** I task della board: servono all'avanzamento degli obiettivi e ai rimandi ai task. */
  tasks: readonly LinkedTask[] | null;
  now: number;
  focusGoal: GoalFocus | null;
  onGoalFocused: () => void;
  onSelectTask: (taskId: string) => void;
  onOpenProjectManager: () => void;
}

/**
 * Vista Progetto del Tasks Manager: le proposte da approvare, la roadmap, il backlog con l'inbox, le decisioni e la
 * storia. Gestisce caricamento, errore e stato vuoto. Non modifica roadmap, milestone, obiettivi o decisioni:
 * quello passa dal Project Manager e dalle proposte.
 */
export default function ProjectOverview({
  workspaceId,
  view,
  error,
  tasks,
  now,
  focusGoal,
  onGoalFocused,
  onSelectTask,
  onOpenProjectManager,
}: Props) {
  const linked = tasks ?? NO_TASKS;
  const today = localDate(now);
  const roadmap = useMemo(() => (view ? buildRoadmap(view, linked, today) : null), [view, linked, today]);
  const taskIds = useMemo(() => new Set(linked.map((t) => t.id)), [linked]);
  const taskExists = useMemo(() => (id: string) => taskIds.has(id), [taskIds]);

  if (!view || !roadmap) {
    return (
      <div className="flex h-full flex-col items-center justify-center gap-2 p-6">
        {error ? (
          <>
            <p role="alert" className="max-w-md break-words text-center text-[13px] text-destructive">
              Progetto non disponibile: {error}
            </p>
            <button
              type="button"
              onClick={() => loadProject(workspaceId)}
              className="h-8 rounded-md border border-border-strong px-3 text-[13px] text-text-secondary transition-colors hover:bg-surface-2 hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
            >
              Riprova
            </button>
          </>
        ) : (
          <p role="status" className="flex items-center gap-2 text-[13px] text-muted-foreground">
            <Loader2 className="h-3.5 w-3.5 animate-spin motion-reduce:animate-none" aria-hidden="true" />
            Caricamento…
          </p>
        )}
      </div>
    );
  }

  if (isProjectEmpty(view)) return <ProjectEmpty onOpenProjectManager={onOpenProjectManager} />;

  return (
    <div className="h-full overflow-y-auto">
      <div className="mx-auto flex max-w-[1500px] flex-col gap-4 p-4">
        {view.proposals.length > 0 && (
          <section aria-label="Proposte del progetto" className="flex flex-col gap-2">
            <h2 className="text-[11px] font-medium uppercase tracking-[0.08em] text-muted-foreground">
              Proposte del progetto <span className="font-mono">{view.proposals.length}</span>
            </h2>
            <div className={SECTIONS_GRID}>
              {view.proposals.map((p) => (
                <ProjectProposalCard key={p.id} workspaceId={workspaceId} proposal={p} />
              ))}
            </div>
          </section>
        )}
        <div className={SECTIONS_GRID}>
          <ProjectRoadmap roadmap={roadmap} focus={focusGoal} onFocused={onGoalFocused} />
          <ProjectBacklog
            workspaceId={workspaceId}
            view={view}
            now={now}
            taskExists={taskExists}
            onSelectTask={onSelectTask}
          />
          <ProjectDecisions view={view} />
          <ProjectHistory view={view} now={now} taskExists={taskExists} onSelectTask={onSelectTask} />
        </div>
      </div>
    </div>
  );
}
