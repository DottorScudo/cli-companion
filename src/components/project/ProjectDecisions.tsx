import { useRef } from "react";
import ProjectSection from "./ProjectSection";
import { decisionRows, formatTargetDate, localDate } from "../../lib/project";
import type { DecisionRow, ProjectView } from "../../lib/project";
import { cn } from "../../lib/utils";

interface Props {
  view: Pick<ProjectView, "decisions">;
}

function DecisionLabeled({ label, text }: { label: string; text: string }) {
  if (text.trim() === "") return null;
  return (
    <div className="flex flex-col gap-0.5">
      <span className="text-[11px] font-medium text-muted-foreground">{label}</span>
      <p className="whitespace-pre-line break-words text-xs">{text}</p>
    </div>
  );
}

function DecisionCard({ row, onJump }: { row: DecisionRow; onJump: (id: string) => void }) {
  const { decision, superseded, replacement } = row;
  return (
    <li
      data-decision-id={decision.id}
      className={cn("flex min-w-0 flex-col gap-1.5 rounded-md border bg-base px-2.5 py-2", superseded && "opacity-60")}
    >
      <div className="flex min-w-0 items-baseline gap-2">
        <h3 className={cn("min-w-0 flex-1 break-words text-[13px] font-medium", superseded && "line-through")}>
          {decision.title}
        </h3>
        <time dateTime={localDate(decision.decided_at)} className="flex-shrink-0 text-[11px] text-muted-foreground">
          {formatTargetDate(localDate(decision.decided_at))}
        </time>
      </div>
      {decision.context && (
        <p className="line-clamp-2 break-words text-[11px] text-muted-foreground">{decision.context}</p>
      )}
      {superseded && (
        <p className="text-[11px]">
          Superata da{" "}
          {replacement ? (
            <button
              type="button"
              onClick={() => onJump(replacement.id)}
              className="rounded font-medium text-primary hover:underline focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
            >
              {replacement.title}
            </button>
          ) : (
            <span>{decision.superseded_by}</span>
          )}
        </p>
      )}
      <details className="group">
        <summary className="cursor-pointer rounded text-[11px] text-primary focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring">
          Decisione e alternative
        </summary>
        <div className="mt-1.5 flex flex-col gap-1.5">
          <DecisionLabeled label="Decisione" text={decision.decision} />
          <DecisionLabeled label="Alternative" text={decision.alternatives} />
        </div>
      </details>
    </li>
  );
}

/** Decisioni dalla più recente, con data e contesto; le superate sono attenuate e rimandano alla nuova. */
export default function ProjectDecisions({ view }: Props) {
  const rootRef = useRef<HTMLDivElement>(null);
  const rows = decisionRows(view);

  const jump = (id: string) => {
    const target = [...(rootRef.current?.querySelectorAll<HTMLElement>("[data-decision-id]") ?? [])].find(
      (el) => el.dataset.decisionId === id,
    );
    const reduceMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    target?.scrollIntoView({ block: "center", behavior: reduceMotion ? "auto" : "smooth" });
    target?.querySelector("details")?.setAttribute("open", "");
  };

  return (
    <ProjectSection title="Decisioni" count={rows.length}>
      <div ref={rootRef}>
        {rows.length === 0 ? (
          <p className="text-xs text-muted-foreground">Nessuna decisione registrata.</p>
        ) : (
          <ul className="flex flex-col gap-1.5">
            {rows.map((row) => (
              <DecisionCard key={row.decision.id} row={row} onJump={jump} />
            ))}
          </ul>
        )}
      </div>
    </ProjectSection>
  );
}
