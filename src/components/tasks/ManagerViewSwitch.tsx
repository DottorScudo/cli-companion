import type { ManagerView } from "../../lib/taskViews";
import { cn } from "../../lib/utils";

interface Props {
  /** Le viste disponibili (`availableViews`): "Progetto" c'è solo con il Progetto acceso. */
  views: readonly { id: ManagerView; label: string }[];
  view: ManagerView;
  onView: (view: ManagerView) => void;
  /** Cose in attesa per vista (le proposte del progetto): un contatore accanto al nome. */
  pending?: Partial<Record<ManagerView, number>>;
}

/** Selettore delle viste: Kanban | Lista | Dipendenze, più Progetto quando è acceso. */
export default function ManagerViewSwitch({ views, view, onView, pending = {} }: Props) {
  return (
    <nav aria-label="Viste" className="flex gap-0.5 rounded-lg border bg-surface p-[3px]">
      {views.map((v) => (
        <button
          key={v.id}
          type="button"
          aria-pressed={view === v.id}
          onClick={() => onView(v.id)}
          className={cn(
            "h-7 rounded-md px-3 text-[13px] transition-colors focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring",
            view === v.id ? "bg-surface-2 font-medium text-foreground" : "text-text-secondary hover:text-foreground",
          )}
        >
          {v.label}
          {(pending[v.id] ?? 0) > 0 && (
            <span
              className="ml-1.5 rounded-full bg-primary px-1.5 py-px font-mono text-[10px] font-semibold text-primary-foreground"
              aria-label={`${pending[v.id]} in attesa`}
            >
              {pending[v.id]}
            </span>
          )}
        </button>
      ))}
    </nav>
  );
}
