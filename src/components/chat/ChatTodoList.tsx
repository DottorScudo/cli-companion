import type { ChatItem, TodoStatus } from "../../lib/tauri";
import { todoStatusLabel } from "../../lib/chatFormat";
import { cn } from "../../lib/utils";

type TodoItem = Extract<ChatItem, { kind: "todo" }>;

const ROW_STYLES: Record<TodoStatus, string> = {
  pending: "text-text-secondary",
  "in-progress": "text-foreground",
  done: "text-faint line-through",
};

const MARK_STYLES: Record<TodoStatus, string> = {
  pending: "border-faint",
  // Anello con il centro pieno: la voce in corso.
  "in-progress":
    "border-status-running shadow-[inset_0_0_0_2px_var(--background),inset_0_0_0_6px_var(--status-running)]",
  done: "border-faint bg-faint",
};

/** Il piano dell'agente come checklist: "Piano · 1 di 3". */
export default function ChatTodoList({ item }: { item: TodoItem }) {
  const done = item.items.filter((e) => e.status === "done").length;
  return (
    <div className="flex flex-col gap-1.5 rounded-xl border px-3.5 py-[11px]">
      <span className="text-xs text-faint">
        Piano · {done} di {item.items.length}
      </span>
      <ul aria-label="Piano dell'agente" className="m-0 flex list-none flex-col gap-1.5 p-0">
        {item.items.map((entry, i) => (
          <li key={i} className={cn("flex items-center gap-[9px]", ROW_STYLES[entry.status])}>
            <span
              aria-hidden="true"
              className={cn("h-[13px] w-[13px] flex-none rounded-full border-[1.5px]", MARK_STYLES[entry.status])}
            />
            <span className="min-w-0 break-words">{entry.text}</span>
            <span className="sr-only">({todoStatusLabel(entry.status)})</span>
          </li>
        ))}
      </ul>
    </div>
  );
}
