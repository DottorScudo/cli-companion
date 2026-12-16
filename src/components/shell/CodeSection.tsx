import { memo, useCallback, useState } from "react";
import { focusTerminal, openManager, setCodeTab } from "../../app/actions/view";
import { useStore } from "../../hooks/useStore";
import type { Workspace } from "../../lib/tauri";
import { navStore } from "../../stores/nav";
import type { CodeTab } from "../../stores/nav";
import FileTab from "../files/FileTab";
import GitTab from "../git/GitTab";
import SegmentedControl from "../git/SegmentedControl";

const TABS = [
  { value: "git", label: "Git" },
  { value: "files", label: "File" },
] as const;

/** In pagina c'è sempre spazio per il dettaglio a destra: la larghezza non si cambia. */
const keepWidth = (): void => undefined;

/**
 * Sezione Codice del workspace: la storia Git (commit, branch, pull request) e i File con l'editor, in
 * pagina e larghi. Dopo la prima visita i File restano montati (nascosti) passando a Git: le modifiche non
 * salvate nell'editor non si perdono.
 */
function CodeSection({ workspace }: { workspace: Workspace }) {
  const tab = useStore(navStore, (s) => s.codeTab);
  const [filesShown, setFilesShown] = useState(tab === "files");
  if (tab === "files" && !filesShown) setFilesShown(true);
  const openTask = useCallback(
    (taskId?: string) => openManager(workspace.id, taskId ? { taskId } : undefined),
    [workspace.id],
  );

  return (
    <div className="flex h-full min-h-0 flex-col">
      <div className="flex flex-shrink-0 items-center gap-3 border-b px-4 py-2">
        <SegmentedControl<CodeTab>
          ariaLabel="Vista del codice"
          items={TABS}
          value={tab}
          onChange={setCodeTab}
          className="w-[180px]"
        />
      </div>
      <div className="flex min-h-0 flex-1 flex-col">
        {tab === "git" && (
          <GitTab
            key={workspace.id}
            workspace={workspace}
            wide
            setWidth={keepWidth}
            onOpenManager={openTask}
            onFocusTab={focusTerminal}
          />
        )}
        {filesShown && (
          <div hidden={tab !== "files"} className="flex min-h-0 flex-1 flex-col">
            <FileTab key={workspace.id} workspace={workspace} wide setWidth={keepWidth} />
          </div>
        )}
      </div>
    </div>
  );
}

export default memo(CodeSection);
