import { createContext, useContext } from "react";

/**
 * Come un task si collega al suo obiettivo: il titolo da mostrare nel chip e l'apertura dell'obiettivo nella vista
 * Progetto. Il Tasks Manager lo fornisce solo con il Progetto acceso: senza, `useGoalLinks` è null e nessun chip
 * compare (l'interfaccia resta quella di sempre).
 */
export interface GoalLinks {
  titleOf: (goalId: string) => string;
  open: (goalId: string) => void;
}

export const GoalLinksContext = createContext<GoalLinks | null>(null);

export function useGoalLinks(): GoalLinks | null {
  return useContext(GoalLinksContext);
}
