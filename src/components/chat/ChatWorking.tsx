import { useEffect, useState } from "react";
import { elapsedPrecise } from "../../lib/chatSession";

/** "Al lavoro · 1m 12s": il tempo dall'inizio del turno, aggiornato ogni secondo. */
export default function ChatWorking({ since }: { since: number }) {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const id = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(id);
  }, []);
  return (
    <div role="status" className="flex items-center gap-[9px] text-[12.5px] text-faint">
      <span aria-hidden="true" className="h-[7px] w-[7px] flex-none animate-pulse rounded-full bg-status-running" />
      <b className="font-medium text-text-secondary motion-safe:animate-pulse">Al lavoro</b>
      <span>· {elapsedPrecise(now - since)}</span>
    </div>
  );
}
