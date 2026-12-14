import type { KeyboardEvent, MouseEvent } from "react";
import { Target } from "lucide-react";
import { useGoalLinks } from "./goalLinks";
import { cn } from "../../lib/utils";

const CHIP_CLASS =
  "inline-flex min-w-0 max-w-[14rem] flex-shrink-0 cursor-pointer items-center gap-1 rounded border border-primary/40 bg-primary/10 px-1.5 py-px font-medium text-primary transition-colors hover:bg-primary/20 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring";

interface Props {
  /** L'obiettivo del task (`task.goal`); assente = niente chip. */
  goal: string | undefined;
  /**
   * Dentro un altro controllo (scheda del Kanban, riga della Lista, che sono bottoni): un bottone dentro un
   * bottone non è valido, quindi il chip diventa un collegamento raggiungibile da tastiera che non fa passare il
   * clic al controllo che lo contiene.
   */
  nested?: boolean;
  className?: string;
}

/** Chip dell'obiettivo di un task: titolo dell'obiettivo, il clic porta a lui nella vista Progetto. */
export default function GoalChip({ goal, nested = false, className }: Props) {
  const links = useGoalLinks();
  if (!goal || !links) return null;
  const title = links.titleOf(goal);
  const label = `Obiettivo: ${title}`;
  const content = (
    <>
      <Target className="h-3 w-3 flex-shrink-0" aria-hidden="true" />
      <span className="truncate">{title}</span>
    </>
  );
  const open = () => links.open(goal);

  if (!nested) {
    return (
      <button type="button" title={label} aria-label={label} onClick={open} className={cn(CHIP_CLASS, className)}>
        {content}
      </button>
    );
  }
  const onClick = (e: MouseEvent) => {
    e.stopPropagation();
    open();
  };
  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key !== "Enter" && e.key !== " ") return;
    e.preventDefault();
    e.stopPropagation();
    open();
  };
  return (
    <span
      role="link"
      tabIndex={0}
      title={label}
      aria-label={label}
      onClick={onClick}
      onKeyDown={onKeyDown}
      className={cn(CHIP_CLASS, className)}
    >
      {content}
    </span>
  );
}
