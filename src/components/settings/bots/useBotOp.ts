import { useCallback, useState } from "react";
import { setBotSettings } from "../../../app/actions/settings";
import { BOTS_SAVE_KEY, trackSave } from "../../../app/actions/settingsSave";
import { errorMessage } from "../../../lib/errors";
import type { BotSettings } from "../../../lib/tauri";

/**
 * Operazione sui ruoli: il backend restituisce le impostazioni salvate, che finiscono nello
 * store; l'esito va nella conferma unica. In caso di errore lo stato resta quello di prima e il
 * messaggio è anche in `error`, per mostrarlo accanto al campo che riguarda.
 */
export function useBotOp() {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const run = useCallback(async (op: () => Promise<BotSettings>): Promise<boolean> => {
    setError(null);
    setBusy(true);
    const ok = await trackSave(
      "salvataggio dei ruoli",
      async () => {
        try {
          setBotSettings(await op());
        } catch (e) {
          setError(errorMessage(e));
          throw e;
        }
      },
      BOTS_SAVE_KEY,
    );
    setBusy(false);
    return ok;
  }, []);

  return { busy, error, setError, run };
}
