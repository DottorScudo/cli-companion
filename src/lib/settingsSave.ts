// Salvataggio delle Impostazioni: un solo modello per tutte le pagine. Interruttori e scelte salvano al
// cambio, i campi di testo quando si esce dal campo; una sola conferma "Salvato" in cima alla pagina.
// File a zero dipendenze: importabile sia dall'app sia dai test `node --test`.

/** Quanto resta visibile la conferma "Salvato". */
export const SAVED_VISIBLE_MS = 2000;

export interface SaveState {
  /** Salvataggi in corso. */
  pending: number;
  /** Ultimo salvataggio riuscito, finché la conferma è visibile. */
  saved: boolean;
  /** Errore dell'ultimo salvataggio fallito; sparisce al salvataggio successivo. */
  error: string | null;
}

export const IDLE_SAVE: SaveState = { pending: 0, saved: false, error: null };

export function saveStarted(s: SaveState): SaveState {
  return { pending: s.pending + 1, saved: false, error: null };
}

export function saveSucceeded(s: SaveState): SaveState {
  const pending = Math.max(0, s.pending - 1);
  return { pending, saved: pending === 0 && s.error === null, error: s.error };
}

export function saveFailed(s: SaveState, message: string): SaveState {
  return { pending: Math.max(0, s.pending - 1), saved: false, error: message };
}

/** La conferma ha fatto il suo tempo. Senza conferma attiva lo stato non cambia. */
export function savedExpired(s: SaveState): SaveState {
  return s.saved ? { ...s, saved: false } : s;
}

/** Il testo dell'unica conferma, o `null` se non c'è nulla da dire. */
export function saveStatusText(s: SaveState): string | null {
  if (s.pending > 0) return "Salvataggio…";
  if (s.error !== null) return `Non salvato: ${s.error}`;
  return s.saved ? "Salvato" : null;
}

/**
 * Un campo di testo esce dal focus: va salvato solo se il testo (normalizzato) è diverso da quello salvato.
 * `value` è quello da salvare.
 */
export function commitOnBlur(
  draft: string,
  saved: string,
  normalize: (text: string) => string = (text) => text.trim(),
): { changed: boolean; value: string } {
  const value = normalize(draft);
  return { changed: value !== normalize(saved), value };
}

/** Una bozza di più campi si salva solo se è valida e diversa da quella salvata. */
export function shouldPersist(valid: boolean, changed: boolean): boolean {
  return valid && changed;
}
