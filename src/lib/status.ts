// Gli stati di una sessione o di un task, con la parola che li dice accanto al pallino (così non serve
// distinguere i colori) e la loro spiegazione per la legenda. Funzioni pure a zero dipendenze, importabili
// dall'app e dai test.

/** I quattro stati dell'interfaccia più "inattivo": al lavoro, aspetta te, fatto, fallito. */
export type StatusTone = "run" | "wait" | "ok" | "err" | "idle";

/** La parola di ogni stato, in minuscolo come compare accanto al pallino. */
export const STATUS_WORD: Readonly<Record<StatusTone, string>> = {
  run: "al lavoro",
  wait: "aspetta te",
  idle: "ferma",
  ok: "finita",
  err: "fallita",
};

/** Cosa significa ogni stato, una riga per la legenda. */
export const STATUS_HINT: Readonly<Record<StatusTone, string>> = {
  run: "l'agente sta lavorando, non serve fare nulla",
  wait: "serve una tua risposta o un permesso",
  idle: "aperta ma senza attività",
  ok: "consegnata",
  err: "serve il tuo intervento",
};

/** Gli stati nell'ordine della legenda. */
export const STATUS_ORDER: readonly StatusTone[] = ["run", "wait", "idle", "ok", "err"];

/**
 * La parola dello stato, con il tempo se c'è: "al lavoro · 1m". Con `capital` la prima lettera è maiuscola
 * ("Al lavoro · 1m 12s", per la pillola dell'intestazione).
 */
export function statusWord(tone: StatusTone, elapsed?: string | null, capital = false): string {
  const word = capital ? STATUS_WORD[tone].charAt(0).toUpperCase() + STATUS_WORD[tone].slice(1) : STATUS_WORD[tone];
  return elapsed ? `${word} · ${elapsed}` : word;
}

/** Le voci della legenda: pallino, parola con la maiuscola e spiegazione. */
export function statusLegend(): { tone: StatusTone; word: string; hint: string }[] {
  return STATUS_ORDER.map((tone) => ({ tone, word: statusWord(tone, null, true), hint: STATUS_HINT[tone] }));
}
