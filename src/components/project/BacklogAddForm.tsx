import { useEffect, useRef, useState } from "react";
import type { FormEvent } from "react";
import { Loader2 } from "lucide-react";
import { Button } from "../ui/button";
import { Input } from "../ui/input";
import { api } from "../../lib/tauri";
import { BACKLOG_KINDS } from "../../lib/project";
import type { BacklogKind } from "../../lib/project";
import { useProjectCommand } from "./useProjectCommand";

/** Limiti del backend (docs/PROJECT.MD, "Limiti"). */
const TITLE_MAX = 120;
const BODY_MAX = 10_000;

const FIELD_CLASS =
  "flex w-full rounded-md border border-input bg-transparent px-3 text-sm shadow-sm transition-colors placeholder:text-muted-foreground focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring disabled:cursor-not-allowed disabled:opacity-50";

interface Props {
  workspaceId: string;
  onDone: () => void;
}

/** Form "Aggiungi" del backlog: titolo, tipo e testo; l'elemento nasce in inbox, con fonte l'utente. */
export default function BacklogAddForm({ workspaceId, onDone }: Props) {
  const [title, setTitle] = useState("");
  const [kind, setKind] = useState<BacklogKind>("idea");
  const [body, setBody] = useState("");
  const { run, busy, error } = useProjectCommand();
  const titleRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    titleRef.current?.focus();
  }, []);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (title.trim() === "") return;
    if (await run(() => api.projectBacklogAdd(workspaceId, kind, title.trim(), body.trim()))) onDone();
  };

  return (
    <form
      aria-label="Nuovo elemento del backlog"
      onSubmit={(e) => void submit(e)}
      onKeyDown={(e) => {
        if (e.key !== "Escape") return;
        e.stopPropagation();
        onDone();
      }}
      className="flex flex-col gap-2 rounded-md border border-border-strong bg-base p-2.5"
    >
      <label className="flex flex-col gap-1 text-xs font-semibold">
        Titolo
        <Input
          ref={titleRef}
          value={title}
          onChange={(e) => setTitle(e.target.value)}
          maxLength={TITLE_MAX}
          required
          disabled={busy}
          placeholder="Cosa c'è da fare o da ricordare"
          className="h-8 text-[13px] font-normal"
        />
      </label>
      <label className="flex flex-col gap-1 text-xs font-semibold">
        Tipo
        <select
          value={kind}
          onChange={(e) => setKind(e.target.value as BacklogKind)}
          disabled={busy}
          className={`${FIELD_CLASS} h-8 py-1 font-normal`}
        >
          {BACKLOG_KINDS.map((k) => (
            <option key={k.id} value={k.id}>
              {k.label}
            </option>
          ))}
        </select>
      </label>
      <label className="flex flex-col gap-1 text-xs font-semibold">
        Testo
        <textarea
          value={body}
          onChange={(e) => setBody(e.target.value)}
          maxLength={BODY_MAX}
          rows={3}
          disabled={busy}
          placeholder="Dettagli, passi per riprodurre, contesto (facoltativo)"
          className={`${FIELD_CLASS} resize-y py-2 text-[13px] font-normal`}
        />
      </label>
      {error && (
        <p role="alert" className="break-words text-[11px] text-destructive">
          {error}
        </p>
      )}
      <div className="flex justify-end gap-2">
        <Button
          type="button"
          variant="outline"
          size="sm"
          disabled={busy}
          onClick={onDone}
          className="h-8 bg-transparent"
        >
          Annulla
        </Button>
        <Button type="submit" size="sm" disabled={busy || title.trim() === ""} className="h-8 gap-1.5">
          {busy && <Loader2 className="h-3 w-3 animate-spin motion-reduce:animate-none" aria-hidden="true" />}
          Aggiungi
        </Button>
      </div>
    </form>
  );
}
