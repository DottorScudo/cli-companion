import { useEffect, useState } from "react";
import type { InputHTMLAttributes, TextareaHTMLAttributes } from "react";
import { Input } from "../ui/input";
import { commitOnBlur } from "../../lib/settingsSave";
import { cn } from "../../lib/utils";

interface CommonProps {
  /** Il valore salvato: la bozza riparte da qui quando cambia. */
  value: string;
  /** Salva il testo; chiamato solo quando si esce dal campo e il testo è cambiato. */
  onCommit: (value: string) => void | Promise<unknown>;
  /** Pulizia del testo prima del confronto e del salvataggio (default: toglie gli spazi ai bordi). */
  normalize?: (text: string) => string;
  /** Motivo per cui il testo non si può salvare; finché c'è, il campo non salva. */
  validate?: (text: string) => string | null;
}

/** Bozza di un campo di testo che salva all'uscita dal campo, solo se è cambiato e valido. */
function useSaveOnBlur({ value, onCommit, normalize, validate }: CommonProps) {
  const [draft, setDraft] = useState(value);
  useEffect(() => setDraft(value), [value]);
  const error = validate?.(draft) ?? null;
  const commit = () => {
    if (error !== null) return;
    const { changed, value: next } = commitOnBlur(draft, value, normalize);
    if (changed) void onCommit(next);
    else setDraft(value);
  };
  return { draft, setDraft, error, commit };
}

type InputProps = CommonProps & Omit<InputHTMLAttributes<HTMLInputElement>, "value" | "onChange" | "onBlur">;

/** Campo di una riga: salva quando esci dal campo (o con Invio). */
export function SaveInput({ value, onCommit, normalize, validate, className, ...rest }: InputProps) {
  const { draft, setDraft, error, commit } = useSaveOnBlur({ value, onCommit, normalize, validate });
  return (
    <div className="min-w-0">
      <Input
        {...rest}
        value={draft}
        onChange={(e) => setDraft(e.target.value)}
        onBlur={commit}
        onKeyDown={(e) => {
          if (e.key === "Enter") e.currentTarget.blur();
        }}
        aria-invalid={error !== null || undefined}
        className={cn("h-8 text-[13px]", className)}
      />
      {error && <p className="mt-1 text-[11px] text-destructive">{error}</p>}
    </div>
  );
}

type AreaProps = CommonProps & Omit<TextareaHTMLAttributes<HTMLTextAreaElement>, "value" | "onChange" | "onBlur">;

/** Area di testo che salva quando esci dal campo. */
export function SaveTextarea({ value, onCommit, normalize, validate, className, ...rest }: AreaProps) {
  const { draft, setDraft, error, commit } = useSaveOnBlur({ value, onCommit, normalize, validate });
  return (
    <div className="min-w-0">
      <textarea
        {...rest}
        value={draft}
        onChange={(e) => setDraft(e.target.value)}
        onBlur={commit}
        aria-invalid={error !== null || undefined}
        className={cn(
          "flex w-full resize-y rounded-md border border-input bg-transparent px-3 py-2 text-[12px] shadow-sm transition-colors placeholder:text-muted-foreground focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring disabled:opacity-50",
          className,
        )}
      />
      {error && <p className="mt-1 text-[11px] text-destructive">{error}</p>}
    </div>
  );
}
