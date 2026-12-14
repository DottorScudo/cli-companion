import ProjectSection from "./ProjectSection";
import { formatRelative } from "../../lib/board";
import { EVENT_LABELS, authorLabel, authorTaskId, recentHistory } from "../../lib/project";
import type { ProjectView } from "../../lib/project";

interface Props {
  view: Pick<ProjectView, "history">;
  now: number;
  taskExists: (taskId: string) => boolean;
  onSelectTask: (taskId: string) => void;
}

/** Storia: gli eventi recenti, dal più recente (fa da changelog del progetto). */
export default function ProjectHistory({ view, now, taskExists, onSelectTask }: Props) {
  const events = recentHistory(view);
  return (
    <ProjectSection title="Storia" count={events.length}>
      {events.length === 0 ? (
        <p className="text-xs text-muted-foreground">Ancora nessun evento.</p>
      ) : (
        <ol className="flex flex-col">
          {events.map((event, i) => {
            const taskId = authorTaskId(event.author);
            return (
              <li
                key={`${event.at}-${i}`}
                className="flex min-w-0 flex-col gap-0.5 border-b border-border/60 py-1.5 last:border-b-0"
              >
                <div className="flex min-w-0 items-baseline gap-2">
                  <span className="min-w-0 flex-1 break-words text-xs font-medium">{EVENT_LABELS[event.kind]}</span>
                  <time
                    className="flex-shrink-0 text-[11px] text-muted-foreground"
                    dateTime={new Date(event.at).toISOString()}
                  >
                    {formatRelative(event.at, now)}
                  </time>
                </div>
                {event.text && <p className="break-words text-[11px] text-text-secondary">{event.text}</p>}
                <p className="text-[11px] text-muted-foreground">
                  {taskId !== null && taskExists(taskId) ? (
                    <button
                      type="button"
                      onClick={() => onSelectTask(taskId)}
                      title={`Apri il task ${taskId}`}
                      className="rounded text-primary hover:underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                    >
                      {authorLabel(event.author)}
                    </button>
                  ) : (
                    authorLabel(event.author)
                  )}
                </p>
              </li>
            );
          })}
        </ol>
      )}
    </ProjectSection>
  );
}
