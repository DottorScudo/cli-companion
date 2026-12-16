import { useEffect, useState } from "react";
import {
  Check,
  Code2,
  Ellipsis,
  GitBranch,
  Maximize2,
  MessageSquare,
  Minimize2,
  Pin,
  PinOff,
  SquareTerminal,
  X,
} from "lucide-react";
import type { TabStatus } from "../lib/agents";
import { tabBadge } from "../lib/automation";
import { elapsedShort, sessionDot, sessionDotLabel } from "../lib/chatSession";
import type { SessionDot } from "../lib/chatSession";
import type { BranchLabel } from "../lib/gitInfo";
import { cn } from "../lib/utils";
import type { PaneView } from "../stores/paneView";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "./ui/dropdown-menu";

interface Props {
  /** Titolo automatico della sessione (chat, task o avvio + terminale). */
  label: string;
  /** Nome del workspace, mostrato come prefisso "workspace / label" nella vista globale. */
  prefix?: string;
  status: TabStatus;
  /** Sessione automatica (worker): stato e tooltip; assente = tab normale. */
  automation?: { status: string; tooltip: string };
  /** Tab con il ruolo Task Intake: etichetta discreta INTAKE. */
  intake?: boolean;
  /** Utilizzo di token della sessione dell'agente (nel menu ⋯). */
  usage?: { text: string; title: string };
  /** Branch del terminale (del task per un worker, altrimenti del checkout principale); assente = non è un repository. */
  branch?: BranchLabel | null;
  /** Selettore Chat · Terminale; assente = il tab non ha la vista Chat. */
  view?: { current: PaneView; onChange: (view: PaneView) => void };
  /** Il pannello riceve la tastiera. */
  focused?: boolean;
  maximized: boolean;
  /** Fissato nella vista globale. */
  pinned: boolean;
  onTogglePin: () => void;
  onToggleMaximize: () => void;
  onClose: () => void;
  onDragStart: (e: React.DragEvent) => void;
  onDragEnd: () => void;
  // fase 4a: chat
  /** Nome dell'agente della sessione; assente = shell. */
  agentName?: string | null;
  /** Inizio della sessione (ms), per il tempo trascorso. */
  startedAt?: number;
  /** File modificati nella sessione; 0 o assente = niente "Modifiche". */
  changes?: number;
  onShowChanges?: () => void;
}

const DOT_STYLES: Record<SessionDot, string> = {
  run: "bg-status-running animate-pulse motion-reduce:animate-none",
  wait: "bg-status-attention shadow-[0_0_0_3px_color-mix(in_srgb,var(--status-attention)_22%,transparent)]",
  ok: "bg-status-finished",
  err: "bg-destructive",
  idle: "border-[1.5px] border-faint bg-transparent",
};

/** Pallino di stato: colore e segno (pulsa, alone, spunta, croce) per i quattro stati. */
function StatusDot({ dot }: { dot: SessionDot }) {
  const label = sessionDotLabel(dot);
  if (dot === "ok") return <Check role="img" aria-label={label} className="h-3 w-3 flex-none text-status-finished" />;
  if (dot === "err") return <X role="img" aria-label={label} className="h-3 w-3 flex-none text-destructive" />;
  return (
    <span
      role="img"
      aria-label={label}
      title={label}
      className={cn("h-[7px] w-[7px] flex-none rounded-full", DOT_STYLES[dot])}
    />
  );
}

const VIEWS: { id: PaneView; label: string; icon: typeof MessageSquare }[] = [
  { id: "chat", label: "Chat", icon: MessageSquare },
  { id: "terminal", label: "Terminale", icon: SquareTerminal },
];

/** Chat · Terminale: cosa mostra il pannello. */
function ViewSwitch({ current, onChange }: { current: PaneView; onChange: (view: PaneView) => void }) {
  return (
    <div
      role="group"
      aria-label="Vista della sessione"
      className="flex flex-shrink-0 gap-0.5 rounded-[7px] border bg-base p-0.5"
    >
      {VIEWS.map(({ id, label, icon: Icon }) => (
        <button
          key={id}
          type="button"
          onClick={() => onChange(id)}
          onDoubleClick={(e) => e.stopPropagation()}
          aria-pressed={current === id}
          className={cn(
            "inline-flex h-[22px] items-center gap-1.5 rounded-[5px] px-2 text-xs transition-colors focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring",
            current === id ? "bg-surface-2 text-foreground" : "text-faint hover:text-foreground",
          )}
        >
          <Icon className="h-3.5 w-3.5" aria-hidden="true" />
          <span className="max-md:sr-only">{label}</span>
        </button>
      ))}
    </div>
  );
}

/** Il tempo trascorso, aggiornato ogni 30 secondi. */
function useElapsed(startedAt: number | undefined): string | null {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (startedAt === undefined) return;
    const id = setInterval(() => setNow(Date.now()), 30_000);
    return () => clearInterval(id);
  }, [startedAt]);
  return startedAt === undefined ? null : elapsedShort(now - startedAt);
}

const ICON_BTN =
  "grid h-7 w-7 flex-shrink-0 place-items-center rounded-md text-text-secondary transition-colors hover:bg-surface-2 hover:text-foreground focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring";

