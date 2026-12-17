import { useState } from "react";
import { Button } from "../ui/button";
import ProjectOverview from "../project/ProjectOverview";
import type { GoalFocus } from "../project/ProjectRoadmap";
import { workspaceUpdated } from "../../app/actions/workspaces";
import { useProjectOf } from "../../hooks/useProject";
import type { Task } from "../../lib/board";
import { planEnabled } from "../../lib/taskQueue";
import { api } from "../../lib/tauri";
import type { Workspace } from "../../lib/tauri";

interface Props {
  workspace: Workspace;
  tasks: Task[];
  now: number;
  focusGoal: GoalFocus | null;
  onGoalFocused: () => void;
  onSelectTask: (taskId: string) => void;
  onOpenProjectManager: () => void;
}

/**
 * Piano: traguardi, obiettivi e backlog sopra la coda (la vista Progetto di sempre). Spento, spiega cosa dà e
 * lo accende con un clic.
 */
export default function PlanView({
  workspace,
  tasks,
  now,
  focusGoal,
  onGoalFocused,
  onSelectTask,
  onOpenProjectManager,
}: Props) {
  const { view, error } = useProjectOf(workspace.id);
  const [saving, setSaving] = useState(false);
  const [enableError, setEnableError] = useState<string | null>(null);

  async function enablePlan() {
    setEnableError(null);
    setSaving(true);
    try {
      workspaceUpdated(await api.setProjectEnabled(workspace.id, true));
    } catch (e) {
      setEnableError(String(e));
    } finally {
      setSaving(false);
    }
  }

  if (!planEnabled(workspace)) {
    return (
      <div className="flex h-full items-center justify-center p-6">
        <div className="flex max-w-md flex-col items-center gap-3 text-center">
          <h2 className="text-base font-semibold">Il Piano è spento per {workspace.name}</h2>
          <p className="text-[13px] leading-relaxed text-text-secondary">
            Traguardi, obiettivi e backlog sopra la coda dei task. Si costruiscono insieme al Project Manager, con
            proposte che approvi tu. Non cambia come lavorano la coda e i worker.
          </p>
          <Button
            type="button"
            size="sm"
            disabled={saving}
            onClick={() => void enablePlan()}
            className="h-8 text-[13px] font-semibold"
          >
            {saving ? "Attivazione…" : "Attiva il Piano"}
          </Button>
          {enableError && (
            <p role="alert" className="break-words text-xs text-destructive">
              {enableError}
            </p>
          )}
        </div>
      </div>
    );
  }

  return (
    <ProjectOverview
      workspaceId={workspace.id}
      view={view}
      error={error}
      tasks={tasks}
      now={now}
      focusGoal={focusGoal}
      onGoalFocused={onGoalFocused}
      onSelectTask={onSelectTask}
      onOpenProjectManager={onOpenProjectManager}
    />
  );
}
