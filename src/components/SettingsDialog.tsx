import { useEffect, useState } from "react";
import { Button } from "./ui/button";
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "./ui/dialog";
import UpdateCheck from "./UpdateCheck";
import ScheduleSettings from "./ScheduleSettings";
import GeneralLaunchesPage from "./settings/GeneralLaunchesPage";
import BotsPage from "./settings/BotsPage";
import NewWorkspacesPage from "./settings/NewWorkspacesPage";
import ConnectorsPage from "./settings/ConnectorsPage";
import HubPage from "./settings/HubPage";
import SoundsPage from "./settings/SoundsPage";
import IntegrationsPage from "./settings/IntegrationsPage";
import WorkspaceLaunchesPage from "./settings/WorkspaceLaunchesPage";
import WorkerPage from "./settings/WorkerPage";
import RepoPage from "./settings/RepoPage";
import DeliveryPage from "./settings/DeliveryPage";
import ArchivedPage from "./settings/ArchivedPage";
import { SettingsPage, selectClass } from "./settings/shared";
import { closeSettings } from "../app/actions/settings";
import { useStore } from "../hooks/useStore";
import { cn } from "../lib/utils";
import { uiStore } from "../stores/ui";
import { visibleWorkspaces, workspacesStore } from "../stores/workspaces";

export type SettingsTab =
  | "general-launches"
  | "new-workspaces"
  | "bots"
  | "hub"
  | "connectors"
  | "schedule"
  | "integrations"
  | "sounds"
  | "updates"
  | "launches"
  | "worker"
  | "repos"
  | "delivery"
  | "archived";

/** Pagine della sezione Generale. */
const GENERAL_TABS: { id: SettingsTab; label: string }[] = [
  { id: "general-launches", label: "Avvii" },
  { id: "new-workspaces", label: "Nuovi workspace" },
  { id: "bots", label: "Bot" },
  { id: "hub", label: "Agents HUB" },
  { id: "connectors", label: "Connettori" },
  { id: "schedule", label: "Fasce orarie e coda" },
  { id: "integrations", label: "Integrazioni" },
  { id: "sounds", label: "Suoni" },
  { id: "updates", label: "Aggiornamenti" },
  { id: "archived", label: "Workspace archiviati" },
];

/** Pagine della sezione Workspace (riferite al workspace scelto). */
const WORKSPACE_TABS: { id: SettingsTab; label: string }[] = [
  { id: "launches", label: "Avvii" },
  { id: "worker", label: "Worker" },
  { id: "delivery", label: "Consegna" },
  { id: "repos", label: "Repository" },
];

const GROUP_LABEL = "px-2 pb-1 text-[10px] font-semibold uppercase tracking-[0.08em] text-faint";

/**
 * Impostazioni: apertura, pagina e workspace richiesti stanno nello store ui;
 * le pagine leggono i propri dati dagli archivi e li aggiornano con le azioni.
 */
