// fase 4a: chat. Lo stato del composer, puro: quando si puo' scrivere e
// inviare, quando il bottone diventa Stop, e come si mostrano modalita',
// modello e ragionamento (con il motivo quando l'agente non li cambia a
// sessione aperta). Le stesse quattro modalita' delle impostazioni.

import type { ChatControl } from "../bindings/ChatControl.ts";
import type { Effort } from "../bindings/Effort.ts";
import type { PermissionMode } from "../bindings/PermissionMode.ts";
import type { SuggestedModel } from "../bindings/SuggestedModel.ts";
import type { ComposerAttachment } from "./chatAttachments.ts";

export interface ComposerInput {
  text: string;
  attachments: readonly ComposerAttachment[];
  /** La chat e' aperta e pronta. */
  ready: boolean;
  /** La sessione dell'agente e' finita. */
  closed: boolean;
  /** L'agente aspetta una risposta da dare nel terminale. */
  awaitingTerminal: boolean;
  /** L'agente sta lavorando. */
  working: boolean;
  /** Un invio e' in corso. */
  sending: boolean;
  /** L'agente si puo' interrompere dalla chat. */
  canInterrupt: boolean;
}

export interface ComposerState {
  /** Il campo non accetta testo. */
  readOnly: boolean;
  canSend: boolean;
  /** Al posto di Invia c'e' Stop: l'agente lavora e il composer e' vuoto. */
  showStop: boolean;
  /** Un allegato si sta ancora caricando: si aspetta prima di inviare. */
  uploading: boolean;
  /** Perche' non si puo' scrivere; null se si puo'. */
  blockedReason: string | null;
}

/** Lo stato del composer dai suoi ingressi. */
export function composerState(c: ComposerInput): ComposerState {
  const blockedReason = c.closed
    ? "La sessione è terminata"
    : !c.ready
      ? "Apertura della chat…"
      : c.awaitingTerminal
        ? "L'agente aspetta una risposta nel terminale"
        : null;
  const readOnly = blockedReason !== null;
  const uploading = c.attachments.some((a) => a.status === "uploading");
  const ready = c.attachments.some((a) => a.status === "ready");
  const hasContent = c.text.trim() !== "" || ready;
  const empty = c.text.trim() === "" && c.attachments.length === 0;
  return {
    readOnly,
    canSend: !readOnly && !c.sending && !uploading && hasContent,
    showStop: c.working && c.canInterrupt && empty && !c.closed,
    uploading,
    blockedReason,
  };
}

export interface ModeOption {
  mode: PermissionMode;
  label: string;
  description: string;
  /** Senza conferme: si mostra in ambra. */
  full: boolean;
}

/** Le quattro modalita', dalla piu' restrittiva. */
export const MODE_OPTIONS: readonly ModeOption[] = [
  { mode: "plan", label: "Solo lettura", description: "Legge e propone, non modifica nulla", full: false },
  {
    mode: "default",
    label: "Chiede per le modifiche",
    description: "Ogni modifica e comando chiede conferma",
    full: false,
  },
  {
    mode: "accept-edits",
    label: "Modifica file",
    description: "Modifica liberamente, chiede per i comandi",
    full: false,
  },
  { mode: "bypass", label: "Accesso completo", description: "Nessuna conferma", full: true },
];

export function modeOption(mode: PermissionMode): ModeOption {
  return MODE_OPTIONS.find((o) => o.mode === mode) ?? MODE_OPTIONS[1];
}

/** La modalita' della sessione: quella del workspace per un worker, quella fissata dall'agente per un tab interattivo. */
export function sessionMode(
  isWorker: boolean,
  workerPermission: PermissionMode | null | undefined,
  interactiveMode: PermissionMode | null | undefined,
): PermissionMode | null {
  return (isWorker ? workerPermission : interactiveMode) ?? null;
}

const EFFORT_LABELS: Record<Effort, string> = {
  low: "Basso",
  medium: "Medio",
  high: "Alto",
  xhigh: "Molto alto",
  max: "Massimo",
};

export function effortLabel(effort: Effort): string {
  return EFFORT_LABELS[effort];
}

/** Il nome del modello scelto (o "Modello predefinito" se non se ne e' scelto uno). */
export function modelLabel(models: readonly SuggestedModel[], chosen: string | null | undefined): string {
  if (!chosen) return "Modello predefinito";
  return models.find((m) => m.id === chosen)?.label ?? chosen;
}

/** Un controllo del composer: attivo o disattivato, con il tooltip che spiega perche'. */
export function controlState(
  control: ChatControl | null | undefined,
  idleTitle: string,
  blockedReason: string | null,
): { disabled: boolean; title: string } {
  if (!control) return { disabled: true, title: "Lettura delle capacità dell'agente…" };
  if (!control.live) return { disabled: true, title: control.reason ?? idleTitle };
  if (blockedReason) return { disabled: true, title: blockedReason };
  return { disabled: false, title: idleTitle };
}

/** Testo del segnaposto del campo. */
export function composerPlaceholder(agentName: string, workerTaskTitle: string | null): string {
  return workerTaskTitle
    ? "Scrivi al worker del task: il task continua"
    : `Scrivi a ${agentName}. @ per i file, / per i comandi`;
}
