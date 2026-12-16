import { useMemo, useState } from "react";
import { Trash2 } from "lucide-react";
import { Button } from "../ui/button";
import { Input } from "../ui/input";
import { api } from "../../lib/tauri";
import type { Launch, Workspace } from "../../lib/tauri";
import { useStore } from "../../hooks/useStore";
import { botLaunchesFor, configStore } from "../../stores/config";
import { workspacesStore } from "../../stores/workspaces";
import {
  LAUNCH_COMMAND_MAX,
  LAUNCH_NAME_MAX,
  SHELL_LAUNCH_ID,
  sanitizeLaunchCommand,
  unavailableDefaultLaunch,
} from "../../lib/launch";
import { SaveInput } from "./SaveFields";
import { SettingRow, SettingsGroup, rowSelectClass, useWorkspaceOp } from "./shared";
import DefaultLaunchOptions from "./DefaultLaunchOptions";
import UnavailableLaunchNotice from "./UnavailableLaunchNotice";

interface Props {
  workspace: Workspace;
}

const requiredText = (what: string) => (text: string) => (text.trim() === "" ? `${what} non può essere vuoto.` : null);

/** Un avvio personalizzato: nome e comando si salvano all'uscita dal campo; il cestino lo elimina. */
function LaunchRow({ workspace, launch }: { workspace: Workspace; launch: Launch }) {
  const { run } = useWorkspaceOp(workspace.id);
  // Nome e comando si salvano insieme: l'altro campo si rilegge dallo store quando tocca a questo salvataggio,
  // così una modifica appena fatta all'altro campo non viene sovrascritta.
  const latest = () => workspacesStore.get(workspace.id)?.launches.find((l) => l.id === launch.id) ?? launch;
  return (
    <div className="flex flex-wrap items-start gap-2 border-b py-3 last:border-b-0">
      <div className="w-44 min-w-0 flex-none">
        <SaveInput
          aria-label={`Nome dell’avvio ${launch.name}`}
          value={launch.name}
          maxLength={LAUNCH_NAME_MAX}
          validate={requiredText("Il nome")}
          onCommit={(name) => run(() => api.updateLaunch(workspace.id, launch.id, name, latest().command))}
        />
      </div>
      <div className="min-w-[14rem] flex-1">
        <SaveInput
          aria-label={`Comando dell’avvio ${launch.name}`}
          value={launch.command}
          maxLength={LAUNCH_COMMAND_MAX}
          normalize={sanitizeLaunchCommand}
          validate={requiredText("Il comando")}
          onCommit={(command) => run(() => api.updateLaunch(workspace.id, launch.id, latest().name, command))}
          className="font-mono text-[12px]"
        />
      </div>
      <Button
        size="icon"
        variant="ghost"
        className="h-8 w-8"
        title="Elimina"
        aria-label={`Elimina l’avvio ${launch.name}`}
        onClick={() => void run(() => api.removeLaunch(workspace.id, launch.id))}
      >
        <Trash2 />
      </Button>
    </div>
  );
}

/** Workspace › Sessioni: l'avvio predefinito di “Nuova sessione” (un solo controllo) e gli avvii personalizzati. */
export default function SessionsPage({ workspace }: Props) {
  const builtins = useStore(configStore, (s) => s.builtinLaunches);
  const bots = useStore(configStore, (s) => botLaunchesFor(s, workspace));
  const shared = useMemo(() => [...builtins, ...bots], [builtins, bots]);
  const globalLaunch = useStore(configStore, (s) => s.globalLaunch);
  const { run } = useWorkspaceOp(workspace.id);

  // Form di aggiunta: è un'azione (“Aggiungi”), non una modifica da salvare.
  const [newName, setNewName] = useState("");
  const [newCommand, setNewCommand] = useState("");

  const own = workspace.default_launch ?? null;
  // Il valore del select: un id stantio equivale a "eredita".
  const known = [SHELL_LAUNCH_ID, ...shared.map((b) => b.id), ...workspace.launches.map((l) => l.id)];
  const selectValue = own !== null && known.includes(own) ? own : "";
  const inherited = shared.find((b) => b.id === globalLaunch);
  const unavailable = unavailableDefaultLaunch(workspace, shared, globalLaunch);

  const canAdd = newName.trim() !== "" && sanitizeLaunchCommand(newCommand) !== "";
  const addLaunch = async () => {
    const name = newName.trim();
    const command = sanitizeLaunchCommand(newCommand);
    const added = await run(() => api.addLaunch(workspace.id, name, command, false));
    if (added) {
      setNewName("");
      setNewCommand("");
    }
  };

  return (
    <div className="flex flex-col">
      <SettingRow
        title="Nuova sessione avvia"
        help="Cosa parte con “Nuova sessione” in questo workspace. Eredita: la scelta delle impostazioni dell’app."
      >
        <select
          aria-label="Avvio predefinito del workspace"
          value={selectValue}
          onChange={(e) => {
            const launchId = e.target.value === "" ? null : e.target.value;
            void run(() => api.setDefaultLaunch(workspace.id, launchId));
          }}
          className={rowSelectClass}
        >
          <option value="">Eredita dall’app ({inherited ? inherited.name : "Shell vuota"})</option>
          <option value={SHELL_LAUNCH_ID}>Shell vuota</option>
          <DefaultLaunchOptions builtins={builtins} bots={bots} />
          {workspace.launches.length > 0 && (
            <optgroup label="Avvii del workspace">
              {workspace.launches.map((l) => (
                <option key={l.id} value={l.id}>
                  {l.name}
                </option>
              ))}
            </optgroup>
          )}
        </select>
      </SettingRow>
      {unavailable !== null && (
        <div className="border-b py-2.5">
          <UnavailableLaunchNotice launchId={unavailable} />
        </div>
      )}

      <SettingsGroup>Avvii personalizzati</SettingsGroup>
      <p className="pb-1 text-[12px] text-muted-foreground">Compaiono nel menu accanto a “Nuova sessione”.</p>
      {workspace.launches.length === 0 && (
        <p className="border-b py-3 text-[12px] text-muted-foreground">
          Nessun avvio personalizzato. Aggiungine uno qui sotto.
        </p>
      )}
      {workspace.launches.map((l) => (
        <LaunchRow key={l.id} workspace={workspace} launch={l} />
      ))}

      <div className="flex flex-wrap items-center gap-2 pt-3">
        <Input
          value={newName}
          onChange={(e) => setNewName(e.target.value)}
          placeholder="Nome (es. Dev server)"
          aria-label="Nome del nuovo avvio"
          maxLength={LAUNCH_NAME_MAX}
          className="h-8 w-44 text-[13px]"
        />
        <Input
          value={newCommand}
          onChange={(e) => setNewCommand(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && canAdd) void addLaunch();
          }}
          placeholder="Comando (es. npm run dev)"
          aria-label="Comando del nuovo avvio"
          maxLength={LAUNCH_COMMAND_MAX}
          className="h-8 min-w-[14rem] flex-1 font-mono text-[12px]"
        />
        <Button size="sm" variant="outline" disabled={!canAdd} onClick={() => void addLaunch()}>
          Aggiungi avvio
        </Button>
      </div>
    </div>
  );
}
