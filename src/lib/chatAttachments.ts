// fase 4a: chat. Gli allegati di un messaggio, puri: come si riconoscono nel
// testo che l'agente riceve (e che torna nella chat), le dimensioni leggibili,
// il nome di uno screenshot incollato e cosa parte all'invio.
//
// Il backend mette gli allegati in fondo al messaggio, sotto un'intestazione
// fissa (`ATTACHMENTS_HEADER`, la stessa costante di `src-tauri/src/chat/outgoing.rs`),
// una riga per file: `- <percorso> — <nome> (<tipo>, <dimensione>)`. La chat li
// toglie dal fumetto e li mostra sopra, come nel composer.

/** Intestazione dell'elenco degli allegati (uguale a `chat::ATTACHMENTS_HEADER` in Rust). */
export const ATTACHMENTS_HEADER = "[Attached files: open them with your file tools; images can be viewed directly]";

/** Allegati per messaggio e dimensione massima (uguali a `attachments::ATTACHMENTS_MAX` e `ATTACHMENT_SIZE_MAX`). */
export const ATTACHMENTS_MAX = 5;
export const ATTACHMENT_SIZE_MAX = 10 * 1024 * 1024;

/** Percorso che il backend scrive quando non sa ricavarlo. */
const PATH_UNAVAILABLE = "(path unavailable)";
const SEPARATOR = " — ";
/** `nome (tipo, dimensione)`: il tipo non contiene virgole ne' parentesi. */
const NAME_TYPE_SIZE = /^(.+) \(([^,()]+), ([^()]+)\)$/;

/** Un allegato riconosciuto in un messaggio inviato. */
export interface SentAttachment {
  name: string;
  mime: string;
  /** Dimensione gia' leggibile ("2.0 KB"). */
  sizeText: string;
  /** Percorso come lo vede l'agente; null se il backend non l'ha potuto ricavare. */
  path: string | null;
  /** Sessione e id dell'allegato, ricavati dal percorso (`.../attachments/sessions/<sessione>/<id>/<nome>`). */
  session: string | null;
  id: string | null;
}

export interface SplitMessage {
  /** Il testo scritto dall'utente, senza l'elenco degli allegati. */
  body: string;
  attachments: SentAttachment[];
}

const COMPONENT = /^[A-Za-z0-9_-]{1,64}$/;

/** Sessione e id dal percorso di un allegato inviato; null se il percorso non ha quella forma. */
export function locateAttachment(path: string, name: string): { session: string; id: string } | null {
  const parts = path.split(/[\\/]/);
  const n = parts.length;
  if (n < 5 || parts[n - 1] !== name) return null;
  const [attachments, sessions, session, id] = parts.slice(n - 5, n - 1);
  if (attachments !== "attachments" || sessions !== "sessions") return null;
  return COMPONENT.test(session) && COMPONENT.test(id) ? { session, id } : null;
}

/** Una riga dell'elenco (senza il trattino iniziale); null se non e' un allegato. */
function parseLine(line: string): SentAttachment | null {
  const cut = line.lastIndexOf(SEPARATOR);
  if (cut < 0) return null;
  const rawPath = line.slice(0, cut).trim();
  const match = NAME_TYPE_SIZE.exec(line.slice(cut + SEPARATOR.length).trim());
  if (!match || rawPath === "") return null;
  const [, name, mime, sizeText] = match;
  const path = rawPath === PATH_UNAVAILABLE ? null : rawPath;
  const located = path ? locateAttachment(path, name) : null;
  return { name, mime, sizeText, path, session: located?.session ?? null, id: located?.id ?? null };
}

/**
 * Separa il testo di un messaggio dall'elenco degli allegati in fondo. Senza
 * intestazione, o con un elenco che non ha la forma attesa, il testo resta intero.
 */
export function splitAttachments(text: string): SplitMessage {
  const at = text.lastIndexOf(ATTACHMENTS_HEADER);
  if (at < 0) return { body: text, attachments: [] };
  const lines = text
    .slice(at + ATTACHMENTS_HEADER.length)
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => line !== "");
  const attachments: SentAttachment[] = [];
  for (const line of lines) {
    const parsed = line.startsWith("- ") ? parseLine(line.slice(2)) : null;
    if (!parsed) return { body: text, attachments: [] };
    attachments.push(parsed);
  }
  if (attachments.length === 0) return { body: text, attachments: [] };
  return { body: text.slice(0, at).trimEnd(), attachments };
}

/** Un'immagine con anteprima (niente SVG: e' un documento). */
export function isPreviewableImage(mime: string): boolean {
  return mime.startsWith("image/") && mime !== "image/svg+xml";
}

const KIB = 1024;
const MIB = KIB * 1024;

/** Dimensione leggibile, come il backend: byte, KB o MB con un decimale. */
export function formatSize(bytes: number): string {
  if (bytes < KIB) return `${bytes} bytes`;
  if (bytes < MIB) return `${(bytes / KIB).toFixed(1)} KB`;
  return `${(bytes / MIB).toFixed(1)} MB`;
}

const pad = (n: number) => String(n).padStart(2, "0");

/** Nome di uno screenshot incollato: `screenshot-AAAAMMGG-hhmmss.png`. */
export function pastedImageName(now: Date, mime = "image/png"): string {
  const ext = mime === "image/jpeg" ? "jpg" : (mime.split("/")[1] ?? "png").replace(/[^a-z0-9]/g, "") || "png";
  const date = `${now.getFullYear()}${pad(now.getMonth() + 1)}${pad(now.getDate())}`;
  const time = `${pad(now.getHours())}${pad(now.getMinutes())}${pad(now.getSeconds())}`;
  return `screenshot-${date}-${time}.${ext}`;
}

/** Un allegato nel composer: si carica nello staging appena aggiunto. */
export interface ComposerAttachment {
  /** Chiave locale, stabile anche prima che il backend dia l'id. */
  key: string;
  name: string;
  size: number;
  mime: string;
  status: "uploading" | "ready" | "error";
  /** Id dello staging, quando `ready`. */
  id?: string;
  error?: string;
  /** Anteprima (object URL o data URL) per le immagini. */
  previewUrl?: string;
}

/** Cosa parte all'invio: il testo e gli id degli allegati pronti; null se non c'e' niente da inviare. */
export function sendPayload(
  text: string,
  attachments: readonly ComposerAttachment[],
): { text: string; ids: string[] } | null {
  const ids = attachments.flatMap((a) => (a.status === "ready" && a.id ? [a.id] : []));
  const trimmed = text.trim();
  if (trimmed === "" && ids.length === 0) return null;
  return { text: trimmed, ids };
}

/** Perche' un file non si puo' allegare (limite di numero o di dimensione); null se si puo'. */
export function attachmentRejection(current: number, file: { name: string; size: number }): string | null {
  if (current >= ATTACHMENTS_MAX) return `Un messaggio può avere al massimo ${ATTACHMENTS_MAX} allegati`;
  if (file.size > ATTACHMENT_SIZE_MAX) return `«${file.name}» supera i 10 MB consentiti per un allegato`;
  return null;
}
