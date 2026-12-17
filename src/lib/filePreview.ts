// Anteprima di un file di testo: righe, numeri di riga e tetto alla lunghezza disegnata.
// Funzioni pure a zero dipendenze, importabili sia dall'app sia dai test `node --test`.

/** Oltre questa lunghezza una riga si taglia: un file minificato su una riga sola bloccherebbe il disegno. */
export const MAX_LINE_CHARS = 2000;

const LINE_BREAK = /\r\n|\n/;

const BYTES_PER_UNIT = 1024;
const SIZE_UNITS = ["B", "KB", "MB", "GB"] as const;

/** «512 B», «1,5 KB», «10 MB»: una cifra decimale (virgola) sotto le dieci unità. */
export function formatSize(bytes: number): string {
  let value = Math.max(0, bytes);
  let unit = 0;
  while (value >= BYTES_PER_UNIT && unit < SIZE_UNITS.length - 1) {
    value /= BYTES_PER_UNIT;
    unit += 1;
  }
  const digits = unit === 0 || value >= 10 ? 0 : 1;
  const text = value.toLocaleString("it-IT", { maximumFractionDigits: digits });
  return `${text} ${SIZE_UNITS[unit]}`;
}

/** Le righe del testo (CRLF o LF). L'a-capo finale non apre una riga vuota; un file vuoto non ha righe. */
export function splitLines(text: string): string[] {
  if (text === "") return [];
  const lines = text.split(LINE_BREAK);
  if (lines[lines.length - 1] === "") lines.pop();
  return lines;
}

/** La riga com'e' da disegnare: tagliata a `MAX_LINE_CHARS` con una `…`. */
export function clipLine(line: string, max: number = MAX_LINE_CHARS): string {
  return line.length > max ? `${line.slice(0, max)}…` : line;
}

/** Cifre del numero di riga piu' alto: larghezza della colonna dei numeri. */
export function gutterDigits(lineCount: number): number {
  return String(Math.max(1, lineCount)).length;
}

/** Come si presenta il pulsante "Apri con l'app predefinita". */
export interface OpenButton {
  label: string;
  title: string;
  disabled: boolean;
}

/**
 * Il pulsante "Apri" di un elemento: nessuno (`null`) per una cartella (`openable` assente), attivo
 * per un file che il backend apre (testo, immagini, PDF, documenti, audio e video), disattivato
 * con il motivo per ogni altro tipo, o finche' non si sa.
 */
export function openButton(openable: boolean | undefined): OpenButton | null {
  if (openable === undefined) return null;
  if (openable) return { label: "Apri", title: "Apri con l'app predefinita del sistema", disabled: false };
  const reason = "Questo tipo di file non si apre da qui: usa «Mostra nella cartella»";
  return { label: `Apri (non disponibile). ${reason}`, title: reason, disabled: true };
}
