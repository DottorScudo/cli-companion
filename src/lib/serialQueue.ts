// Operazioni asincrone una dopo l'altra, per chiave. File a zero dipendenze: importabile sia dall'app sia dai test
// `node --test`.

const ignore = (): void => undefined;

/**
 * Coda per chiave: le operazioni con la stessa chiave girano una per volta, nell'ordine in cui sono arrivate; chiavi
 * diverse non si aspettano. Il compito parte solo quando tocca a lui, così può leggere lo stato lasciato dai
 * precedenti. Un compito fallito non blocca quelli dopo (lo vede solo chi ha chiamato `run`).
 */
export function createSerialQueue() {
  const tails = new Map<string, Promise<void>>();

  function run<T>(key: string, task: () => Promise<T>): Promise<T> {
    const result = (tails.get(key) ?? Promise.resolve()).then(task);
    const tail = result.then(ignore, ignore);
    tails.set(key, tail);
    // Coda esaurita: la chiave non resta in memoria.
    void tail.then(() => {
      if (tails.get(key) === tail) tails.delete(key);
    });
    return result;
  }

  return { run };
}
