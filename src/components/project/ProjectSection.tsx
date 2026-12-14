import { useId } from "react";
import type { ReactNode } from "react";

interface Props {
  title: string;
  /** Contatore accanto al titolo ("3", "2 di 5"). */
  count?: string | number;
  /** Azione a destra del titolo (es. "Aggiungi"). */
  action?: ReactNode;
  children: ReactNode;
}

/** Sezione della vista Progetto: titolo con contatore, azione facoltativa e contenuto. */
export default function ProjectSection({ title, count, action, children }: Props) {
  const headingId = useId();
  return (
    <section
      aria-labelledby={headingId}
      className="flex min-w-0 flex-col gap-2.5 rounded-[10px] border bg-surface p-3.5"
    >
      <div className="flex items-center gap-2">
        <h2 id={headingId} className="text-[11px] font-medium uppercase tracking-[0.08em] text-muted-foreground">
          {title}
        </h2>
        {count !== undefined && <span className="font-mono text-[11px] text-muted-foreground">{count}</span>}
        {action && <div className="ml-auto flex items-center gap-1.5">{action}</div>}
      </div>
      {children}
    </section>
  );
}
