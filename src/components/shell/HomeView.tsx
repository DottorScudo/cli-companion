import { memo, useCallback } from "react";
import { focusTerminal, goInbox, openWorkspace } from "../../app/actions/view";
import { useInboxCounts } from "../../hooks/useInbox";
import { useStore, useStores } from "../../hooks/useStore";
import { displayStatus, queuedTasks, runningTasks } from "../../lib/board";
import type { BoardView } from "../../lib/board";
import { runningElapsed } from "../../lib/taskPanel";
import type { Workspace } from "../../lib/tauri";
import { boardsStore } from "../../stores/boards";
import { configStore } from "../../stores/config";
import { layoutStore } from "../../stores/layout";
import { allSessions, sameSidebarTerminals } from "../../stores/selectors";
import type { SidebarTerminal } from "../../stores/selectors";
import { runtimeStore } from "../../stores/tabRuntime";
import { tabsStore } from "../../stores/tabs";
import { visibleWorkspaces, workspacesStore } from "../../stores/workspaces";
import StatusDot, { sessionTone } from "../StatusDot";
import type { StatusTone } from "../StatusDot";
import { usePanelNow } from "../tasks/usePanelNow";

const SESSION_STORES = [layoutStore, tabsStore, runtimeStore, workspacesStore, configStore] as const;

const computeSessions = () =>
  allSessions(
    layoutStore.getState().layout,
    tabsStore.getState(),
    runtimeStore.getState(),
    visibleWorkspaces(workspacesStore.getState()),
    configStore.getState().builtinLaunches,
  );

const SECTION_TITLE = "mb-2.5 text-[11px] font-medium uppercase tracking-[0.07em] text-faint";

const STATE_WORD: Record<StatusTone, string> = {
  wait: "Aspetta te",
  run: "Al lavoro",
  ok: "Fatto",
  err: "Fallito",
  idle: "Inattiva",
};

/** Scheda di un workspace: task in corso (con chi aspetta l'utente) e cosa parte dopo. */
function WorkspaceCard({
  ws,
  board,
  waiting,
  busySessions,
  now,
}: {
  ws: Workspace;
  board: BoardView | undefined;
  waiting: number;
  busySessions: boolean;
  now: number;
}) {
  const running = board ? runningTasks(board) : [];
  const queued = board ? queuedTasks(board) : [];
  const tone: StatusTone = waiting > 0 ? "wait" : running.length > 0 || busySessions ? "run" : "idle";
  return (
    <button
      type="button"
      onClick={() => openWorkspace(ws.id, "tasks")}
      className="flex flex-col gap-2.5 rounded-[10px] border bg-base p-3.5 text-left transition-colors hover:border-border-strong focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
    >
      <span className="flex items-center gap-2 font-semibold">
        <StatusDot tone={tone} />
        <span className="min-w-0 truncate">{ws.name}</span>
        {waiting > 0 && (
          <span className="ml-auto whitespace-nowrap rounded-full bg-status-attention/15 px-2 py-0.5 text-[11.5px] font-normal text-status-attention">
            {waiting === 1 ? "1 aspetta te" : `${waiting} aspettano te`}
          </span>
        )}
      </span>
      <span className="flex flex-col gap-1 text-[12.5px] text-text-secondary">
        {running.length > 0 ? (
          running.map((t) => {
            const waits = displayStatus(t) === "question" || displayStatus(t) === "attention";
            return (
              <span key={t.id} className="flex items-center gap-2">
                <StatusDot tone={waits ? "wait" : "run"} />
                <span className="min-w-0 flex-1 truncate">
                  #{t.id} {t.title}
                </span>
                <span className={`font-mono text-[11px] ${waits ? "text-status-attention" : "text-faint"}`}>
                  {waits ? "te" : runningElapsed(t, now)}
                </span>
              </span>
            );
          })
        ) : (
          <span className="text-faint">{board?.paused ? "Coda in pausa" : "Nessun worker al lavoro"}</span>
        )}
      </span>
      <span className="truncate border-t pt-2 text-xs text-faint">
        {queued.length > 0
          ? `Poi: #${queued[0].id} ${queued[0].title}${queued.length > 1 ? ` · altri ${queued.length - 1}` : ""}`
          : "Niente in coda"}
      </span>
    </button>
  );
}

