import { useMemo } from "react";
import { useStore } from "../../hooks/useStore";
import type { BoardView } from "../../lib/board";
import { overlayModel } from "../../lib/taskQueue";
import type { OverlayModel } from "../../lib/taskQueue";
import { boardsStore } from "../../stores/boards";

/**
 * La coda del workspace come la mostra l'overlay della chat; `model` è `null` se non lavora e non aspetta
 * nessuno (e finché la coda non è stata caricata): in quel caso l'overlay non c'è.
 */
export function useQueueOverlay(workspaceId: string | null | undefined): {
  board: BoardView | null;
  model: OverlayModel | null;
} {
  const board = useStore(boardsStore, (s) => (workspaceId ? s.boards[workspaceId] : undefined)) ?? null;
  const model = useMemo(() => (board ? overlayModel(board) : null), [board]);
  return { board, model };
}
