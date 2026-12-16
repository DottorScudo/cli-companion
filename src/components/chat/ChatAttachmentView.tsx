import { useEffect, useState } from "react";
import { FileText, ImageIcon, Loader2, X } from "lucide-react";
import { isPreviewableImage } from "../../lib/chatAttachments";
import { cn } from "../../lib/utils";

interface Props {
  name: string;
  mime: string;
  /** Dimensione gia' leggibile. */
  sizeText: string;
  /** Anteprima gia' pronta (object URL o data URL). */
  previewUrl?: string;
  /** Carica l'anteprima quando serve (immagini gia' inviate). */
  loadPreview?: () => Promise<string>;
  /** Nel composer: miniatura piu' piccola e la X per toglierlo. */
  compact?: boolean;
  uploading?: boolean;
  error?: string;
  onRemove?: () => void;
}

function useLazyPreview(previewUrl: string | undefined, loadPreview: (() => Promise<string>) | undefined) {
  const [loaded, setLoaded] = useState<string | null>(null);
  useEffect(() => {
    if (previewUrl || !loadPreview) return;
    let live = true;
    loadPreview().then(
      (url) => live && setLoaded(url),
      () => live && setLoaded(null),
    );
    return () => {
      live = false;
    };
  }, [previewUrl, loadPreview]);
  return previewUrl ?? loaded;
}

/** Un allegato: miniatura per le immagini, icona con nome e dimensione per gli altri file. */
export default function ChatAttachmentView({
  name,
  mime,
  sizeText,
  previewUrl,
  loadPreview,
  compact = false,
  uploading = false,
  error,
  onRemove,
}: Props) {
  const image = isPreviewableImage(mime);
  const url = useLazyPreview(image ? previewUrl : undefined, image ? loadPreview : undefined);
  const remove = onRemove && (
    <button
      type="button"
      onClick={onRemove}
      aria-label={`Togli ${name}`}
      title={`Togli ${name}`}
      className={cn(
        "absolute grid h-[18px] w-[18px] place-items-center rounded-full focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring",
        url
          ? "right-[3px] top-[3px] bg-black/80 text-white"
          : "right-1.5 top-1/2 -translate-y-1/2 bg-surface-2 text-text-secondary hover:text-foreground",
      )}
    >
      <X className="h-3 w-3" aria-hidden="true" />
    </button>
  );
  const status = uploading ? (
    <Loader2 className="h-3.5 w-3.5 animate-spin text-muted-foreground" aria-label="Caricamento" />
  ) : null;

  if (image && url) {
    return (
      <div
        title={error ?? name}
        className={cn(
          "relative flex-none overflow-hidden border bg-surface",
          compact ? "h-16 w-16 rounded-[10px]" : "h-24 w-[150px] rounded-xl",
          error ? "border-destructive/60" : "border-border-strong",
        )}
      >
        <img src={url} alt={name} className="block h-full w-full object-cover" />
        {uploading && <div className="absolute inset-0 grid place-items-center bg-black/40">{status}</div>}
        {remove}
      </div>
    );
  }
  const Icon = image ? ImageIcon : FileText;
  return (
    <div
      title={error ?? name}
      className={cn(
        "relative flex max-w-[260px] items-center gap-2 rounded-xl border bg-surface py-[7px] pl-[7px] text-[12.5px]",
        onRemove ? "pr-[30px]" : "pr-3",
        error ? "border-destructive/60" : "border-border-strong",
      )}
    >
      <span className="grid h-[30px] w-[30px] flex-none place-items-center rounded-lg bg-surface-2 text-text-secondary">
        {status ?? <Icon className="h-3.5 w-3.5" aria-hidden="true" />}
      </span>
      <span className="flex min-w-0 flex-col">
        <b className="truncate font-[450]">{name}</b>
        <small className={cn("text-[11px]", error ? "text-destructive" : "text-faint")}>{error ?? sizeText}</small>
      </span>
      {remove}
    </div>
  );
}
