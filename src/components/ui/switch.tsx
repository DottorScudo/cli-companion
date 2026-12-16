import { cn } from "@/lib/utils";

interface Props {
  checked: boolean;
  onCheckedChange: (checked: boolean) => void;
  /** Nome accessibile (l'interruttore non ha testo). */
  label: string;
  disabled?: boolean;
  className?: string;
}

/** Interruttore acceso/spento: salva al cambio, senza bottone Salva. */
export function Switch({ checked, onCheckedChange, label, disabled, className }: Props) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      onClick={() => onCheckedChange(!checked)}
      className={cn(
        "relative inline-flex h-[18px] w-8 flex-none items-center rounded-full bg-border-strong transition-colors focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring disabled:cursor-not-allowed disabled:opacity-50 aria-checked:bg-primary",
        className,
      )}
    >
      <span
        aria-hidden="true"
        className={cn(
          "pointer-events-none block h-3.5 w-3.5 rounded-full transition-transform",
          checked ? "translate-x-[16px] bg-background" : "translate-x-[2px] bg-text-secondary",
        )}
      />
    </button>
  );
}
