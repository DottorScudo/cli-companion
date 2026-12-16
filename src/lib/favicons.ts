// Favicon dei progetti: come si mostra (URL `data:` per un `<img>`, iniziale del
// segnaposto) e quando si ricontrolla. Logica pura a zero dipendenze, testata con `node --test`.

import type { WorkspaceFavicon } from "../bindings/WorkspaceFavicon.ts";
import type { RefreshTimes } from "./gitRefresh.ts";

/** Ogni quanto si ricerca la favicon dei progetti che non ne hanno ancora una. */
export const FAVICON_RETRY_MS = 5 * 60_000;

/** Ogni quanto si guarda quali progetti sono da ricontrollare. */
export const FAVICON_TICK_MS = 60_000;

/** I tipi che il backend riconosce dai byte: nient'altro diventa un URL. */
const IMAGE_MIMES: ReadonlySet<string> = new Set([
  "image/png",
  "image/x-icon",
  "image/jpeg",
  "image/gif",
  "image/webp",
  "image/svg+xml",
]);

const BASE64 = /^[A-Za-z0-9+/]*={0,2}$/;

/**
 * URL `data:` della favicon, da usare solo come `src` di un `<img>`: un SVG mostrato
 * così non esegue script né carica risorse. `null` per un tipo o un contenuto inattesi.
 */
export function faviconSrc(favicon: WorkspaceFavicon): string | null {
  if (!IMAGE_MIMES.has(favicon.mime) || favicon.data === "" || !BASE64.test(favicon.data)) return null;
  return `data:${favicon.mime};base64,${favicon.data}`;
}

/** Iniziale del nome per il segnaposto (un carattere intero, anche fuori dal piano base); `?` se il nome è vuoto. */
export function nameInitial(name: string): string {
  const first = Array.from(name.trim())[0];
  return first === undefined ? "?" : first.toLocaleUpperCase();
}

/**
 * I progetti da ricercare ora, nell'ordine dato: quelli mai controllati e quelli
 * ancora senza favicon controllati da almeno `FAVICON_RETRY_MS`. Una favicon già
 * trovata si ricontrolla solo all'avvio e alla selezione, non a tempo.
 */
export function faviconChecksDue(
  ids: readonly string[],
  hasFavicon: (id: string) => boolean,
  checkedAt: RefreshTimes,
  now: number,
): string[] {
  return ids.filter((id) => {
    const at = checkedAt[id];
    return at === undefined || (!hasFavicon(id) && now - at >= FAVICON_RETRY_MS);
  });
}
