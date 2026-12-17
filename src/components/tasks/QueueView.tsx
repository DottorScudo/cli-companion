import { useMemo } from "react";
import { goHome } from "../../app/actions/view";
import { useScheduleState } from "../../hooks/useScheduleState";
import QueueNext from "./QueueNext";
import QueueStandby from "./QueueStandby";
import { NeedsYou, RecentlyFinished } from "./QueueSide";
import SlotCard from "./SlotCard";
import type { BoardView } from "../../lib/board";
import { isGlobalQueue } from "../../lib/schedule";
import type { TaskAgents } from "../../lib/taskAgent";
import { applyFilter, matchesFilter, queueRows, queueSlots, recentlyFinished, standbyRows } from "../../lib/taskQueue";
import type { QueueFilter } from "../../lib/taskQueue";

interface Props {
  workspaceId: string;
  board: BoardView;
  agents: TaskAgents;
  filter: QueueFilter;
  selectedId: string | null;
  onSelect: (taskId: string) => void;
  onBoard: (board: BoardView) => void;
  onNewTask: () => void;
  onShowBoard: () => void;
  now: number;
}

const SECTION_TITLE = "m-0 mb-2.5 text-[11px] font-medium uppercase tracking-[0.08em] text-faint";

/**
 * Coda a colpo d'occhio: chi lavora adesso (una scheda per worker), cosa parte dopo (numerato, si riordina
 * trascinando), i task in stand-by (partono solo quando li rilasci) e, a destra, ciò che aspetta te e ciò che
 * è appena finito. Con la coda globale un avviso rimanda alla Home, dove si sceglie l'ordine fra i workspace.
 */
export default function QueueView({
  workspaceId,
  board,
  agents,
  filter,
  selectedId,
  onSelect,
  onBoard,
  onNewTask,
  onShowBoard,
  now,
}: Props) {
  const slots = useMemo(() => queueSlots(board), [board]);
  const allRows = useMemo(() => queueRows(board.tasks), [board.tasks]);
  const rows = useMemo(() => {
    const visible = new Set(
      applyFilter(
        allRows.map((r) => r.task),
        filter,
      ).map((t) => t.id),
    );
    return allRows.filter((r) => visible.has(r.task.id));
  }, [allRows, filter]);
  const queueIds = useMemo(() => allRows.map((r) => r.task.id), [allRows]);
  const allStandby = useMemo(() => standbyRows(board.tasks), [board.tasks]);
  const standby = useMemo(() => allStandby.filter((r) => matchesFilter(r.task, filter)), [allStandby, filter]);
  const finished = useMemo(
    () => recentlyFinished({ tasks: applyFilter(board.tasks, filter) }, now),
    [board.tasks, filter, now],
  );
  const freeWorker = slots.some((s) => !s.task);
  const schedule = useScheduleState();

  return (
    <div className="flex h-full min-h-0 flex-col gap-6 overflow-y-auto px-4 pb-7 pt-4">
      <section aria-label="Adesso">
        <h2 className={SECTION_TITLE}>Adesso</h2>
        <div className="grid grid-cols-[repeat(auto-fill,minmax(270px,1fr))] gap-2.5">
          {slots.map((slot) => (
            <SlotCard
              key={slot.task?.id ?? `free-${slot.index}`}
              index={slot.index}
              task={slot.task}
              paused={board.paused}
              agents={agents}
              now={now}
              selected={slot.task?.id === selectedId}
              onSelect={onSelect}
            />
          ))}
        </div>
      </section>
      <div className="grid grid-cols-[repeat(auto-fit,minmax(min(100%,320px),1fr))] items-start gap-7">
        <div className="flex min-w-0 flex-col gap-[22px]">
          <section aria-label="Dopo" className="min-w-0">
            <h2 className={SECTION_TITLE}>Dopo · {allRows.length} in coda</h2>
            {schedule && isGlobalQueue(schedule.schedule) && (
              <p className="mb-2 text-xs text-faint">
                Coda globale: i task partono nell'ordine scelto per tutti i workspace.{" "}
                <button
                  type="button"
                  onClick={goHome}
                  className="text-text-secondary underline underline-offset-2 hover:text-foreground focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
                >
                  Apri nella Home
                </button>
              </p>
            )}
            <QueueNext
              workspaceId={workspaceId}
              rows={rows}
              queueIds={queueIds}
              selectedId={selectedId}
              onSelect={onSelect}
              onBoard={onBoard}
              freeWorker={freeWorker}
              paused={board.paused}
              outsideSchedule={board.schedule_blocked}
              onNewTask={onNewTask}
            />
          </section>
          <QueueStandby
            workspaceId={workspaceId}
            rows={standby}
            total={allStandby.length}
            selectedId={selectedId}
            onSelect={onSelect}
            onBoard={onBoard}
          />
        </div>
        <section className="flex min-w-0 flex-col gap-[22px]">
          <NeedsYou workspaceId={workspaceId} />
          <RecentlyFinished
            finished={finished}
            board={board}
            selectedId={selectedId}
            onSelect={onSelect}
            onShowBoard={onShowBoard}
          />
        </section>
      </div>
    </div>
  );
}
