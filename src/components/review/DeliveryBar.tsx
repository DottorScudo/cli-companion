import { useState } from "react";
import { Loader2 } from "lucide-react";
import type { FilesRoot } from "../../bindings/FilesRoot";
import { errorMessage, report } from "../../lib/errors";
import { openExternal } from "../../lib/openExternal";
import { defaultCommitMessage, deliveryBusy, deliveryDone, pullRequestBody } from "../../lib/reviewPanel";
import type { DeliveryStep } from "../../lib/reviewPanel";
import { api } from "../../lib/tauri";
import { Button } from "../ui/button";
import { Input } from "../ui/input";

interface DeliveryBarProps {
  workspaceId: string;
  root: FilesRoot;
  /** I file da consegnare, relativi alla radice. */
  paths: string[];
  /** File modificati fuori dal repository: non si consegnano da qui. */
  outside: number;
  /** Titolo della sessione: il messaggio di commit parte da quello. */
  title: string;
  /** La radice e' un repository git. */
  isRepo: boolean;
}

interface Result {
  ok: boolean;
  text: string;
  /** Indirizzo della pull request appena aperta. */
  url?: string;
}

/**
 * Consegna delle modifiche della sessione: messaggio, "Commit e push" (solo i file della sessione, poi il
 * push del branch) e "Apri pull request" (push, poi `gh pr create`). Gli errori restano sotto i pulsanti.
 */
export default function DeliveryBar({ workspaceId, root, paths, outside, title, isRepo }: DeliveryBarProps) {
  const [message, setMessage] = useState(() => defaultCommitMessage(title));
  const [busy, setBusy] = useState<DeliveryStep | null>(null);
  const [result, setResult] = useState<Result | null>(null);
  const idle = busy === null;
  const ready = idle && isRepo && paths.length > 0 && message.trim() !== "";

  const commitAndPush = async () => {
    setResult(null);
    let commit: string | null = null;
    try {
      setBusy("commit");
      commit = await api.gitCommit(workspaceId, root, paths, message);
      setBusy("push");
      await api.gitPush(workspaceId, root);
      setResult({ ok: true, text: deliveryDone("commit", commit) });
    } catch (e) {
      report("consegna delle modifiche", e);
      const prefix = commit === null ? "" : `Il commit ${commit} è stato creato, ma il push non è riuscito. `;
      setResult({ ok: false, text: `${prefix}${errorMessage(e)}` });
    } finally {
      setBusy(null);
    }
  };

  const openPullRequest = async () => {
    setResult(null);
    try {
      setBusy("push");
      await api.gitPush(workspaceId, root);
      setBusy("pr");
      const url = await api.gitPrCreate(workspaceId, root, message, pullRequestBody(paths));
      setResult({ ok: true, text: deliveryDone("pr", ""), url });
    } catch (e) {
      report("apertura della pull request", e);
      setResult({ ok: false, text: errorMessage(e) });
    } finally {
      setBusy(null);
    }
  };

  return (
    <div className="flex flex-shrink-0 flex-col gap-2 border-t p-2.5">
      <Input
        aria-label="Messaggio del commit"
        placeholder="Messaggio del commit"
        value={message}
        disabled={!idle}
        onChange={(e) => setMessage(e.target.value)}
        className="h-8 text-xs"
      />
      <div className="flex flex-wrap items-center gap-2">
        <Button size="sm" disabled={!ready} onClick={() => void commitAndPush()}>
          Commit e push
        </Button>
        <Button size="sm" variant="outline" disabled={!ready} onClick={() => void openPullRequest()}>
          Apri pull request
        </Button>
        {busy !== null && (
          <span role="status" className="flex items-center gap-1.5 text-xs text-muted-foreground">
            <Loader2 className="h-3.5 w-3.5 animate-spin motion-reduce:animate-none" aria-hidden="true" />
            {deliveryBusy(busy)}
          </span>
        )}
      </div>
      {!isRepo && <p className="m-0 text-xs text-muted-foreground">Questa cartella non è un repository Git.</p>}
      {isRepo && outside > 0 && (
        <p className="m-0 text-xs text-muted-foreground">
          {outside === 1
            ? "1 file modificato è fuori da questo repository: non viene consegnato."
            : `${outside} file modificati sono fuori da questo repository: non vengono consegnati.`}
        </p>
      )}
      {result && (
        <p
          role={result.ok ? "status" : "alert"}
          className={`m-0 break-words text-xs ${result.ok ? "text-status-finished" : "text-destructive"}`}
        >
          {result.text}
          {result.url && (
            <>
              {" "}
              <button
                type="button"
                onClick={() => openExternal(result.url as string)}
                className="rounded-sm bg-transparent p-0 text-xs text-primary underline focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
              >
                Apri su GitHub
              </button>
            </>
          )}
        </p>
      )}
    </div>
  );
}
