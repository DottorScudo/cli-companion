import { useMemo, useState } from "react";
import { FileText } from "lucide-react";
import type { FileChange } from "../../lib/chatBlocks";
import { stateOf } from "../../lib/fileGit";
import type { FileView } from "../../lib/fileViews";
import type { BranchLabel } from "../../lib/gitInfo";
import { deliverable, relativeToRoot } from "../../lib/reviewPanel";
import { cn } from "../../lib/utils";
import FileGitBadge from "../files/FileGitBadge";
import { useFileGitStatus } from "../files/useFileGitStatus";
import DiffView from "../git/DiffView";
import GitNotice from "../git/GitNotice";
import DeliveryBar from "./DeliveryBar";

interface ChangesTabProps {
  workspaceId: string;
  /** La radice delle modifiche: il checkout o il worktree della sessione. */
  view: FileView;
  /** File modificati dagli strumenti dell'agente, con i loro diff. */
  files: FileChange[];
  title: string;
  branch: BranchLabel | null;
  /** Apre il file nella scheda File. */
  onOpenFile: (path: string) => void;
}

/**
 * Scheda Modifiche del pannello della sessione: i file cambiati dall'agente con le righe aggiunte e tolte, il
 * diff di quello scelto e in fondo la consegna (messaggio, "Commit e push", "Apri pull request").
 */
export default function ChangesTab({ workspaceId, view, files, title, branch, onOpenFile }: ChangesTabProps) {
  const [selected, setSelected] = useState(0);
  const git = useFileGitStatus(workspaceId, view.root, 0);
  const current = files[Math.min(selected, files.length - 1)];
  const { paths, outside } = useMemo(
    () =>
      deliverable(
        view.rootPath,
        files.map((f) => f.path),
      ),
    [view.rootPath, files],
  );

  if (files.length === 0) {
    return (
      <GitNotice
        icon={FileText}
        title="Nessuna modifica"
        detail="I file che l'agente cambia in questa sessione compaiono qui."
      />
    );
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex flex-shrink-0 flex-col gap-1 border-b px-2.5 py-2">
        {branch && (
          <span title={branch.title} className="truncate font-mono text-[11.5px] text-faint">
            {branch.name}
          </span>
        )}
        <ul className="m-0 flex max-h-40 list-none flex-col gap-px overflow-y-auto p-0">
          {files.map((f, i) => {
            const rel = relativeToRoot(view.rootPath, f.path);
            const state = rel === null ? null : stateOf(git.index, rel);
            return (
              <li key={f.path} className="flex items-center gap-1">
                <button
                  type="button"
                  title={f.path}
                  aria-current={current === f}
                  onClick={() => setSelected(i)}
                  className={cn(
                    "flex min-w-0 flex-1 items-center gap-2 rounded px-1.5 py-1 text-left font-mono text-[11.5px] hover:bg-surface-2 focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring",
                    current === f && "bg-surface-2",
                  )}
                >
                  {state && <FileGitBadge state={state} />}
                  <span className="min-w-0 flex-1 truncate">{rel ?? f.path}</span>
                  <span className="flex-none">
                    <span className="text-status-finished">+{f.added}</span>{" "}
                    <span className="text-destructive">−{f.removed}</span>
                  </span>
                </button>
                <button
                  type="button"
                  onClick={() => onOpenFile(f.path)}
                  disabled={rel === null}
                  title={rel === null ? "Il file è fuori da questo progetto" : `Apri ${rel} nell'editor`}
                  className="flex-none rounded px-1.5 py-1 text-[11px] text-text-secondary hover:bg-surface-2 hover:text-foreground focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring disabled:pointer-events-none disabled:opacity-40"
                >
                  Apri
                </button>
              </li>
            );
          })}
        </ul>
      </div>
      <div className="flex min-h-0 flex-1 flex-col gap-2 overflow-y-auto p-2.5">
        {current?.patches.map((patch, i) => (
          <DiffView key={`${current.path}:${i}`} diff={patch.patch} truncated={patch.truncated} />
        ))}
      </div>
      <DeliveryBar
        key={view.id}
        workspaceId={workspaceId}
        root={view.root}
        paths={paths}
        outside={outside}
        title={title}
        isRepo={git.isRepo !== false}
      />
    </div>
  );
}
