import { ChevronRight } from "lucide-react";
import E2eResult from "./E2eResult";
import OpenE2eReportButton from "./OpenE2eReportButton";
import { E2E_SECTION_TITLE, E2E_WAITING_TEXT, taskE2eRun } from "../../lib/e2e";
import type { Task } from "../../lib/board";

/**
 * "Verifiche": esito degli E2E verificati dall'app (ultima esecuzione del task, o quella del report) con
 * "Apri report". Aperta di default se il task richiede gli E2E, altrimenti a scomparsa; senza E2E richiesti e
 * senza esecuzioni non c'è.
 */
export default function DetailE2e({ workspaceId, task }: { workspaceId: string; task: Task }) {
  const run = taskE2eRun(task);
  const required = task.e2e === true;
  if (!run && !required) return null;
  return (
    <section className="min-w-0">
      <details open={required} className="group flex flex-col gap-1.5">
        <summary className="flex cursor-pointer select-none list-none items-center gap-1 rounded text-[11px] font-medium uppercase tracking-[0.08em] text-muted-foreground hover:text-foreground focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring [&::-webkit-details-marker]:hidden">
          <ChevronRight className="h-3 w-3 transition-transform group-open:rotate-90" aria-hidden="true" />
          {E2E_SECTION_TITLE}
        </summary>
        <div className="mt-1.5 flex min-w-0 flex-col gap-2 rounded-lg border bg-surface p-3">
          {run ? <E2eResult run={run} /> : <p className="text-xs text-muted-foreground">{E2E_WAITING_TEXT}</p>}
          <OpenE2eReportButton workspaceId={workspaceId} taskId={task.id} disabled={!run || run.status === "running"} />
        </div>
      </details>
    </section>
  );
}
