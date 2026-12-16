import { Check } from "lucide-react";
import { saveStatusText } from "../../lib/settingsSave";
import { useStore } from "../../hooks/useStore";
import { settingsSaveStore } from "../../stores/settingsSave";
import { cn } from "../../lib/utils";

/**
 * L'unica conferma di salvataggio delle Impostazioni, in cima alla pagina: "Salvataggio…", "Salvato" per un attimo,
 * oppure l'errore dell'ultimo salvataggio. Lo spazio resta riservato, così la pagina non salta.
 */
export default function SaveStatus() {
  const text = useStore(settingsSaveStore, saveStatusText);
  const failed = useStore(settingsSaveStore, (s) => s.error !== null);
  const saved = useStore(settingsSaveStore, (s) => s.saved);
  return (
    <p
      role="status"
      aria-live="polite"
      className={cn(
        "flex min-h-[20px] min-w-0 max-w-[40ch] items-center gap-1 text-[12px] text-muted-foreground",
        failed && "text-destructive",
        saved && "text-status-finished",
      )}
    >
      {saved && <Check className="h-3.5 w-3.5 flex-none" aria-hidden="true" />}
      <span className="min-w-0 truncate" title={text ?? undefined}>
        {text}
      </span>
    </p>
  );
}
