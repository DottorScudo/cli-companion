import { memo, useState } from "react";
import { Folder } from "lucide-react";
import { useStore } from "../hooks/useStore";
import { faviconSrcOf, faviconsStore } from "../stores/favicons";

interface Props {
  workspaceId: string;
  /**
   * Senza favicon mostra l'icona della cartella, attenuata, nello stesso riquadro di 16px (righe
   * allineate nella sidebar); altrimenti niente.
   */
  placeholder?: boolean;
}

/**
 * Favicon del progetto, 16px, decorativa (il nome è accanto). Sempre e solo un
 * `<img>` con un URL `data:`: un SVG non entra mai nel DOM come markup.
 */
function WorkspaceFavicon({ workspaceId, placeholder = false }: Props) {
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
    <span aria-hidden="true" className="grid h-4 w-4 flex-shrink-0 place-items-center text-faint">
      <Folder className="h-3.5 w-3.5" />
    </span>
  );
}

export default memo(WorkspaceFavicon);
