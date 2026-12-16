import { useCallback, useMemo, useSyncExternalStore } from "react";
import { chatKeeper } from "../../app/chatKeeper";
import { sessionChanges } from "../../lib/chatBlocks";
import type { FileChange } from "../../lib/chatBlocks";
import { firstPromptTitle } from "../../lib/chatSession";

export interface ChatSummary {
  /** Titolo dal primo messaggio dell'utente; null se la chat non c'e' o e' vuota. */
  title: string | null;
  /** File modificati nella sessione. */
  files: FileChange[];
}

/**
 * Titolo e modifiche della chat di un tab, senza aprirla: si aggiorna quando la
 * chat (aperta dalla vista Chat) cambia. Per l'intestazione della sessione.
 */
export function useChatSummary(tabId: string): ChatSummary {
  const observe = useCallback((listener: () => void) => chatKeeper.observe(tabId, listener), [tabId]);
  const get = useCallback(() => chatKeeper.get(tabId).chat, [tabId]);
  const chat = useSyncExternalStore(observe, get);
  return useMemo(() => {
    const items = chat.order.flatMap((id) => (chat.byId[id] ? [chat.byId[id]] : []));
    return { title: firstPromptTitle(items), files: sessionChanges(items) };
  }, [chat.order, chat.byId]);
}
