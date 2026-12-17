import { useMemo } from "react";
import { attachmentPreview } from "../../app/actions/chat";
import { splitAttachments } from "../../lib/chatAttachments";
import type { SentAttachment } from "../../lib/chatAttachments";
import type { ChatItem } from "../../lib/tauri";
import ChatAttachmentView from "./ChatAttachmentView";
import TruncatedNote from "./TruncatedNote";

type UserItem = Extract<ChatItem, { kind: "user" }>;

function SentAttachmentView({ attachment }: { attachment: SentAttachment }) {
  const { session, id } = attachment;
  const load = useMemo(() => (session && id ? () => attachmentPreview(session, id) : undefined), [session, id]);
  return (
    <ChatAttachmentView
      name={attachment.name}
      mime={attachment.mime}
      sizeText={attachment.sizeText}
      loadPreview={load}
    />
  );
}

/** Messaggio dell'utente: a destra, nel fumetto, con gli allegati sopra. */
export default function ChatUserMessage({ item }: { item: UserItem }) {
  const { body, attachments } = useMemo(() => splitAttachments(item.text), [item.text]);
  return (
    <div className="flex max-w-[80%] flex-col items-end gap-1.5 self-end">
      {attachments.length > 0 && (
        <div className="flex flex-wrap justify-end gap-1.5" aria-label="Allegati">
          {attachments.map((a, i) => (
            <SentAttachmentView key={`${a.id ?? a.name}:${i}`} attachment={a} />
          ))}
        </div>
      )}
      {body.trim() !== "" && (
        <div className="whitespace-pre-wrap break-words rounded-[18px_18px_4px_18px] bg-surface-2 px-[15px] py-[9px] text-[13.5px] leading-[1.55]">
          {body}
          {item.truncated && <TruncatedNote />}
        </div>
      )}
    </div>
  );
}
