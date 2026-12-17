import { ArrowLeft, Check, Code2, Copy, FileQuestion, FileWarning, FolderSearch } from "lucide-react";
import type { FilesGitState } from "../../bindings/FilesGitState";
import type { FilesRoot } from "../../bindings/FilesRoot";
import { openInEditor } from "../../app/actions/workspaces";
import { useCopyToClipboard } from "../../hooks/useCopyToClipboard";
import { CONFLICT_MESSAGE, footerParts, isDirty, readOnlyNotice } from "../../lib/editorModel";
import type { EditorModel } from "../../lib/editorModel";
import { languageOf } from "../../lib/editorLanguage";
import { report } from "../../lib/errors";
import { modifiedByAgent } from "../../lib/fileGit";
import { breadcrumbSegments } from "../../lib/filePaths";
import { formatSize } from "../../lib/filePreview";
import { EDITOR_LABEL, REVEAL_LABEL } from "../../lib/platform";
import { workspaceRelative } from "../../lib/reviewPanel";
import { api } from "../../lib/tauri";
import FileGitBadge from "../files/FileGitBadge";
import GitNotice, { GitLoading } from "../git/GitNotice";
import { cn } from "@/lib/utils";
import PanelHeaderButton from "../tasks/PanelHeaderButton";
import CodeEditor from "./CodeEditor";
import { useEditorFile } from "./useEditorFile";

const HEADER_BUTTON =
  "inline-flex h-6 flex-shrink-0 items-center gap-1.5 rounded-md border border-border-strong bg-surface px-2 text-xs transition-colors hover:bg-surface-2 focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring disabled:pointer-events-none disabled:opacity-50";

interface FileEditorProps {
  workspaceId: string;
  root: FilesRoot;
  /** Percorso del file relativo alla radice, con `/`. */
  relPath: string;
  /** Il percorso assoluto nativo del file: e' quello che si copia. */
  nativePath: string;
  /** Cambia quando l'utente aggiorna l'albero: un file senza modifiche non salvate si rilegge. */
  refreshKey: number;
  /** Lo stato git del file (badge). */
  gitState: FilesGitState | null;
  /** Modello di questo file con una bozza gia' aperta in precedenza. */
  stored?: EditorModel;
  /** Ogni nuovo modello del file: chi lo tiene conserva le bozze e scarta il resto. */
  onModel: (relPath: string, model: EditorModel) => void;
  /** Pannello stretto: torna all'elenco dei file. */
  onBack?: () => void;
}

/** Il file non ha un testo da mostrare: binario o troppo grande. */
function Unreadable({ model }: { model: EditorModel }) {
  return model.readOnly === "binary" ? (
    <GitNotice
      icon={FileQuestion}
      title="File binario"
      detail={`Nessuna anteprima per un file binario (${formatSize(model.size)}).`}
    />
  ) : (
    <GitNotice
      icon={FileQuestion}
      title="File troppo grande"
      detail={`Il file pesa ${formatSize(model.size)}: troppo per aprirlo qui.`}
    />
  );
}

/**
 * L'editor di un file, lo stesso nel pannello della sessione e nella sezione Codice: percorso con il
 * pallino "modificato", Annulla e Salva (Ctrl+S nell'editor), conflitto se il file e' cambiato su disco,
 * sola lettura per i file non UTF-8, e il piede con linguaggio, codifica, fine riga e righe.
 * Da usare con `key={relPath}`.
 */
