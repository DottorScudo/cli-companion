import { useState } from "react";
import { Loader2 } from "lucide-react";
import { Button } from "../ui/button";
import { api } from "../../lib/tauri";
import { errorMessage } from "../../lib/errors";
import { SettingRow } from "./shared";

/** Agenti › Avanzate › Notifiche: prova della notifica, attraverso lo stesso canale degli hook degli agenti. */
export default function NotifyTestRow() {
  const [testing, setTesting] = useState(false);
  const [testLog, setTestLog] = useState<string | null>(null);
  const [testError, setTestError] = useState<string | null>(null);

  const test = async () => {
    setTesting(true);
    setTestError(null);
    setTestLog(null);
    try {
      setTestLog(await api.testAgentNotify());
    } catch (e) {
      setTestError(errorMessage(e));
    } finally {
      setTesting(false);
    }
  };

  return (
    <SettingRow
      title="Notifiche"
      help="Quando un agente ha finito o aspetta te e la finestra non è in primo piano. Prova: invia una notifica di prova da ogni agente e suona il suono di fine lavoro (si cambia in Generale › Suoni)."
    >
      <Button size="sm" variant="outline" disabled={testing} onClick={() => void test()}>
        {testing && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
        Prova
      </Button>
      {testLog && (
        <pre className="max-h-32 w-full overflow-auto whitespace-pre-wrap rounded-lg border bg-muted/50 p-2.5 font-mono text-[11px]">
          {testLog}
        </pre>
      )}
      {testError && <p className="w-full whitespace-pre-wrap text-xs text-destructive">{testError}</p>}
    </SettingRow>
  );
}
