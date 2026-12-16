import { useState } from "react";
import type { FormEvent, ReactNode } from "react";
import { ChevronDown, ChevronRight, Sparkles } from "lucide-react";
import DetailDependencyPicker from "./DetailDependencyPicker";
import { useCommand } from "./useDetailCommand";
import { Button } from "../ui/button";
import { Dialog, DialogBody, DialogContent, DialogDescription, DialogHeader, DialogTitle } from "../ui/dialog";
import { Input } from "../ui/input";
import SegmentedControl from "../git/SegmentedControl";
import { selectClass } from "../settings/shared";
import { E2E_OPTION_LABEL, e2eOption, repoHasE2e, withRepoE2e } from "../../lib/e2e";
import { REVIEW_OPTION_HELP } from "../../lib/review";
import { agentOptions, defaultAgentChoice } from "../../lib/taskAgent";
import type { TaskAgents } from "../../lib/taskAgent";
import { TASK_KINDS, TASK_KIND_LABELS, botAfterKindChange, botOptions, defaultBotChoice } from "../../lib/taskBot";
import { api } from "../../lib/tauri";
import {
  ROOT_REPO,
  botChange,
  dependencyOptions,
  findCreatedTask,
  hasErrors,
  isMultiRepo,
  repoOptions,
  repoValue,
  validateTaskForm,
} from "../../lib/taskForm";
import type { TaskFormErrors, TaskFormValues } from "../../lib/taskForm";
import type { BoardView, Task, TaskKind } from "../../lib/board";
import type { Workspace } from "../../lib/tauri";
import { cn } from "../../lib/utils";

/**
 * Props del dialogo "Nuovo task", uno solo per ogni tipo di task: titolo, dettagli e un blocco Opzioni
 * (tipo, ruolo, repository, dipendenze, E2E). Crea con `api.taskCreate` (lavoro e revisione) o
 * `api.planTaskCreate` (pianificazione) e passa a `onBoard` la board restituita, poi chiama `onClose`.
 */
export interface NewTaskDialogProps {
  open: boolean;
  workspace: Workspace;
  /** Agenti selezionabili per il task e dati dei workspace. */
  agents: TaskAgents;
  /** Board corrente (null = non ancora caricata): serve alle dipendenze possibili. */
  board: BoardView | null;
  onBoard: (board: BoardView) => void;
  onClose: () => void;
  /** Apre una nuova sessione Task Intake, che prepara il task insieme all'utente. */
  onOpenIntake: () => void;
  /** Repository rilevati del workspace (`workspace_detect_repos`); assente = solo quelli dei task. */
  repos?: string[];
  /** Task appena creato (null se non lo si ritrova nella board restituita): la sezione lo seleziona. */
  onCreated?: (task: Task | null) => void;
}

const NO_REPOS: string[] = [];

const KIND_ITEMS = TASK_KINDS.map((k) => ({ value: k, label: TASK_KIND_LABELS[k] }));

const KIND_HELP: Record<TaskKind, string> = {
  work: "Il worker lavora in un branch e consegna come da impostazioni del workspace.",
  review: REVIEW_OPTION_HELP,
  plan: "Esplora il repository e propone i task da mettere in coda: non consegna codice.",
};

/** Dialogo di creazione di un task manuale (senza proposta). */
export default function NewTaskDialog({
  open,
  workspace,
  agents,
  board,
  onBoard,
  onClose,
  onOpenIntake,
  repos = NO_REPOS,
  onCreated,
}: NewTaskDialogProps) {
  return (
    <Dialog open={open} onOpenChange={(o) => !o && onClose()}>
      {/* Il contenuto si smonta alla chiusura: il form riparte vuoto a ogni apertura. */}
      <DialogContent>
        <NewTaskForm
          workspace={workspace}
          agents={agents}
          board={board}
          onBoard={onBoard}
          onClose={onClose}
          onOpenIntake={onOpenIntake}
          repos={repos}
          onCreated={onCreated}
        />
      </DialogContent>
    </Dialog>
  );
}

function Field({
  id,
  label,
  error,
  help,
  children,
}: {
  id: string;
  label: string;
  error?: string;
  help?: string;
  children: ReactNode;
}) {
  return (
    <div className="flex flex-col gap-1.5">
      <label htmlFor={id} className="text-xs font-medium">
        {label}
      </label>
      {children}
      {error ? (
        <p id={`${id}-error`} role="alert" className="text-[11px] text-destructive">
          {error}
        </p>
      ) : (
        help && <p className="text-[11px] text-muted-foreground">{help}</p>
      )}
    </div>
  );
}

type FormProps = Omit<NewTaskDialogProps, "open"> & { repos: string[] };