export default function FileEditor({
  workspaceId,
  root,
  relPath,
  nativePath,
  refreshKey,
  gitState,
  stored,
  onModel,
  onBack,
}: FileEditorProps) {
  const file = useEditorFile(workspaceId, root, relPath, refreshKey, stored, (model) => onModel(relPath, model));
  const { copied, copy } = useCopyToClipboard("copia del percorso negli appunti");
  const crumbs = breadcrumbSegments(relPath);
  const name = crumbs[crumbs.length - 1]?.name ?? relPath;
  const folder = crumbs.slice(0, -1).map((c) => `${c.name}/`);
  const language = languageOf(relPath);
  const model = file.state.status === "ready" ? file.state.model : null;
  const dirty = model !== null && isDirty(model);
  const editorPath = workspaceRelative(root, relPath);

  const reveal = () => {
    api
      .filesOpen(workspaceId, root, relPath, "reveal")
      .catch((e: unknown) => report("apertura della cartella", e, { notify: true }));
  };

  let body;
  if (file.state.status === "loading") {
    body = <GitLoading label="Caricamento del file…" />;
  } else if (file.state.status === "error") {
    body = <GitNotice error icon={FileWarning} title="Impossibile leggere il file" detail={file.state.message} />;
  } else if (file.state.model.readOnly === "binary" || file.state.model.readOnly === "too-large") {
    body = <Unreadable model={file.state.model} />;
  } else {
    const current = file.state.model;
    body = (
      <CodeEditor
        value={current.draft}
        language={language.id}
        readOnly={current.readOnly !== null}
        label={`Contenuto di ${relPath}`}
        onChange={file.change}
        onSave={file.save}
      />
    );
  }

  const notice = model ? readOnlyNotice(model.readOnly) : null;

  return (
    <div role="region" aria-label={`Editor di ${name}`} className="flex min-h-0 min-w-0 flex-1 flex-col">
      <div className="flex flex-shrink-0 items-center gap-1.5 border-b px-2.5 py-1.5">
        {onBack && <PanelHeaderButton icon={ArrowLeft} label="Torna all'elenco dei file" onClick={onBack} />}
        {dirty && (
          <span
            role="img"
            aria-label="Modifiche non salvate"
            title="Modifiche non salvate"
            className="h-[7px] w-[7px] flex-shrink-0 rounded-full bg-foreground"
          />
        )}
        <nav aria-label="Percorso del file" title={relPath} className="min-w-0 flex-1 truncate font-mono text-xs">
          <span className="text-muted-foreground">{folder.join("")}</span>
          <b className="font-semibold text-foreground">{name}</b>
        </nav>
        {gitState && <FileGitBadge state={gitState} />}
        {modifiedByAgent(root, gitState) && (
          <span className="flex-shrink-0 rounded-full border border-border-strong bg-surface px-2 py-px text-[10.5px] text-text-secondary max-sm:hidden">
            modificato dall&apos;agente
          </span>
        )}
        {dirty && (
          <>
            <button
              type="button"
              onClick={file.undo}
              className={cn(HEADER_BUTTON, "border-transparent bg-transparent")}
            >
              Annulla
            </button>
            <button type="button" onClick={file.save} disabled={file.saving} className={HEADER_BUTTON}>
              Salva
              <kbd className="font-mono text-[10px] text-faint">Ctrl S</kbd>
            </button>
          </>
        )}
        <PanelHeaderButton
          icon={copied ? Check : Copy}
          iconClassName={copied ? "text-status-finished" : undefined}
          label={copied ? "Percorso copiato" : "Copia percorso"}
          title={`Copia il percorso (${nativePath})`}
          onClick={() => copy(nativePath)}
        />
        {editorPath !== null && (
          <PanelHeaderButton
            icon={Code2}
            label={`Apri in ${EDITOR_LABEL}`}
            onClick={() => openInEditor(workspaceId, editorPath)}
          />
        )}
        <PanelHeaderButton icon={FolderSearch} label={REVEAL_LABEL} onClick={reveal} />
      </div>
      {model?.conflict && (
        <div
          role="alert"
          className="flex flex-shrink-0 flex-wrap items-center gap-2 border-b bg-status-attention/10 px-2.5 py-1.5 text-xs"
        >
          <span className="min-w-0 flex-1">{CONFLICT_MESSAGE}</span>
          <button type="button" onClick={file.reload} className={HEADER_BUTTON}>
            Ricarica
          </button>
          <button type="button" onClick={file.save} disabled={file.saving} className={HEADER_BUTTON}>
            Sovrascrivi
          </button>
        </div>
      )}
      {notice && (
        <p role="note" className="flex-shrink-0 border-b bg-surface px-2.5 py-1.5 text-xs text-status-attention">
          {notice}
        </p>
      )}
      {body}
      {model && model.readOnly !== "binary" && model.readOnly !== "too-large" && (
        <div className="flex flex-shrink-0 items-center gap-3 border-t px-2.5 py-1 font-mono text-[10.5px] text-faint">
          {footerParts(model, language.label).map((part, i) => (
            <span key={i}>{part}</span>
          ))}
          {file.saving && <span className="ml-auto">Salvataggio…</span>}
        </div>
      )}
    </div>
  );
}
