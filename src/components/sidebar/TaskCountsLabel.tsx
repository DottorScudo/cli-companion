import { hasRowTasks, rowTaskCountsTitle } from "../../lib/rowTaskCounts";
import type { RowTaskCounts } from "../../lib/rowTaskCounts";

const Separator = () => (
  <span className="text-faint" aria-hidden="true">
    ·
  </span>
);

/** Contatori del pulsante Tasks: in corso (ambra) · in coda (attenuato) · in stand-by (solo se ce n'è); niente se tutti a zero. */
export default function TaskCountsLabel({ counts }: { counts: RowTaskCounts | undefined }) {
  if (!hasRowTasks(counts)) return null;
  const { running, queued, standby } = counts;
  return (
    <span className="ml-auto flex items-center gap-1 font-mono text-[11px]" title={rowTaskCountsTitle(counts)}>
      <span className={running > 0 ? "text-status-running" : "text-faint"}>{running}</span>
      <Separator />
      <span className="text-muted-foreground">{queued}</span>
      {standby > 0 && (
        <>
          <Separator />
          <span className="text-status-standby">{standby}</span>
        </>
      )}
    </span>
  );
}
