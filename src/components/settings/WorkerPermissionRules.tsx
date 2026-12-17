import { useEffect, useRef, useState } from "react";
import { api } from "../../lib/tauri";
import type { AgentProfile, Workspace } from "../../lib/tauri";
import { reconcileDraft } from "../../lib/settingsSave";
import { parseWorkerRules, rulesToText } from "../../lib/workerPermission";
import type { WorkerPermission } from "../../lib/workerPermission";
import { SettingRow, fieldGridClass } from "./shared";
import type { WorkspaceRun } from "./shared";

const rulesAreaClass =
  "w-full resize-y rounded-md border border-input bg-transparent px-2 py-1.5 font-mono text-[12px] outline-none focus-visible:ring-1 focus-visible:ring-ring disabled:opacity-50";

const sameList = (a: readonly string[], b: readonly string[]) => a.length === b.length && a.every((x, i) => x === b[i]);

interface Props {
  workspace: Workspace;
  profile: AgentProfile;
  permission: WorkerPermission;
  /** Regole salvate per l'agente. */
  saved: { allow: string[]; deny: string[] };
  run: WorkspaceRun;
}

/**
 * Regole allow/deny di un agente, nella sintassi che l'integrazione dichiara; senza il contratto dei permessi le
 * regole non si applicano. Si salvano quando esci da uno dei due campi, se qualcosa è cambiato.
 */
export default function WorkerPermissionRules({ workspace, profile, permission, saved, run }: Props) {
  const savedAllow = rulesToText(saved.allow);
  const savedDeny = rulesToText(saved.deny);
  const [drafts, setDrafts] = useState({ allow: savedAllow, deny: savedDeny });
  const allowDraft = drafts.allow;
  const denyDraft = drafts.deny;
  const setAllowDraft = (allow: string) => setDrafts((d) => ({ ...d, allow }));
  const setDenyDraft = (deny: string) => setDrafts((d) => ({ ...d, deny }));

  // Un'altra coppia workspace/agente riparte dal salvato; con lo stesso, un salvataggio che torna riallinea solo la
  // bozza che non si sta scrivendo (ogni salvataggio del workspace cambia i riferimenti delle regole).
  const scope = `${workspace.id}/${profile.agent_id}`;
  const previous = useRef({ scope, allow: savedAllow, deny: savedDeny });
  useEffect(() => {
    const before = previous.current;
    const next = { allow: savedAllow, deny: savedDeny };
    previous.current = { scope, ...next };
    setDrafts((d) => (scope === before.scope ? reconcileDraft(d, before, next) : next));
  }, [scope, savedAllow, savedDeny]);

  const guide = profile.worker_permissions;

  if (!guide) {
    return (
      <SettingRow
        title="Comandi consentiti e vietati"
        help={`${profile.agent_name} non supporta i comandi pre-approvati: le regole non si applicano ai worker.`}
      />
    );
  }

  const persist = () => {
    const allow = parseWorkerRules(allowDraft);
    const deny = parseWorkerRules(denyDraft);
    if (sameList(allow, saved.allow) && sameList(deny, saved.deny)) return;
    void run(() => api.setWorkerPermissionRules(workspace.id, profile.agent_id, allow, deny));
  };

  return (
    <SettingRow title="Comandi consentiti e vietati" help={guide.rules_help} stack>
      {permission === "bypass" && (
        <p className="text-[11px] text-muted-foreground">
          Con i permessi a bypass i worker non chiedono mai conferma: i Consentiti non servono, i Vietati restano in
          vigore.
        </p>
      )}
      <div className={fieldGridClass}>
        <div>
          <div className="mb-1 text-[11px] font-medium">Consentiti</div>
          <textarea
            value={allowDraft}
            onChange={(e) => setAllowDraft(e.target.value)}
            onBlur={persist}
            disabled={permission === "bypass"}
            rows={5}
            spellCheck={false}
            placeholder={guide.allow_placeholder}
            aria-label="Comandi consentiti"
            className={rulesAreaClass}
          />
        </div>
        <div>
          <div className="mb-1 text-[11px] font-medium">Vietati</div>
          <textarea
            value={denyDraft}
            onChange={(e) => setDenyDraft(e.target.value)}
            onBlur={persist}
            rows={5}
            spellCheck={false}
            placeholder={guide.deny_placeholder}
            aria-label="Comandi vietati"
            className={rulesAreaClass}
          />
        </div>
      </div>
    </SettingRow>
  );
}
