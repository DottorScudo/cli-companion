import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { FileText, SearchX } from "lucide-react";
import type { Workspace } from "../../lib/tauri";
import { isDirty } from "../../lib/editorModel";
import type { EditorModel } from "../../lib/editorModel";
import { stateOf } from "../../lib/fileGit";
import { joinNativePath } from "../../lib/filePaths";
import { buildRows, isDir, isEntryRow, ROOT_DIR } from "../../lib/fileTree";
import type { EntryRow } from "../../lib/fileTree";
import type { TreeKeyAction } from "../../lib/fileTreeNav";
import type { FileView } from "../../lib/fileViews";
import type { PanelWidthMode } from "../../lib/taskPanelView";
import { cn } from "@/lib/utils";
import GitNotice, { GitLoading } from "../git/GitNotice";
import FileEditor from "../editor/FileEditor";
import FileToolbar from "./FileToolbar";
import FileTree from "./FileTree";
import FolderBar from "./FolderBar";
import { useFileGitStatus } from "./useFileGitStatus";
import { useFileTree } from "./useFileTree";

/** Larghezza della colonna dell'albero quando a destra c'e' l'anteprima (come la lista della tab Git). */
const LIST_COLUMN = "w-[260px] flex-shrink-0 border-r";

interface FileBrowserProps {
  workspace: Workspace;
  view: FileView;
  showIgnored: boolean;
  onShowIgnoredChange: (show: boolean) => void;
  /** Il pannello e' in modalita' larga: a destra compare l'anteprima. */
  wide: boolean;
  setWidth: (mode: PanelWidthMode) => void;
  /** File aperto, deciso da fuori (il pannello della sessione); assente = lo sceglie l'albero. */
  selectedPath?: string | null;
  onSelectedPathChange?: (path: string | null) => void;
  /** Pannello stretto: con un file aperto si vede solo l'editor, con un pulsante per tornare all'albero. */
  stacked?: boolean;
  /** Quanti file hanno modifiche non salvate, a ogni cambio. */
  onDirtyCountChange?: (count: number) => void;
}

/**
 * Albero e anteprima di una vista. Da usare con `key={view.id}`: cambiando vista cartelle aperte,
 * filtro, selezione e anteprima ripartono da zero e tutto si rilegge.
 */
