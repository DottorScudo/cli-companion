// Dati letti dal backend o dalle impostazioni, non legati a un tab: profili
// degli agenti, integrazioni (con lo stato dei loro ambienti), avvii integrati, bot.

import { createStore } from "../lib/store.ts";
import { defaultOf, enabledEnvStatuses, enabledOf } from "../lib/integrations.ts";
import { resolveDefaultLaunch } from "../lib/launch.ts";
import type {
  AgentEnvStatus,
  AgentProfile,
  BotLaunch,
  BotSettings,
  BuiltinLaunch,
  IntegrationInfo,
  Launch,
  Workspace,
} from "../lib/tauri.ts";

export interface ConfigState {
  /** Profili di input e ripresa degli agenti (statici): letti una volta all'avvio. */
  agentProfiles: AgentProfile[];
  /** Profili caricati (o errore già segnalato): il ripristino della sessione li aspetta. */
  profilesReady: boolean;
  /** Avvii integrati: uno per agente abilitato. */
  builtinLaunches: BuiltinLaunch[];
  /** Avvii dei Bot agente: per l'agente predefinito e per ogni agente proprio dei workspace. */
  botLaunches: BotLaunch[];
  agentBotLaunches: Record<string, BotLaunch[]>;
  globalLaunch: string | null;
  /** Interruttore globale dell'utilizzo (limiti e token). */
  showUsage: boolean;
  /** Nomi interni delle sessioni (servono ai nomi dei tab ripristinati) e Bot-agente. */
  botSettings: BotSettings;
  /** Tutte le integrazioni, abilitate o no, con lo stato per ambiente: i componenti usano i selettori. */
  integrations: IntegrationInfo[];
  appVersion: string | null;
}

export const DEFAULT_BOT_SETTINGS: BotSettings = { names: [], agents: [] };

export const INITIAL_CONFIG: ConfigState = {
  agentProfiles: [],
  profilesReady: false,
  builtinLaunches: [],
  botLaunches: [],
  agentBotLaunches: {},
  globalLaunch: null,
  showUsage: true,
  botSettings: DEFAULT_BOT_SETTINGS,
  integrations: [],
  appVersion: null,
};

/** Aggiorna alcuni campi. Se ognuno è `Object.is`-uguale a quello attuale: stesso stato. */
export function patchConfig(s: ConfigState, patch: Partial<ConfigState>): ConfigState {
  const changes = Object.entries(patch).filter(
    ([key, value]) => value !== undefined && !Object.is(s[key as keyof ConfigState], value),
  );
  return changes.length === 0 ? s : { ...s, ...Object.fromEntries(changes) };
}

/** Avvii dei Bot agente di un workspace: partono con il suo agente, se ne ha uno. */
export function botLaunchesFor(
  s: Pick<ConfigState, "botLaunches" | "agentBotLaunches">,
  ws: { agent?: string | null },
): BotLaunch[] {
  return (ws.agent ? s.agentBotLaunches[ws.agent] : undefined) ?? s.botLaunches;
}

type WithSharedLaunches = Pick<ConfigState, "builtinLaunches" | "botLaunches" | "agentBotLaunches" | "globalLaunch">;

/** Avvii che un workspace può scegliere come predefinito oltre ai suoi: gli integrati e i suoi Bot. */
export function sharedLaunchesFor(s: WithSharedLaunches, ws: { agent?: string | null }): (BuiltinLaunch | BotLaunch)[] {
  return [...s.builtinLaunches, ...botLaunchesFor(s, ws)];
}

/** Avvio predefinito effettivo di un workspace: uno degli oggetti degli elenchi, quindi stabile. */
export function defaultLaunchFor<T extends Launch>(
  s: WithSharedLaunches,
  ws: { agent?: string | null; launches?: T[] } & Pick<Workspace, "default_launch">,
): T | BuiltinLaunch | BotLaunch | undefined {
  return resolveDefaultLaunch(ws, sharedLaunchesFor(s, ws), s.globalLaunch);
}

type WithIntegrations = Pick<ConfigState, "integrations">;

/** Integrazioni abilitate: l'unico elenco che il resto dell'interfaccia deve considerare. */
export const enabledIntegrations = (s: WithIntegrations): IntegrationInfo[] => enabledOf(s.integrations);

/** Integrazione predefinita (una delle abilitate); `null` finché l'elenco non è caricato. */
export const defaultIntegration = (s: WithIntegrations): IntegrationInfo | null => defaultOf(s.integrations);

/** Stato degli ambienti delle integrazioni abilitate. */
export const enabledEnvs = (s: WithIntegrations): AgentEnvStatus[] => enabledEnvStatuses(s.integrations);

export function createConfigStore() {
  const store = createStore<ConfigState>(INITIAL_CONFIG);
  return {
    ...store,
    patch: (patch: Partial<ConfigState>) => store.update((s) => patchConfig(s, patch)),
  };
}

export const configStore = createConfigStore();
