import { Button } from "../ui/button";
import { envState } from "../../lib/integrations";
import { useStore } from "../../hooks/useStore";
import { configStore } from "../../stores/config";
import { uiStore } from "../../stores/ui";
import UpdateCheck from "../UpdateCheck";
import { Pill, SettingRow } from "./shared";

/** App › Aggiornamenti: la versione dell'app e i pacchetti degli agenti negli ambienti. */
export default function UpdatesPage() {
  const integrations = useStore(configStore, (s) => s.integrations);
  const outdated = integrations
    .filter((i) => i.enabled)
    .reduce((n, i) => n + i.envs.filter((env) => envState(env) === "outdated").length, 0);

  return (
    <div className="flex flex-col">
      <div className="border-b pb-4">
        <UpdateCheck />
      </div>
      <SettingRow
        title="Plugin degli agenti"
        help={
          outdated === 0
            ? "Le integrazioni degli agenti sono aggiornate."
            : `${outdated === 1 ? "Un ambiente ha" : `${outdated} ambienti hanno`} un pacchetto da aggiornare: si fa dalla pagina Agenti.`
        }
      >
        {outdated === 0 ? (
          <Pill tone="ok">Aggiornati</Pill>
        ) : (
          <Button size="sm" variant="outline" onClick={() => uiStore.openSettings("agents")}>
            Vai ad Agenti
          </Button>
        )}
      </SettingRow>
    </div>
  );
}
