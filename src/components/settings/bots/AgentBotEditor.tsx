import { useEffect, useMemo, useRef, useState } from "react";
import type { FormEvent } from "react";
import {
  BOT_TASK_MAX,
  draftFromForm,
  emptyBotForm,
  fieldOfBackendError,
  formFromBot,
  isFormDirty,
  isGeneralBot,
  validateBotForm,
} from "../../../lib/botEditor";
import type { BotForm, BotFormErrors, TakenNames } from "../../../lib/botEditor";
import { BOT_NAME_MAX } from "../../../lib/bots";
import { reconcileDraft } from "../../../lib/settingsSave";
import type { AgentBot, AgentBotDraft, BotSkillOption, IntegrationInfo } from "../../../lib/tauri";
import { Button } from "../../ui/button";
import { Input } from "../../ui/input";
import { Switch } from "../../ui/switch";
import { Field } from "../shared";
import BotAgentFields from "./BotAgentFields";
import BotKindsField from "./BotKindsField";
import ConfirmButton from "./ConfirmButton";

interface Props {
  /** Il ruolo in modifica, `null` per uno nuovo. */
  bot: AgentBot | null;
  integrations: readonly IntegrationInfo[];
  skills: readonly BotSkillOption[];
  taken: TakenNames;
  busy: boolean;
  /** Errore dell'ultima operazione del backend: va accanto al campo che riguarda. */
  error: string | null;
  /** Salva (crea un ruolo nuovo o aggiorna quello in modifica); `true` se è andata a buon fine. */
  onSave: (draft: AgentBotDraft) => Promise<boolean>;
  onCancel: () => void;
  onDelete: () => void;
  onRestore: () => void;
  /** Il modulo è cambiato: l'errore del backend non vale più. */
  onEdited: () => void;
}

/** Campi di cui il modulo è stato toccato: gli errori si mostrano solo per questi, finché non si prova a salvare. */
function touchedFields(form: BotForm, saved: BotForm): Set<keyof BotFormErrors> {
  const touched = new Set<keyof BotFormErrors>();
  if (form.name !== saved.name) touched.add("name");
  if (form.task !== saved.task) touched.add("task");
  if (form.agent !== saved.agent || form.modelKind !== saved.modelKind || form.modelId !== saved.modelId) {
    touched.add("model");
  }
  return touched;
}

/**
 * Editor di un ruolo: compito, agente, modello, effort, skill e abilitazione. Un ruolo esistente si salva da
 * solo (le scelte al cambio, i campi di testo all'uscita dal campo, se il modulo è valido); uno nuovo si crea
 * con “Crea ruolo”.
 */
export default function AgentBotEditor({
  bot,
  integrations,
  skills,
  taken,
  busy,
  error,
  onSave,
  onCancel,
  onDelete,
  onRestore,
  onEdited,
}: Props) {
  const saved = useMemo(() => (bot === null ? emptyBotForm() : formFromBot(bot)), [bot]);
  const savedKey = JSON.stringify(saved);
  const [form, setForm] = useState(saved);
  const [attempted, setAttempted] = useState(false);

  // Il Bot salvato è cambiato davvero (un salvataggio è tornato, ripristino, modifica altrove): si riallineano solo
  // i campi il cui salvato è cambiato e che l'utente non sta modificando, così i caratteri battuti in un altro
  // campo mentre il salvataggio era in corso non spariscono.
  const previousSaved = useRef(saved);
  useEffect(() => {
    const before = previousSaved.current;
    const next = JSON.parse(savedKey) as BotForm;
    previousSaved.current = next;
    setForm((current) => reconcileDraft(current, before, next));
  }, [savedKey]);

  const general = bot !== null && isGeneralBot(bot);
  const errors = validateBotForm(form, taken);
  const touched = touchedFields(form, saved);
  const shown: BotFormErrors = Object.fromEntries(
    Object.entries(errors).filter(([field]) => attempted || touched.has(field as keyof BotFormErrors)),
  );
  const backendField = error === null ? null : fieldOfBackendError(error);
  if (error !== null && backendField !== null) shown[backendField] = error;

  /** Salva il ruolo in modifica se il modulo è valido e diverso da quello salvato. */
  const persist = (next: BotForm) => {
    if (bot === null || !isFormDirty(next, saved)) return;
    if (Object.keys(validateBotForm(next, taken)).length > 0) {
      setAttempted(true);
      return;
    }
    void onSave(draftFromForm(next));
  };

  /** Una modifica: le scelte si salvano subito, il testo (`text`) all'uscita dal campo. */
  const change = (next: BotForm, text = false) => {
    setForm(next);
    onEdited();
    if (!text) persist(next);
  };
  const commitText = () => persist(form);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setAttempted(true);
    if (Object.keys(errors).length > 0) return;
    if (bot === null) await onSave(draftFromForm(form));
    else persist(form);
  };

  return (
    <form
      onSubmit={(e) => void submit(e)}
      className="flex flex-col gap-3 rounded-md border bg-background/40 p-3"
      aria-label={bot === null ? "Nuovo ruolo" : `Modifica ${bot.name}`}
    >
      <Field label="Nome">
        <Input
          aria-label="Nome del ruolo"
          className="h-8"
          value={form.name}
          maxLength={BOT_NAME_MAX}
          onChange={(e) => change({ ...form, name: e.target.value }, true)}
          onBlur={commitText}
        />
        {shown.name && <p className="mt-1 text-[11px] text-destructive">{shown.name}</p>}
      </Field>

      <Field
        label="Compito"
        help="In inglese, una riga: lo legge il modello che sceglie quale ruolo usare per un lavoro."
      >
        <Input
          aria-label="Compito del ruolo"
          className="h-8"
          value={form.task}
          maxLength={BOT_TASK_MAX}
          onChange={(e) => change({ ...form, task: e.target.value }, true)}
          onBlur={commitText}
        />
        {shown.task && <p className="mt-1 text-[11px] text-destructive">{shown.task}</p>}
      </Field>

      <BotAgentFields
        form={form}
        integrations={integrations}
        skills={skills}
        errors={shown}
        onChange={change}
        onCommit={commitText}
      />

      <BotKindsField kinds={form.kinds} onChange={(kinds) => change({ ...form, kinds })} />

      {!general && (
        <label className="flex items-center gap-2 text-[13px]">
          <Switch checked={form.enabled} onCheckedChange={(enabled) => change({ ...form, enabled })} label="Attivo" />
          Attivo
        </label>
      )}

      {error !== null && backendField === null && <p className="text-[11px] text-destructive">{error}</p>}

      <div className="flex flex-wrap items-center gap-2">
        {bot === null && (
          <Button type="submit" size="sm" disabled={busy}>
            Crea ruolo
          </Button>
        )}
        <Button type="button" size="sm" variant="outline" onClick={onCancel}>
          {bot === null ? "Annulla" : "Chiudi"}
        </Button>
        {bot !== null && bot.preset !== null && (
          <ConfirmButton
            label="Ripristina predefinito"
            question="Compito, modello, effort, skill e tipi di task tornano quelli predefiniti; nome e agente restano."
            confirmLabel="Ripristina"
            disabled={busy}
            onConfirm={onRestore}
          />
        )}
        {bot !== null && !general && (
          <ConfirmButton
            label="Elimina"
            question={`Eliminare “${bot.name}”?`}
            confirmLabel="Elimina"
            destructive
            disabled={busy}
            onConfirm={onDelete}
          />
        )}
      </div>
    </form>
  );
}
