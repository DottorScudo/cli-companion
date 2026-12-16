import { memo, useCallback, useMemo, useState } from "react";
import { useStore } from "../../hooks/useStore";
import { useTerminalBranch } from "../../hooks/useTerminalBranch";
import { useOverlayShown } from "../../hooks/useView";
import {
  activatePane,
  paneDragEnd,
  paneDragLeave,
  paneDragOver,
  paneDragStart,
  paneDrop,
  toggleMaximizePane,
  togglePinPane,
} from "../../app/actions/panes";
import { choosePaneView } from "../../app/actions/chat";
import { closeTab, handleExit, handleInput, handleStatus, handleTitle } from "../../app/actions/tabs";
import { registerFlush } from "../../app/lifecycle";
import { resolveInputOverride, tabAgentId, tabStatus } from "../../lib/agents";
import { awaitsTerminalAnswer, chatAvailable } from "../../lib/chat";
import { automationTooltip, isIntakeLaunch } from "../../lib/automation";
import { GLOBAL_ID } from "../../lib/layout";
import { usageText, usageTooltip } from "../../lib/usage";
import { configStore } from "../../stores/config";
import { layoutStore, samePaneLayout, shownPaneLayouts } from "../../stores/layout";
import { paneDragStore } from "../../stores/paneDrag";
import { paneViewOf, paneViewStore } from "../../stores/paneView";
import { allLaunches } from "../../lib/launch";
import { sessionTitle } from "../../lib/chatSession";
import { runtimeStore } from "../../stores/tabRuntime";
import { findTab, tabsStore } from "../../stores/tabs";
import { usageStore } from "../../stores/usage";
import { workspaceById, workspacesStore } from "../../stores/workspaces";
import TerminalView from "../TerminalView";
import SessionChangesDialog from "../chat/SessionChangesDialog";
import { useChatSummary } from "../chat/useChatSummary";

interface Props {
  tabId: string;
}

/** Quando ogni tab e' comparso in questa esecuzione dell'app: il tempo trascorso dell'intestazione. */
const startedAt = new Map<string, number>();

function sessionStart(tabId: string): number {
  let at = startedAt.get(tabId);
  if (at === undefined) {
    at = Date.now();
    startedAt.set(tabId, at);
  }
  return at;
}

/**
 * Un pannello della griglia: legge dagli archivi solo ciò che mostra (la sua
 * voce dei tab, il suo stato volatile, il suo layout, il suo workspace, il suo
 * utilizzo) e passa a `TerminalView` valori e callback stabili. Un titolo, uno
 * stato o un layout cambiati ridisegnano solo il pannello interessato.
 */