export default function SettingsDialog() {
  const { open: isOpen, tab: initialTab, workspaceId: initialWorkspaceId } = useStore(uiStore, (s) => s.settings);
  // C'è un aggiornamento disponibile (pallino sulla voce del menu).
  const updateAvailable = useStore(uiStore, (s) => s.updateAvailable);
  // Gli archiviati si gestiscono solo nella loro pagina.
  const workspaces = useStore(workspacesStore, visibleWorkspaces);
  const [tab, setTab] = useState<SettingsTab>(initialTab);
  const [workspaceId, setWorkspaceId] = useState<string>("");
  const [prevOpen, setPrevOpen] = useState(isOpen);

  // All'apertura: pagina e workspace richiesti, impostati durante il render
  // cosi' la primissima pagina montata e' quella giusta (non l'ultima visitata,
  // i cui effetti di mount chiamerebbero il backend inutilmente).
  if (isOpen !== prevOpen) {
    setPrevOpen(isOpen);
    if (isOpen) {
      setTab(initialTab);
      setWorkspaceId(initialWorkspaceId ?? workspaces[0]?.id ?? "");
    }
  }
  // Cambi di richiesta a dialogo gia' aperto (es. altra pagina dal menu).
  useEffect(() => {
    if (!isOpen) return;
    setTab(initialTab);
    setWorkspaceId(initialWorkspaceId ?? workspaces[0]?.id ?? "");
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [initialTab, initialWorkspaceId]);

  // Se il workspace selezionato sparisce, ripiega sul primo disponibile.
  const selected = workspaces.find((w) => w.id === workspaceId) ?? workspaces[0] ?? undefined;

  const navButton = (t: { id: SettingsTab; label: string }, disabled = false) => (
    <button
      key={t.id}
      type="button"
      disabled={disabled}
      onClick={() => setTab(t.id)}
      aria-current={tab === t.id ? "page" : undefined}
      className={cn(
        "flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left text-[13px] transition-colors disabled:cursor-not-allowed disabled:opacity-40",
        tab === t.id
          ? "bg-accent font-medium text-foreground"
          : "text-muted-foreground hover:bg-accent/50 hover:text-foreground",
      )}
    >
      {t.label}
      {t.id === "updates" && updateAvailable && (
        <span
          className="h-1.5 w-1.5 rounded-full bg-primary"
          title="Aggiornamento disponibile"
          role="img"
          aria-label="Aggiornamento disponibile"
        />
      )}
    </button>
  );

  const noWorkspace = (
    <p className="text-[13px] text-muted-foreground">Nessun workspace. Aggiungi una cartella per configurarlo.</p>
  );

  const renderPage = () => {
    switch (tab) {
      case "general-launches":
        return <GeneralLaunchesPage />;
      case "new-workspaces":
        return <NewWorkspacesPage />;
      case "bots":
        return <BotsPage />;
      case "hub":
        return <HubPage />;
      case "connectors":
        return <ConnectorsPage />;
      case "schedule":
        return (
          <SettingsPage
            title="Fasce orarie e coda"
            description="Quando le code dei task dei workspace possono far partire nuovi task, e se i progetti hanno una coda ciascuno o una coda sola."
          >
            <ScheduleSettings />
          </SettingsPage>
        );
      case "integrations":
        return <IntegrationsPage />;
      case "sounds":
        return <SoundsPage />;
      case "updates":
        return (
          <SettingsPage title="Aggiornamenti" description="Controlla e installa le nuove versioni dell’app.">
            <UpdateCheck />
          </SettingsPage>
        );
      case "archived":
        return <ArchivedPage />;
    }
    if (!selected) return noWorkspace;
    switch (tab) {
      case "launches":
        return <WorkspaceLaunchesPage workspace={selected} />;
      case "worker":
        return <WorkerPage workspace={selected} />;
      case "delivery":
        return <DeliveryPage workspace={selected} />;
      case "repos":
        return <RepoPage workspace={selected} />;
    }
  };

  return (
    <Dialog
      open={isOpen}
      onOpenChange={(o) => {
        if (!o) closeSettings();
      }}
    >
      <DialogContent
        className="gap-0 p-0"
        onCloseAutoFocus={(e) => {
          // Nessun trigger a cui tornare: il focus va al terminale attivo.
          e.preventDefault();
          document.querySelector<HTMLElement>('[data-focused="true"] .xterm-helper-textarea')?.focus();
          // Rete di sicurezza: se nessun layer Radix e' aperto ma il body e'
          // rimasto con pointer-events bloccato, lo ripristina.
          if (
            document.body.style.pointerEvents === "none" &&
            !document.querySelector("[data-radix-popper-content-wrapper], [role='dialog'], [role='menu']")
          ) {
            document.body.style.pointerEvents = "";
          }
        }}
      >
        <DialogHeader className="border-b px-5 py-3.5">
          <DialogTitle>Impostazioni</DialogTitle>
        </DialogHeader>

        <div className="flex min-h-0 flex-1">
          <nav className="flex w-[200px] flex-shrink-0 flex-col gap-4 overflow-y-auto border-r p-3">
            <div className="flex flex-col gap-0.5">
              <p className={GROUP_LABEL}>Generale</p>
              {GENERAL_TABS.map((t) => navButton(t))}
            </div>
            <div className="flex flex-col gap-0.5">
              <p className={GROUP_LABEL}>Workspace</p>
              <select
                value={selected?.id ?? ""}
                disabled={workspaces.length === 0}
                onChange={(e) => setWorkspaceId(e.target.value)}
                aria-label="Workspace"
                className={cn(selectClass, "mb-1 h-8 text-[13px]")}
              >
                {workspaces.length === 0 && <option value="">Nessun workspace</option>}
                {workspaces.map((w) => (
                  <option key={w.id} value={w.id}>
                    {w.name}
                  </option>
                ))}
              </select>
              {WORKSPACE_TABS.map((t) => navButton(t, !selected))}
              {!selected && (
                <p className="px-2 pt-1 text-[11px] text-muted-foreground">Aggiungi un workspace per configurarlo.</p>
              )}
            </div>
          </nav>

          <div className="min-w-0 flex-1 overflow-y-auto p-5">{renderPage()}</div>
        </div>

        <DialogFooter className="border-t px-5 py-3">
          <Button variant="outline" onClick={closeSettings}>
            Chiudi
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
