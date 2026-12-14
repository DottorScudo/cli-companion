import { useMemo, useState } from "react";
import { Plus } from "lucide-react";
import BacklogAddForm from "./BacklogAddForm";
import BacklogRow from "./BacklogRow";
import ProjectSection from "./ProjectSection";
import { BACKLOG_KINDS, backlogSections, countLabel } from "../../lib/project";
import type { BacklogFilter, BacklogItem, ProjectView } from "../../lib/project";
import { cn } from "../../lib/utils";

const FILTERS: readonly { id: BacklogFilter; label: string }[] = [{ id: "all", label: "Tutti" }, ...BACKLOG_KINDS];

interface Props {
  workspaceId: string;
  view: Pick<ProjectView, "backlog">;
  now: number;
  taskExists: (taskId: string) => boolean;
  onSelectTask: (taskId: string) => void;
}

/**
 * Backlog: l'inbox da smistare in alto (con il conteggio), poi gli elementi accolti; filtro per tipo, "Aggiungi" e
 * "Chiudi". Gli elementi chiusi non compaiono.
 */
export default function ProjectBacklog({ workspaceId, view, now, taskExists, onSelectTask }: Props) {
  const [filter, setFilter] = useState<BacklogFilter>("all");
  const [adding, setAdding] = useState(false);
  const sections = useMemo(() => backlogSections(view, filter), [view, filter]);

  const renderRows = (items: BacklogItem[]) => (
    <ul className="flex flex-col gap-1.5">
      {items.map((item) => (
        <BacklogRow
          key={item.id}
          workspaceId={workspaceId}
          item={item}
          now={now}
          taskExists={taskExists}
          onSelectTask={onSelectTask}
        />
      ))}
    </ul>
  );

  return (
    <ProjectSection
      title="Backlog"
      count={sections.inboxTotal + sections.acceptedTotal}
      action={
        !adding && (
          <button
            type="button"
            onClick={() => setAdding(true)}
            className="flex h-7 items-center gap-1 rounded-md border border-border-strong px-2 text-xs text-text-secondary transition-colors hover:bg-surface-2 hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
          >
            <Plus className="h-3 w-3" aria-hidden="true" /> Aggiungi
          </button>
        )
      }
    >
      {adding && <BacklogAddForm workspaceId={workspaceId} onDone={() => setAdding(false)} />}

      <div role="group" aria-label="Filtra per tipo" className="flex flex-wrap gap-1">
        {FILTERS.map((f) => (
          <button
            key={f.id}
            type="button"
            aria-pressed={filter === f.id}
            onClick={() => setFilter(f.id)}
            className={cn(
              "h-6 rounded-md border px-2 text-[11px] transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring",
              filter === f.id
                ? "border-primary/50 bg-primary/10 font-medium text-primary"
                : "border-border text-text-secondary hover:bg-surface-2",
            )}
          >
            {f.label}
          </button>
        ))}
      </div>

      <div className="flex flex-col gap-1.5">
        <h3 className="flex items-center gap-2 text-[11px] font-medium text-muted-foreground">
          Inbox da smistare
          <span className="font-mono">{countLabel(sections.inbox.length, sections.inboxTotal)}</span>
        </h3>
        {sections.inbox.length === 0 ? (
          <p className="text-xs text-muted-foreground">
            {sections.inboxTotal === 0 ? "Niente da smistare." : "Nessun elemento di questo tipo."}
          </p>
        ) : (
          renderRows(sections.inbox)
        )}
      </div>

      <div className="flex flex-col gap-1.5">
        <h3 className="flex items-center gap-2 text-[11px] font-medium text-muted-foreground">
          Backlog accolto
          <span className="font-mono">{countLabel(sections.accepted.length, sections.acceptedTotal)}</span>
        </h3>
        {sections.accepted.length === 0 ? (
          <p className="text-xs text-muted-foreground">
            {sections.acceptedTotal === 0 ? "Nessun elemento accolto." : "Nessun elemento di questo tipo."}
          </p>
        ) : (
          renderRows(sections.accepted)
        )}
      </div>
    </ProjectSection>
  );
}
