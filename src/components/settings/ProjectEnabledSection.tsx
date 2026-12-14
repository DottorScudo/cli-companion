import { api } from "../../lib/tauri";
import type { Workspace } from "../../lib/tauri";
import { Section, useWorkspaceOp } from "./shared";

interface Props {
  workspace: Workspace;
}

/** Interruttore "Progetto" (`project_enabled`) del workspace. */
export default function ProjectEnabledSection({ workspace }: Props) {
  const { run, saving, error } = useWorkspaceOp();
  return (
    <Section>
      <label className="flex items-center gap-2 text-[13px]">
        <input
          type="checkbox"
          checked={workspace.project_enabled === true}
          disabled={saving}
          onChange={(e) => void run(() => api.setProjectEnabled(workspace.id, e.target.checked))}
          className="h-3.5 w-3.5 accent-primary"
        />
        Progetto
      </label>
      <p className="text-[11px] text-muted-foreground">
        Facoltativo. Aggiunge al Tasks Manager la vista Progetto: roadmap con milestone e obiettivi, backlog, decisioni
        e storia, gestiti insieme al Project Manager (un Bot) con proposte che approvi tu. Non cambia come lavorano la
        coda e i worker. Spento, non compare nulla; i dati già salvati restano e si ritrovano riaccendendolo.
      </p>
      {error && <p className="text-[11px] text-destructive">{error}</p>}
    </Section>
  );
}
