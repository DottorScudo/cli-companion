import { useState } from "react";
import { ChevronDown, ChevronUp, FileDiff, Undo2 } from "lucide-react";
import type { FileChange } from "../../lib/chatBlocks";
import { Button } from "../ui/button";

/** File mostrati prima di "Mostra altri N file". */
const SHOWN = 3;

interface Props {
  files: FileChange[];
  added: number;
  removed: number;
  /** Apre la vista delle modifiche; assente = il bottone non c'e'. */
  onShowChanges?: () => void;
  /** Apre un file della scheda nel pannello della sessione; assente = i nomi non sono pulsanti. */
  onOpenFile?: (path: string) => void;
  /** Annulla le modifiche del turno, se l'agente lo consente; assente = nascosto. */
  onUndo?: () => void;
}

function splitPath(path: string): [string, string] {
  const cut = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  return cut < 0 ? ["", path] : [path.slice(0, cut + 1), path.slice(cut + 1)];
}

/** Scheda dei file modificati in un turno, con le righe aggiunte e tolte. */
export default function ChatFilesCard({ files, added, removed, onShowChanges, onOpenFile, onUndo }: Props) {
  const [all, setAll] = useState(false);
  const shown = all ? files : files.slice(0, SHOWN);
  const hidden = files.length - SHOWN;
  return (
    <div className="overflow-hidden rounded-xl border border-border-strong bg-base">
      <div className="flex items-center gap-3 py-[11px] pl-[13px] pr-3">
        <span className="grid h-[34px] w-[34px] flex-none place-items-center rounded-[9px] bg-surface-2">
          <FileDiff className="h-3.5 w-3.5" aria-hidden="true" />
        </span>
        <div className="min-w-0">
          <b className="block font-medium">
            {files.length === 1 ? "1 file modificato" : `${files.length} file modificati`}
          </b>
          <span className="font-mono text-xs">
            <span className="text-status-finished">+{added}</span> <span className="text-destructive">−{removed}</span>
          </span>
        </div>
        <span className="ml-auto flex items-center gap-1.5">
          {onUndo && (
            <Button variant="ghost" size="sm" onClick={onUndo}>
              Annulla <Undo2 aria-hidden="true" />
            </Button>
          )}
          {onShowChanges && (
            <Button variant="outline" size="sm" onClick={onShowChanges}>
              Visualizza modifiche
            </Button>
          )}
        </span>
      </div>
      <ul className="m-0 list-none p-0">
        {shown.map((f) => {
          const [dir, name] = splitPath(f.path);
          return (
            <li
              key={f.path}
              title={f.path}
              className="flex justify-between gap-3 border-t px-[13px] py-2 font-mono text-xs"
            >
              {onOpenFile ? (
                <button
                  type="button"
                  onClick={() => onOpenFile(f.path)}
                  title={`Apri ${f.path}`}
                  className="min-w-0 truncate rounded-sm bg-transparent p-0 text-left font-mono text-xs text-faint hover:underline focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
                >
                  {dir}
                  <b className="font-normal text-foreground">{name}</b>
                </button>
              ) : (
                <span className="min-w-0 truncate text-faint">
                  {dir}
                  <b className="font-normal text-foreground">{name}</b>
                </span>
              )}
              <span className="whitespace-nowrap">
                <span className="text-status-finished">+{f.added}</span>{" "}
                <span className="text-destructive">−{f.removed}</span>
              </span>
            </li>
          );
        })}
      </ul>
      {hidden > 0 && (
        <button
          type="button"
          onClick={() => setAll((v) => !v)}
          aria-expanded={all}
          className="flex w-full items-center gap-1.5 border-t px-[13px] py-[9px] text-left text-text-secondary hover:bg-surface focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-inset focus-visible:ring-ring"
        >
          {all ? "Mostra meno" : `Mostra altri ${hidden} file`}
          {all ? (
            <ChevronUp className="h-3.5 w-3.5" aria-hidden="true" />
          ) : (
            <ChevronDown className="h-3.5 w-3.5" aria-hidden="true" />
          )}
        </button>
      )}
    </div>
  );
}
