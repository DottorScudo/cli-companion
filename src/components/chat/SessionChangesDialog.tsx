import { useState } from "react";
import type { FileChange } from "../../lib/chatBlocks";
import { cn } from "../../lib/utils";
import DiffView from "../git/DiffView";
import { Dialog, DialogBody, DialogContent, DialogDescription, DialogHeader, DialogTitle } from "../ui/dialog";

interface Props {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: string;
  files: FileChange[];
}

/**
 * Le modifiche della sessione (fase 4a): i file cambiati dagli strumenti
 * dell'agente, con i loro diff. Nella fase 5 il posto e' il pannello destro;
 * la chat e l'intestazione lo aprono con la stessa callback.
 */
export default function SessionChangesDialog({ open, onOpenChange, title, files }: Props) {
  const [selected, setSelected] = useState(0);
  const current = files[Math.min(selected, files.length - 1)];
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-[min(1100px,92vw)]">
        <DialogHeader>
          <DialogTitle>Modifiche della sessione</DialogTitle>
          <DialogDescription>
            {title} · {files.length === 1 ? "1 file modificato" : `${files.length} file modificati`}
          </DialogDescription>
        </DialogHeader>
        <DialogBody className="max-h-[70vh] min-h-0 flex-row gap-3 max-md:flex-col">
          {files.length === 0 ? (
            <p className="text-sm text-muted-foreground">Nessuna modifica in questa sessione.</p>
          ) : (
            <>
              <ul className="m-0 flex w-64 flex-none list-none flex-col gap-px overflow-y-auto p-0 max-md:max-h-40 max-md:w-full">
                {files.map((f, i) => (
                  <li key={f.path}>
                    <button
                      type="button"
                      title={f.path}
                      aria-current={current === f}
                      onClick={() => setSelected(i)}
                      className={cn(
                        "flex w-full items-center justify-between gap-2 rounded px-2 py-1 text-left font-mono text-[11.5px] hover:bg-surface-2 focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring",
                        current === f && "bg-surface-2",
                      )}
                    >
                      <span className="min-w-0 truncate">{f.path}</span>
                      <span className="flex-none">
                        <span className="text-status-finished">+{f.added}</span>{" "}
                        <span className="text-destructive">−{f.removed}</span>
                      </span>
                    </button>
                  </li>
                ))}
              </ul>
              {current && (
                <div className="flex min-w-0 flex-1 flex-col gap-2 overflow-y-auto">
                  {current.patches.map((patch, i) => (
                    <DiffView key={i} diff={patch.patch} truncated={patch.truncated} />
                  ))}
                </div>
              )}
            </>
          )}
        </DialogBody>
      </DialogContent>
    </Dialog>
  );
}
