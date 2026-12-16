import { useCallback, useState } from "react";
import { Maximize2, Minimize2, X } from "lucide-react";
import type { FileChange } from "../../lib/chatBlocks";
import type { FileView } from "../../lib/fileViews";
import type { BranchLabel } from "../../lib/gitInfo";
import { effectiveTab, pickView, relativeToRoot, selectTab, setPanelFile, toggleWide } from "../../lib/reviewPanel";
import type { PanelTab, ReviewPanelState } from "../../lib/reviewPanel";
import type { Workspace } from "../../lib/tauri";
import { Button } from "../ui/button";
import FileBrowser from "../files/FileBrowser";
import { useFileViews } from "../files/useFileViews";
import SegmentedControl from "../git/SegmentedControl";
import PanelHeaderButton from "../tasks/PanelHeaderButton";
import ChangesTab from "./ChangesTab";

/** In pannello la larghezza la decide il pannello (stretto o largo), non la tab File. */
const keepWidth = (): void => undefined;

interface ReviewPanelProps {
  workspace: Workspace;
  /** Cartella di lavoro della sessione: dice quale checkout o worktree sfogliare. */
  cwd: string | null;
  /** Titolo della sessione. */
  title: string;
  branch: BranchLabel | null;
  /** File modificati nella sessione. */
  files: FileChange[];
  state: ReviewPanelState;
  onChange: (update: (prev: ReviewPanelState) => ReviewPanelState) => void;
  onClose: () => void;
}

/**
 * Pannello destro della sessione: Modifiche (file cambiati, diff, consegna) e File (albero e editor del
 * progetto). Si allarga e si chiude; con file non salvati chiede conferma prima di chiudersi.
 */
export default function ReviewPanel({
  workspace,
  cwd,
  title,
  branch,
  files,
  state,
  onChange,
  onClose,
}: ReviewPanelProps) {
  const { views } = useFileViews(workspace);
  const view = pickView(views, cwd) as FileView;
  const tab = effectiveTab(state, files.length);
  const [showIgnored, setShowIgnored] = useState(false);
  const [filesShown, setFilesShown] = useState(tab === "files");
  const [dirtyCount, setDirtyCount] = useState(0);
  const [confirmClose, setConfirmClose] = useState(false);
  if (tab === "files" && !filesShown) setFilesShown(true);

  const openFile = useCallback(
    (path: string) => onChange((prev) => ({ ...prev, tab: "files", file: path })),
    [onChange],
  );
  const setFile = useCallback((path: string | null) => onChange((prev) => setPanelFile(prev, path)), [onChange]);
  const close = () => (dirtyCount > 0 ? setConfirmClose(true) : onClose());

  // Il file arriva dalla chat anche come percorso assoluto: nell'editor e' sempre relativo alla radice.
  const selected = state.file === null ? null : relativeToRoot(view.rootPath, state.file);
  const tabs: { value: PanelTab; label: string; count?: number }[] =
    files.length > 0
      ? [
          { value: "changes", label: "Modifiche", count: files.length },
          { value: "files", label: "File" },
        ]
      : [{ value: "files", label: "File" }];

  return (
    <div role="region" aria-label="Modifiche e file della sessione" className="flex min-h-0 flex-1 flex-col">
      <div className="flex h-[38px] flex-shrink-0 items-center gap-2 border-b px-2">
        <SegmentedControl<PanelTab>
          ariaLabel="Scheda del pannello"
          items={tabs}
          value={tab}
          onChange={(next) => onChange((prev) => selectTab(prev, next))}
          className="w-[190px] flex-none"
        />
        <span className="flex-1" />
        <PanelHeaderButton
          icon={state.wide ? Minimize2 : Maximize2}
          label={state.wide ? "Restringi il pannello" : "Allarga il pannello"}
          onClick={() => onChange(toggleWide)}
        />
        <PanelHeaderButton icon={X} label="Chiudi il pannello" onClick={close} />
      </div>
      {confirmClose && dirtyCount > 0 && (
        <div
          role="alert"
          className="flex flex-shrink-0 flex-wrap items-center gap-2 border-b bg-status-attention/10 px-2.5 py-1.5 text-xs"
        >
          <span className="min-w-0 flex-1">
            {dirtyCount === 1 ? "Un file ha modifiche non salvate." : `${dirtyCount} file hanno modifiche non salvate.`}
          </span>
          <Button size="sm" variant="outline" onClick={() => setConfirmClose(false)}>
            Torna indietro
          </Button>
          <Button size="sm" variant="destructive" onClick={onClose}>
            Chiudi senza salvare
          </Button>
        </div>
      )}
      <div hidden={tab !== "changes"} className="flex min-h-0 flex-1 flex-col">
        <ChangesTab
          workspaceId={workspace.id}
          view={view}
          files={files}
          title={title}
          branch={branch}
          onOpenFile={openFile}
        />
      </div>
      {filesShown && (
        <div hidden={tab !== "files"} className="flex min-h-0 flex-1 flex-col">
          <FileBrowser
            key={view.id}
            workspace={workspace}
            view={view}
            showIgnored={showIgnored}
            onShowIgnoredChange={setShowIgnored}
            wide={state.wide}
            setWidth={keepWidth}
            selectedPath={selected}
            onSelectedPathChange={setFile}
            stacked
            onDirtyCountChange={setDirtyCount}
          />
        </div>
      )}
    </div>
  );
}
