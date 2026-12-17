import { useEffect, useRef, useState } from "react";
import type { InputHTMLAttributes, TextareaHTMLAttributes } from "react";
import { Input } from "../ui/input";
import { commitOnBlur, reconcileField } from "../../lib/settingsSave";
import { cn } from "../../lib/utils";

interface CommonProps {
  /** Il valore salvato: la bozza lo segue quando cambia, a meno che l'utente non stia scrivendo. */
  value: string;
  /** Salva il testo (`true` se riuscito); chiamato solo quando si esce dal campo e il testo è cambiato. */
  onCommit: (value: string) => Promise<boolean>;
  /** Pulizia del testo prima del confronto e del salvataggio (default: toglie gli spazi ai bordi). */
  normalize?: (text: string) => string;
  /** Motivo per cui il testo non si può salvare; finché c'è, il campo non salva. */
  validate?: (text: string) => string | null;
}

/**
 * Bozza di un campo di testo che salva all'uscita dal campo, solo se è cambiato e valido. Se il salvataggio
 * fallisce il campo torna al valore salvato, come gli interruttori: l'errore resta nella conferma in cima alla pagina.
 */
function useSaveOnBlur({ value, onCommit, normalize, validate }: CommonProps) {
  const [draft, setDraft] = useState(value);
  const savedRef = useRef(value);
  // L'ultimo testo mandato a salvare: finché la bozza è ancora quello, non la si sta scrivendo.
  const submittedRef = useRef<string | null>(null);
  // Il salvato cambia (un salvataggio è tornato, o è cambiato altrove): la bozza lo segue solo se non la si sta
  // scrivendo, così i caratteri battuti mentre il salvataggio era in corso non spariscono (e un testo che il
  // backend ha normalizzato torna com'è stato salvato).
  useEffect(() => {
    const before = savedRef.current;
    savedRef.current = value;
    setDraft((d) => reconcileField(d, d === submittedRef.current ? d : before, value));
  }, [value]);
  const error = validate?.(draft) ?? null;
  const commit = () => {
    if (error !== null) return;
    const { changed, value: next } = commitOnBlur(draft, value, normalize);
    if (!changed) {
      setDraft(value);
      return;
    }
    setDraft(next);
    submittedRef.current = next;
    void onCommit(next).then((saved) => {
      if (saved) return;
      submittedRef.current = null;
      setDraft((d) => (d === next ? savedRef.current : d));
    });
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