function TerminalPane({ tabId }: Props) {
  const tab = useStore(tabsStore, (s) => findTab(s, tabId));
  const rt = useStore(runtimeStore, (s) => s[tabId]);
  const pane = useStore(layoutStore, (s) => shownPaneLayouts(s)[tabId], samePaneLayout);
  const workspace = useStore(workspacesStore, (s) => (tab ? workspaceById(s, tab.workspaceId) : undefined));
  const dropTarget = useStore(paneDragStore, (s) => s.over === tabId);
  const overlayShown = useOverlayShown();
  const sessionUsage = useStore(usageStore, (s) => s.sessions[tabId]);
  const showUsage = useStore(configStore, (s) => s.showUsage);
  const bots = useStore(configStore, (s) => s.botSettings.agents);
  const builtins = useStore(configStore, (s) => s.builtinLaunches);
  const profiles = useStore(configStore, (s) => s.agentProfiles);
  const storedView = useStore(paneViewStore, (s) => paneViewOf(s, tabId));
  const branch = useTerminalBranch(tabId, tab?.workspaceId ?? "");

  const agent = rt?.agent;
  const busy = rt?.busy === true;
  const automation = rt?.automation;
  const ended = agent?.ended === true;

  const summary = useChatSummary(tabId);
  const [changesOpen, setChangesOpen] = useState(false);
  const showChanges = useCallback(() => setChangesOpen(true), []);

  const status = useMemo(() => tabStatus(agent, busy), [agent, busy]);
  const automationInfo = useMemo(
    () => (automation ? { status: automation.status, tooltip: automationTooltip(automation) } : undefined),
    [automation],
  );
  const usage = useMemo(
    () =>
      showUsage && sessionUsage && !ended
        ? { text: usageText(sessionUsage), title: usageTooltip(sessionUsage) }
        : undefined,
    [showUsage, sessionUsage, ended],
  );

  const agentId = tab ? tabAgentId({ agent, startCommand: tab.startCommand }, profiles) : null;
  // Senza la capability (o senza agente riconosciuto) la vista e' sempre il terminale.
  const chatAgentId = chatAvailable(profiles, agentId) ? agentId : null;
  const agentName = profiles.find((p) => p.agent_id === agentId)?.agent_name ?? null;
  const changes = chatAgentId !== null ? summary.files.length : 0;
  const sessionMeta = useMemo(
    () => ({ agentName, startedAt: sessionStart(tabId), changes, onShowChanges: showChanges }),
    [agentName, tabId, changes, showChanges],
  );
  const working = agent?.phase === "running" && agent.ended !== true;
  const chatInfo = useMemo(
    () => ({
      agentName: agentName ?? "l'agente",
      workspaceName: workspace?.name ?? "questo progetto",
      working,
      workerTitle: automation?.title ?? null,
      workerPermission: automation ? (workspace?.worker_permission ?? null) : null,
      onShowChanges: showChanges,
    }),
    [agentName, workspace?.name, working, automation, workspace?.worker_permission, showChanges],
  );

  // Tab chiuso nel frattempo: la griglia lo toglie al prossimo render.
  if (!tab) return null;

  // Titolo automatico: task del worker, primo messaggio della chat, avvio + titolo del terminale.
  const launchName =
    tab.launchId && workspace ? allLaunches(workspace, builtins).find((l) => l.id === tab.launchId)?.name : undefined;
  const label = sessionTitle({
    workerTitle: automation?.title,
    chatTitle: chatAgentId !== null ? summary.title : null,
    launchName,
    terminalTitle: rt?.title,
    workspaceName: workspace?.name,
  });
  const imagePasteSeq = workspace ? resolveInputOverride(profiles, agentId, workspace.kind, "image-paste") : null;
  const awaitingAnswer = awaitsTerminalAnswer(agent);

  return (
    <>
      <TerminalView
        tabId={tabId}
        workspaceId={tab.workspaceId}
        initialCommand={tab.startCommand}
        imagePasteSeq={imagePasteSeq}
        restore={tab.restored}
        rect={pane?.rect ?? null}
        active={pane?.visible ?? false}
        focused={(pane?.focused ?? false) && !overlayShown}
        label={label}
        labelPrefix={pane?.groupWorkspaceId === GLOBAL_ID ? workspace?.name : undefined}
        status={status}
        cwd={tab.cwd}
        intake={isIntakeLaunch(tab.launchId, bots)}
        usage={usage}
        branch={branch}
        chatAgentId={chatAgentId}
        awaitingAnswer={awaitingAnswer}
        paneView={chatAgentId === null ? "terminal" : storedView}
        onPaneViewChange={choosePaneView}
        automation={automationInfo}
        maximized={pane?.maximized ?? false}
        pinned={pane?.pinned ?? false}
        dropTarget={dropTarget}
        onActivate={activatePane}
        onClose={closeTab}
        onToggleMaximize={toggleMaximizePane}
        onTogglePin={togglePinPane}
        onPaneDragStart={paneDragStart}
        onPaneDragOver={paneDragOver}
        onPaneDragLeave={paneDragLeave}
        onPaneDrop={paneDrop}
        onPaneDragEnd={paneDragEnd}
        registerFlush={registerFlush}
        onExit={handleExit}
        onTitle={handleTitle}
        onStatus={handleStatus}
        onInput={handleInput}
        sessionMeta={sessionMeta}
        chatInfo={chatAgentId !== null ? chatInfo : undefined}
      />
      {changesOpen && <SessionChangesDialog open onOpenChange={setChangesOpen} title={label} files={summary.files} />}
    </>
  );
}

export default memo(TerminalPane);