function NewTaskForm({ workspace, agents, board, onBoard, onClose, onOpenIntake, repos, onCreated }: FormProps) {
  const tasks = board?.tasks ?? [];
  const repoChoices = repoOptions(tasks, repos);
  const multiRepo = isMultiRepo(repoChoices);
  const [values, setValues] = useState<TaskFormValues>({
    title: "",
    task: "",
    depends_on: [],
    agent: "",
    bot: "",
    model: "",
    repo: repoChoices[0] ?? ROOT_REPO,
    kind: "work",
    e2e: false,
  });
  const [errors, setErrors] = useState<TaskFormErrors>({});
  const [optionsOpen, setOptionsOpen] = useState(false);
  const [botNotice, setBotNotice] = useState<string | null>(null);
  const { run, busy, error, clearError } = useCommand(onBoard);
  const plan = values.kind === "plan";
  // I repository possono arrivare dopo l'apertura: la scelta vale solo se è fra quelli noti.
  const repo = repoChoices.includes(values.repo) ? values.repo : (repoChoices[0] ?? ROOT_REPO);
  // Le integrazioni possono arrivare dopo l'apertura: finché non si sceglie, vale l'agente del workspace.
  const agent = values.agent || defaultAgentChoice(agents);
  // Idem per il ruolo: finché non si sceglie vale il default del tipo di task.
  const bot = values.bot || defaultBotChoice(agents.bots, values.kind);
  const hasBots = agents.bots.length > 0;
  const taskRepo = multiRepo ? repoValue(repo) : null;
  const e2e = e2eOption(values.e2e, repoHasE2e(workspace.repos, taskRepo));
  const agentChoices = agentOptions(agents, agent);
  const botChoices = botOptions(agents.bots, bot, values.kind);

  const change = (patch: Partial<TaskFormValues>) => {
    setValues((v) => ({ ...v, ...withRepoE2e(patch, workspace.repos) }));
    setErrors({});
    clearError();
  };

  const changeKind = (kind: TaskKind) => {
    // Un ruolo scelto a mano che non esegue il nuovo tipo lascia il posto al default del tipo, e lo si dice.
    const next = botAfterKindChange(agents.bots, values.bot, kind);
    setBotNotice(next.notice);
    const clean = kind === "plan" ? { depends_on: [], e2e: false } : {};
    change(next.bot === values.bot ? { kind, ...clean } : { kind, ...clean, ...botChange(next.bot) });
  };

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    const found = validateTaskForm(values, agents.bots);
    setErrors(found);
    // Un errore nelle opzioni non deve restare nascosto.
    if (found.depends_on || found.bot) setOptionsOpen(true);
    if (hasErrors(found)) return;
    const previous = new Set(tasks.map((t) => t.id));
    let created: Task | null = null;
    const title = values.title.trim();
    const ok = await run(async () => {
      const next = plan
        ? await api.planTaskCreate(workspace.id, {
            title,
            task: values.task.trim(),
            repo: taskRepo,
            bot: bot || null,
            model: null,
          })
        : await api.taskCreate(workspace.id, {
            title,
            task: values.task.trim(),
            depends_on: values.depends_on,
            repo: taskRepo,
            agent: bot ? null : agent || null,
            bot: bot || null,
            model: null,
            kind: values.kind,
            e2e: values.e2e && e2e.checked,
          });
      created = findCreatedTask(next, title, previous);
      return next;
    });
    if (!ok) return;
    onCreated?.(created);
    onClose();
  };

  return (
    <form onSubmit={submit} noValidate className="flex min-h-0 flex-1 flex-col gap-4">
      <DialogHeader>
        <DialogTitle>Nuovo task in {workspace.name}</DialogTitle>
        <DialogDescription>Entra in fondo alla coda e parte quando c'è un worker libero.</DialogDescription>
      </DialogHeader>

      <DialogBody className="flex flex-col gap-4">
        <Field id="new-task-title" label="Cosa deve fare?" error={errors.title}>
          <Input
            id="new-task-title"
            value={values.title}
            disabled={busy}
            maxLength={200}
            autoFocus
            aria-invalid={errors.title ? true : undefined}
            aria-describedby={errors.title ? "new-task-title-error" : undefined}
            onChange={(e) => change({ title: e.target.value })}
          />
        </Field>

        <Field id="new-task-task" label="Dettagli" error={errors.task}>
          <textarea
            id="new-task-task"
            value={values.task}
            disabled={busy}
            rows={6}
            placeholder="Comportamento atteso, file coinvolti, come verificarlo"
            aria-invalid={errors.task ? true : undefined}
            aria-describedby={errors.task ? "new-task-task-error" : undefined}
            onChange={(e) => change({ task: e.target.value })}
            className="w-full resize-y rounded-md border border-input bg-transparent px-3 py-2 font-mono text-[12px] leading-relaxed outline-none placeholder:text-muted-foreground focus-visible:ring-1 focus-visible:ring-ring disabled:opacity-50"
          />
        </Field>

        <button
          type="button"
          aria-expanded={optionsOpen}
          aria-controls="new-task-options"
          onClick={() => setOptionsOpen((o) => !o)}
          className="flex items-center gap-1.5 self-start rounded text-xs text-text-secondary hover:text-foreground focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
        >
          {optionsOpen ? <ChevronDown className="h-3.5 w-3.5" /> : <ChevronRight className="h-3.5 w-3.5" />}
          Opzioni: tipo, ruolo, repository, dipendenze e verifiche
        </button>

        <div
          id="new-task-options"
          hidden={!optionsOpen}
          className={cn("flex flex-col gap-4", !optionsOpen && "hidden")}
        >
          <div className="flex flex-col gap-1.5">
            <span id="new-task-kind-label" className="text-xs font-medium">
              Tipo
            </span>
            <SegmentedControl<TaskKind>
              ariaLabel="Tipo di task"
              items={KIND_ITEMS}
              value={values.kind}
              onChange={changeKind}
              className="self-start"
            />
            <p className="text-[11px] text-muted-foreground">{KIND_HELP[values.kind]}</p>
          </div>

          {hasBots ? (
            <Field
              id="new-task-bot"
              label="Ruolo"
              error={errors.bot}
              help={botNotice ?? "Chi esegue il task: agente, modello e skill vengono dal ruolo."}
            >
              <select
                id="new-task-bot"
                value={bot}
                disabled={busy}
                onChange={(e) => {
                  setBotNotice(null);
                  change(botChange(e.target.value));
                }}
                className={selectClass}
              >
                {botChoices.map((b) => (
                  <option key={b.id} value={b.id}>
                    {b.label}
                  </option>
                ))}
              </select>
            </Field>
          ) : (
            agentChoices.length > 0 && (
              <Field id="new-task-agent" label="Agente" help="Chi esegue il task.">
                <select
                  id="new-task-agent"
                  value={agent}
                  disabled={busy || agentChoices.length === 1}
                  onChange={(e) => change({ agent: e.target.value })}
                  className={selectClass}
                >
                  {agentChoices.map((a) => (
                    <option key={a.id} value={a.id}>
                      {a.label}
                    </option>
                  ))}
                </select>
              </Field>
            )
          )}

          {multiRepo && (
            <Field id="new-task-repo" label="Repository">
              <select
                id="new-task-repo"
                value={repo}
                disabled={busy}
                onChange={(e) => change({ repo: e.target.value })}
                className={selectClass}
              >
                {repoChoices.map((r) => (
                  <option key={r} value={r}>
                    {r === "." ? ". (root del workspace)" : r}
                  </option>
                ))}
              </select>
            </Field>
          )}

          {!plan && (
            <div className="flex flex-col gap-1.5">
              <span className="text-xs font-medium" id="new-task-deps-label">
                Dipende da
              </span>
              <DetailDependencyPicker
                idPrefix="new-task"
                options={dependencyOptions(tasks, null, values.depends_on)}
                selected={values.depends_on}
                onChange={(depends_on) => change({ depends_on })}
                disabled={busy}
              />
              {errors.depends_on && (
                <p role="alert" className="text-[11px] text-destructive">
                  {errors.depends_on}
                </p>
              )}
            </div>
          )}

          {!plan && (
            <div className="flex flex-col gap-1">
              <label htmlFor="new-task-e2e" className="flex items-center gap-2 text-xs font-medium">
                <input
                  id="new-task-e2e"
                  type="checkbox"
                  checked={e2e.checked}
                  disabled={busy || e2e.disabled}
                  aria-describedby="new-task-e2e-help"
                  onChange={(e) => change({ e2e: e.target.checked })}
                />
                {E2E_OPTION_LABEL}
              </label>
              <p id="new-task-e2e-help" className="text-[11px] text-muted-foreground">
                {e2e.help} Aggiunge la fase Verifica prima della consegna.
              </p>
            </div>
          )}
        </div>

        {error && (
          <p role="alert" className="break-words text-xs text-destructive">
            {error}
          </p>
        )}
      </DialogBody>

      <div className="flex flex-wrap items-center justify-end gap-2">
        <span className="mr-auto text-xs text-muted-foreground">
          Non sai come scriverlo? Task Intake lo prepara con te.
        </span>
        <Button
          type="button"
          variant="outline"
          size="sm"
          disabled={busy}
          onClick={() => {
            onClose();
            onOpenIntake();
          }}
          className="gap-1.5 bg-transparent"
        >
          <Sparkles className="!size-3.5" /> Prepara con Task Intake
        </Button>
        <Button type="submit" size="sm" disabled={busy}>
          {busy ? "Creazione…" : "Aggiungi alla coda"}
        </Button>
      </div>
    </form>
  );
}
