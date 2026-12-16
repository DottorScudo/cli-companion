import { memo, useState } from "react";
import { nameInitial } from "../lib/favicons";
import { useStore } from "../hooks/useStore";
import { faviconSrcOf, faviconsStore } from "../stores/favicons";

interface Props {
  workspaceId: string;
  name: string;
  /** Senza favicon mostra un riquadro con l'iniziale del nome (righe allineate nella sidebar); altrimenti niente. */
  placeholder?: boolean;
}

/**
 * Favicon del progetto, 16px, decorativa (il nome è accanto). Sempre e solo un
 * `<img>` con un URL `data:`: un SVG non entra mai nel DOM come markup.
 */
function WorkspaceFavicon({ workspaceId, name, placeholder = false }: Props) {
  const src = useStore(faviconsStore, (s) => faviconSrcOf(s, workspaceId));
  // Un'immagine che il browser non sa decodificare vale come nessuna favicon.
  const [brokenSrc, setBrokenSrc] = useState<string | null>(null);

  if (src !== undefined && src !== brokenSrc) {
    return (
      <img
        src={src}
        alt=""
        aria-hidden="true"
        draggable={false}
        onError={() => setBrokenSrc(src)}
        className="h-4 w-4 flex-shrink-0 object-contain"
      />
    );
  }
  if (!placeholder) return null;
  return (
    <span
      aria-hidden="true"
      className="flex h-4 w-4 flex-shrink-0 items-center justify-center rounded-sm bg-surface-2 text-[10px] font-semibold leading-none text-muted-foreground"
    >
      {nameInitial(name)}
    </span>
  );
}

export default memo(WorkspaceFavicon);