export default function FileBrowser({
  workspace,
  view,
  showIgnored,
  onShowIgnoredChange,
  wide,
  setWidth,
  selectedPath: controlledPath,
  onSelectedPathChange,
  stacked = false,
  onDirtyCountChange,
}: FileBrowserProps) {
  const workspaceId = workspace.id;
  // La `key` e' `view.id`: per tutta la vita del componente la radice e' la stessa. Tenerne una copia
  // evita che i dati si rileggano ogni volta che la board aggiorna l'oggetto della vista.
  const [root] = useState(view.root);
  const [reloadKey, setReloadKey] = useState(0);
  const [query, setQuery] = useState("");
  const [ownSelectedPath, setOwnSelectedPath] = useState<string | null>(null);
  const selectedPath = controlledPath !== undefined ? controlledPath : ownSelectedPath;
  const setSelectedPath = (path: string | null) => {
    setOwnSelectedPath(path);
    onSelectedPathChange?.(path);
  };
  // Le bozze dei file aperti nell'editor: cambiando file non si perdono, e l'albero segna quelle non salvate.
  const [drafts, setDrafts] = useState<ReadonlyMap<string, EditorModel>>(new Map());
  const dirty = useMemo(() => new Set(drafts.keys()), [drafts]);
  const keepDraft = useCallback((path: string, model: EditorModel) => {
    setDrafts((prev) => {
      if (!isDirty(model)) {
        if (!prev.has(path)) return prev;
        const next = new Map(prev);
        next.delete(path);
        return next;
      }
      return new Map(prev).set(path, model);
    });
  }, []);
  const reportDirty = useRef(onDirtyCountChange);
  useEffect(() => {
    reportDirty.current = onDirtyCountChange;
  });
  useEffect(() => {
    reportDirty.current?.(dirty.size);
  }, [dirty]);
  const [activePath, setActivePath] = useState<string | null>(null);

  const tree = useFileTree(workspaceId, root, showIgnored, reloadKey);
  const git = useFileGitStatus(workspaceId, root, reloadKey);
  const rows = useMemo(() => buildRows(tree.dirs, tree.expanded, query), [tree.dirs, tree.expanded, query]);
  const activeFolder = useMemo(
    () => rows.find((r): r is EntryRow => isEntryRow(r) && r.path === activePath && isDir(r.entry)),
    [rows, activePath],
  );

  const refresh = useCallback(() => setReloadKey((n) => n + 1), []);
  const nativePathOf = (relPath: string) => joinNativePath(workspace.kind, view.rootPath, relPath);

  const openFile = (path: string) => {
    setSelectedPath(path);
    setWidth("wide");
  };

  const toggle = (row: EntryRow) => (row.expanded ? tree.collapse(row.path) : tree.expand(row.path));

  const pick = (row: EntryRow) => {
    setActivePath(row.path);
    if (isDir(row.entry)) toggle(row);
    else openFile(row.path);
  };

  const applyKey = (action: TreeKeyAction) => {
    if (action.type === "expand") tree.expand(action.path);
    else if (action.type === "collapse") tree.collapse(action.path);
    else if (action.type === "open") openFile(action.path);
    setActivePath(action.path);
  };

  const rootState = tree.dirs.get(ROOT_DIR);
  let body;
  if (rootState?.status === "error") {
    body = (
      <GitNotice
        error
        title="Impossibile leggere la cartella"
        detail={rootState.message}
        action={{ label: "Riprova", onClick: refresh }}
      />
    );
  } else if (rootState === undefined || rootState.status === "loading") {
    body = <GitLoading label="Caricamento dei file…" />;
  } else if (rows.length === 0 && query.trim() !== "") {
    body = (
      <GitNotice
        icon={SearchX}
        title="Nessun file corrisponde"
        detail="Il filtro guarda solo i file già caricati: apri le cartelle per cercarvi dentro."
      />
    );
  } else {
    body = (
      <FileTree
        rows={rows}
        activePath={activePath}
        selectedPath={selectedPath}
        git={git.index}
        dirty={dirty}
        onPick={pick}
        onKeyAction={applyKey}
      />
    );
  }

  const editor =
    selectedPath === null ? null : (
      <FileEditor
        key={selectedPath}
        workspaceId={workspaceId}
        root={root}
        relPath={selectedPath}
        refreshKey={reloadKey}
        nativePath={nativePathOf(selectedPath)}
        gitState={stateOf(git.index, selectedPath)}
        stored={drafts.get(selectedPath)}
        onModel={keepDraft}
        onBack={wide ? undefined : () => setSelectedPath(null)}
      />
    );
  // Stretto e con un file aperto: solo l'editor, l'albero e' un passo indietro.
  if (stacked && !wide && editor) return <div className="flex min-h-0 flex-1">{editor}</div>;

  return (
    <div className="flex min-h-0 flex-1">
      <div className={cn("flex min-h-0 min-w-0 flex-col", wide ? LIST_COLUMN : "flex-1")}>
        <FileToolbar
          query={query}
          onQueryChange={setQuery}
          showIgnored={showIgnored}
          onShowIgnoredChange={onShowIgnoredChange}
          onRefresh={refresh}
        />
        {git.truncated && (
          <p role="note" className="px-2 py-1 text-[11px] text-status-running">
            Stato git parziale: i file modificati sono troppi per mostrarli tutti.
          </p>
        )}
        {body}
        {activeFolder && (
          <FolderBar
            workspaceId={workspaceId}
            root={root}
            relPath={activeFolder.path}
            nativePath={nativePathOf(activeFolder.path)}
          />
        )}
      </div>
      {wide &&
        (editor ?? (
          <div className="flex min-w-0 flex-1 items-center justify-center">
            <GitNotice
              icon={FileText}
              title="Nessun file scelto"
              detail="Scegli un file dall'albero per aprirlo, modificarlo e salvarlo."
            />
          </div>
        ))}
    </div>
  );
}
