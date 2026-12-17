import { memo } from "react";
import { useStores } from "../../hooks/useStore";
import { agentEnvBadge } from "../../lib/agents";
import { usageMeters, usageTargets } from "../../lib/usage";
import type { UsageMeter } from "../../lib/usage";
import { cn } from "../../lib/utils";
import { configStore, enabledEnvs } from "../../stores/config";
import { usageStore } from "../../stores/usage";

const LIMIT_STORES = [configStore, usageStore] as const;

/** Indicatori dei limiti di utilizzo (nessuno con l'interruttore spento). */
function computeMeters(): UsageMeter[] {
  const state = configStore.getState();
  if (!state.showUsage) return [];
  const { limits } = usageStore.getState();
  return usageMeters(
    usageTargets(state.agentProfiles, enabledEnvs(state)).map((t) => ({
      key: t.key,
      agentName: t.agentName,
      label: agentEnvBadge(t.env),
      reply: limits[t.key],
    })),
  );
}

/** Indicatori identici per valore (la derivazione crea oggetti nuovi a ogni chiamata). */
const sameMeters = (a: UsageMeter[], b: UsageMeter[]) => JSON.stringify(a) === JSON.stringify(b);

const VALUE_CLASS: Record<UsageMeter["severity"], string> = {
  normal: "text-faint",
  muted: "text-faint",
  warning: "text-status-attention",
  critical: "text-destructive",
};

const BAR_CLASS: Record<UsageMeter["severity"], string> = {
  normal: "bg-faint",
  muted: "bg-faint",
  warning: "bg-status-attention",
  critical: "bg-destructive",
};

/**
 * Limiti di utilizzo degli abbonamenti, in fondo alla sidebar: un indicatore sottile per agente e finestra
 * (5 ore, settimana) con la percentuale e l'orario di reset; ambra da 80%, rosso da 100%.
 */
function UsageMeters() {
  const meters = useStores(LIMIT_STORES, computeMeters, sameMeters);
  if (meters.length === 0) return null;
  return (
    <ul aria-label="Limiti di utilizzo" className="m-0 flex list-none flex-col gap-[7px] px-2.5 py-0.5">
      {meters.map((m) => (
        <li
          key={m.key}
          title={m.title}
          className="grid grid-cols-[minmax(0,1fr)_auto] gap-x-2 gap-y-[3px] text-[11.5px] text-text-secondary"
        >
          <span className="truncate">{m.label}</span>
          <span className={cn("font-mono text-[11px] tabular-nums", VALUE_CLASS[m.severity])}>{m.value}</span>
          {m.percent !== null && (
            <span
              className="col-span-2 h-[3px] overflow-hidden rounded-sm bg-surface-2"
              role="meter"
              aria-label={m.label}
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={Math.round(m.percent)}
            >
              <span
                className={cn("block h-full rounded-sm", BAR_CLASS[m.severity])}
                style={{ width: `${m.percent}%` }}
              />
            </span>
          )}
        </li>
      ))}
    </ul>
  );
}

export default memo(UsageMeters);
