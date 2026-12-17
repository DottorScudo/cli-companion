import { cn } from "../../lib/utils";

/** Contatore ambra di ciò che aspetta l'utente (nascosto se zero). */
export default function WaitCount({ count, className }: { count: number; className?: string }) {
  if (count === 0) return null;
  return (
    <span
      title={count === 1 ? "1 cosa aspetta te" : `${count} cose aspettano te`}
      className={cn(
        "grid h-[18px] min-w-[18px] flex-shrink-0 place-items-center rounded-full bg-status-attention/20 px-[5px] font-mono text-[11px] font-medium text-status-attention",
        className,
      )}
    >
      {count}
    </span>
  );
}
