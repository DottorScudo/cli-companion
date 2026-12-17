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

/** Uguali per contenuto (testi, booleani, liste). */
const sameValue = (a: unknown, b: unknown): boolean => a === b || JSON.stringify(a) === JSON.stringify(b);

/**
 * Il valore salvato di un campo è passato da `prevSaved` a `nextSaved`: cosa deve mostrare la bozza. Se l'utente non
 * l'ha toccata (è ancora il vecchio salvato) o è già il nuovo salvato, segue il salvato; altrimenti sta scrivendo e
 * la bozza resta com'è.
 */
export function reconcileField<V>(draft: V, prevSaved: V, nextSaved: V): V {
  return sameValue(draft, prevSaved) || sameValue(draft, nextSaved) ? nextSaved : draft;
}

/**
 * Come `reconcileField`, campo per campo, per la bozza di un modulo: un salvataggio che torna mentre si scrive in
 * un altro campo riallinea solo i campi non toccati. Senza cambiamenti restituisce la stessa bozza.
 */
export function reconcileDraft<T extends object>(draft: T, prevSaved: T, nextSaved: T): T {
  const merged = { ...draft };
  let changed = false;
  for (const key of Object.keys(nextSaved) as (keyof T)[]) {
    const value = reconcileField(draft[key], prevSaved[key], nextSaved[key]);
    if (value !== draft[key]) {
      merged[key] = value;
      changed = true;
    }
  }
  return changed ? merged : draft;
}
