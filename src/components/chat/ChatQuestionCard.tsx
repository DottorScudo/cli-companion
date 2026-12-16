import type { ChatItem } from "../../lib/tauri";
import { Button } from "../ui/button";

type QuestionItem = Extract<ChatItem, { kind: "question" }>;

/**
 * Scheda ambra di una domanda dell'agente. Le scelte si vedono ma si danno nel
 * terminale: nessun agente oggi accetta la risposta dalla chat (disattivate con il motivo).
 */
export default function ChatQuestionCard({
  item,
  onOpenTerminal,
}: {
  item: QuestionItem;
  onOpenTerminal?: () => void;
}) {
  return (
    <div
      role="alert"
      className="flex flex-col gap-2.5 rounded-xl border border-status-attention/45 bg-base px-3.5 py-[13px]"
    >
      <span className="text-[11px] font-medium uppercase tracking-[0.07em] text-status-attention">Domanda</span>
      <p className="m-0 whitespace-pre-wrap break-words">{item.prompt}</p>
      <div className="flex flex-wrap items-center gap-1.5">
        {item.choices.map((choice, i) => (
          <Button key={i} size="sm" variant="outline" disabled title="Si risponde nel terminale">
            {choice}
          </Button>
        ))}
        {onOpenTerminal && (
          <Button size="sm" variant={item.choices.length > 0 ? "ghost" : "default"} onClick={onOpenTerminal}>
            Rispondi nel terminale
          </Button>
        )}
      </div>
    </div>
  );
}