/**
 * Intestazione di una sessione, come nel prototipo: stato, titolo, agente,
 * branch e tempo trascorso; a destra Chat · Terminale, "Modifiche N" e il menu ⋯
 * con le azioni del pannello. Trascinabile per riordinare i pannelli.
 */
export default function PaneHeader({
  label,
  prefix,
  status,
  automation,
  intake,
  usage,
  branch,
  view,
  focused = false,
  maximized,
  pinned,
  onTogglePin,
  onToggleMaximize,
  onClose,
  onDragStart,
  onDragEnd,
  agentName,
  startedAt,
  changes = 0,
  onShowChanges,
}: Props) {
  const dot = sessionDot(status.tone, automation?.status);
  const badge = tabBadge({ automation, intake });
  const elapsed = useElapsed(startedAt);
  const title = prefix ? `${prefix} / ${label}` : label;
  return (
    <div
      draggable
      onDragStart={onDragStart}
      onDragEnd={onDragEnd}
      onDoubleClick={onToggleMaximize}
      title={automation ? `${title}\n${automation.tooltip}` : title}
      className="flex h-[38px] flex-shrink-0 cursor-grab select-none items-center gap-2.5 border-b bg-pane-header pl-3 pr-1.5 active:cursor-grabbing"
    >
      <StatusDot dot={dot} />
      {prefix && (
        <>
          <span className="max-w-[30%] flex-shrink truncate text-xs text-faint">{prefix}</span>
          <span className="text-faint" aria-hidden="true">
            /
          </span>
        </>
      )}
      <span
        className={cn("min-w-0 truncate text-[13px] font-medium", focused ? "text-foreground" : "text-text-secondary")}
      >
        {label}
      </span>
      {agentName && (
        <span className="flex-shrink-0 whitespace-nowrap font-mono text-[11.5px] text-faint max-sm:hidden">
          {agentName}
        </span>
      )}
      {badge && (
        <span
          title={badge.title}
          className="flex-shrink-0 font-mono text-[9.5px] uppercase tracking-wide text-faint max-sm:hidden"
        >
          {badge.text}
        </span>
      )}
      {branch && (
        <span
          title={`${branch.title}\n${branch.name}`}
          className="inline-flex h-[22px] min-w-0 flex-shrink items-center gap-[5px] rounded-[5px] border px-[7px] font-mono text-[11.5px] text-text-secondary max-md:hidden"
        >
          <GitBranch className="h-3 w-3 flex-none" aria-hidden="true" />
          <span className="truncate">{branch.name}</span>
        </span>
      )}
      {elapsed && (
        <span
          className="flex-shrink-0 whitespace-nowrap font-mono text-[11.5px] text-faint max-sm:hidden"
          title="Tempo trascorso"
        >
          {elapsed}
        </span>
      )}
      <span className="flex-1" />
      {view && <ViewSwitch current={view.current} onChange={view.onChange} />}
      {changes > 0 && onShowChanges && (
        <button
          type="button"
          onClick={onShowChanges}
          onDoubleClick={(e) => e.stopPropagation()}
          title="Modifiche della sessione"
          className="inline-flex h-6 flex-shrink-0 items-center gap-1.5 rounded-md border border-border-strong bg-surface px-2 text-xs hover:bg-surface-2 focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
        >
          <Code2 className="h-3.5 w-3.5" aria-hidden="true" />
          <span className="max-md:sr-only">Modifiche</span>
          <span className="font-mono">{changes}</span>
        </button>
      )}
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <button
            type="button"
            onDoubleClick={(e) => e.stopPropagation()}
            className={ICON_BTN}
            title="Altre azioni"
            aria-label={`Altre azioni per ${label}`}
          >
            <Ellipsis className="h-4 w-4" aria-hidden="true" />
          </button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" className="w-64">
          {usage && (
            <>
              <DropdownMenuLabel className="font-mono text-[11px] font-normal text-faint" title={usage.title}>
                {usage.text}
              </DropdownMenuLabel>
              <DropdownMenuSeparator />
            </>
          )}
          <DropdownMenuItem className="flex items-center gap-2" onSelect={onToggleMaximize}>
            {maximized ? <Minimize2 className="h-3.5 w-3.5" /> : <Maximize2 className="h-3.5 w-3.5" />}
            {maximized ? "Ripristina" : "Massimizza"}
            <small className="ml-auto font-mono text-[11px] text-faint">Ctrl+Maiusc+M</small>
          </DropdownMenuItem>
          <DropdownMenuItem className="flex items-center gap-2" onSelect={onTogglePin}>
            {pinned ? <PinOff className="h-3.5 w-3.5" /> : <Pin className="h-3.5 w-3.5" />}
            {pinned ? "Togli dalla vista globale" : "Aggiungi alla vista globale"}
          </DropdownMenuItem>
          <DropdownMenuSeparator />
          <DropdownMenuItem
            className="flex items-center gap-2 text-destructive focus:text-destructive"
            onSelect={onClose}
          >
            <X className="h-3.5 w-3.5" />
            Chiudi la sessione
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
    </div>
  );
}