function SessionsTable({ sessions, names }: { sessions: SidebarTerminal[]; names: Map<string, string> }) {
  if (sessions.length === 0) return <p className="text-[13px] text-faint">Nessuna sessione aperta.</p>;
  return (
    <div className="overflow-x-auto">
      <table className="w-full border-collapse">
        <tbody>
          {sessions.map((s) => {
            const tone = sessionTone(s.status);
            return (
              <tr
                key={s.key}
                onClick={() => focusTerminal(s.key)}
                className="cursor-pointer text-[12.5px] text-text-secondary hover:bg-surface"
              >
                <td className="w-[22px] border-t py-2 pl-2.5">
                  <StatusDot tone={tone} label={s.status.label} />
                </td>
                <td className="max-w-[360px] truncate border-t px-2.5 py-2 text-foreground">
                  {/* Il titolo è anche il controllo da tastiera della riga. */}
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      focusTerminal(s.key);
                    }}
                    className="max-w-full truncate text-left focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
                  >
                    {s.label}
                  </button>
                </td>
                <td className="whitespace-nowrap border-t px-2.5 py-2">{names.get(s.workspaceId) ?? ""}</td>
                <td className="whitespace-nowrap border-t px-2.5 py-2 text-faint">{s.worker ? "worker" : ""}</td>
                <td
                  className={`whitespace-nowrap border-t px-2.5 py-2 ${tone === "wait" ? "text-status-attention" : "text-faint"}`}
                >
                  {STATE_WORD[tone]}
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}

/**
 * Home: i workspace con i task in corso e il prossimo in coda, e le sessioni aperte di tutti i workspace
 * (un clic porta alla sessione). Sostituisce la vista Globale.
 */
function HomeView() {
  const workspaces = useStore(workspacesStore, visibleWorkspaces);
  const boards = useStore(boardsStore, (s) => s.boards);
  const sessions = useStores(SESSION_STORES, computeSessions, sameSidebarTerminals);
  const counts = useInboxCounts();
  const now = usePanelNow(true);
  const busyOf = useCallback(
    (id: string) => sessions.some((s) => s.workspaceId === id && sessionTone(s.status) === "run"),
    [sessions],
  );

  const names = new Map(workspaces.map((w) => [w.id, w.name]));
  const working = sessions.filter((s) => sessionTone(s.status) === "run").length;
  const workers = sessions.filter((s) => s.worker).length;

  return (
    <div className="mx-auto flex max-w-[960px] flex-col gap-7 px-6 pb-10 pt-7">
      <div className="flex flex-wrap items-end gap-3">
        <div>
          <h1 className="m-0 text-[22px] font-semibold tracking-tight">Home</h1>
          <p className="mt-1 text-[13px] text-faint">
            {counts.total > 0 && (
              <span className="text-status-attention">
                {counts.total === 1 ? "1 aspetta te" : `${counts.total} aspettano te`} ·{" "}
              </span>
            )}
            {working} al lavoro · {workers === 1 ? "1 worker" : `${workers} worker`}
          </p>
        </div>
        <button
          type="button"
          onClick={() => goInbox(null)}
          className="ml-auto flex h-7 items-center rounded-md border border-border-strong bg-surface px-3 text-[12.5px] transition-colors hover:bg-surface-2 focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
        >
          Apri In attesa di te
        </button>
      </div>

      <section>
        <h2 className={SECTION_TITLE}>Workspace</h2>
        {workspaces.length === 0 ? (
          <p className="text-[13px] text-faint">Nessun workspace. Aggiungine uno con + nella sidebar.</p>
        ) : (
          <div className="grid grid-cols-[repeat(auto-fill,minmax(260px,1fr))] gap-3">
            {workspaces.map((ws) => (
              <WorkspaceCard
                key={ws.id}
                ws={ws}
                board={boards[ws.id]}
                waiting={counts.byWorkspace[ws.id] ?? 0}
                busySessions={busyOf(ws.id)}
                now={now}
              />
            ))}
          </div>
        )}
      </section>

      <section>
        <h2 className={SECTION_TITLE}>Sessioni attive</h2>
        <SessionsTable sessions={sessions} names={names} />
      </section>
    </div>
  );
}

export default memo(HomeView);
