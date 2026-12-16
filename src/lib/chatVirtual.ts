// fase 4a: chat. Finestra di una lista a righe di altezza variabile (i blocchi
// della chat): quali disegnare per uno scroll dato e quanto spazio lasciare
// sopra e sotto. Le altezze sono quelle misurate o, per i blocchi mai visti,
// una stima. Pura, provata con `node --test` (come `virtualWindow.ts`, che pero'
// vale solo per righe di altezza fissa).

/** Oltre quanti blocchi la lista si virtualizza; sotto, si disegna tutto. */
export const VIRTUALIZE_FROM = 80;
/** Altezza stimata di un blocco mai misurato, in px. */
export const ESTIMATED_BLOCK_PX = 72;

export interface VariableWindowInput {
  /** Altezza di ogni blocco (spaziatura compresa). */
  heights: readonly number[];
  scrollTop: number;
  viewportHeight: number;
  /** Pixel in piu' sopra e sotto la parte visibile. */
  overscanPx: number;
}

export interface VariableWindow {
  /** Primo indice da disegnare. */
  start: number;
  /** Indice dopo l'ultimo da disegnare. */
  end: number;
  /** Spazio prima del primo blocco disegnato. */
  padTop: number;
  /** Spazio dopo l'ultimo blocco disegnato. */
  padBottom: number;
  /** Altezza dell'intera lista. */
  total: number;
}

/** I blocchi che intersecano la parte visibile piu' l'overscan, sempre almeno uno se ce ne sono. */
export function variableWindow({
  heights,
  scrollTop,
  viewportHeight,
  overscanPx,
}: VariableWindowInput): VariableWindow {
  const n = heights.length;
  const total = heights.reduce((sum, h) => sum + Math.max(0, h), 0);
  if (n === 0) return { start: 0, end: 0, padTop: 0, padBottom: 0, total: 0 };
  const lo = Math.max(0, scrollTop - overscanPx);
  const hi = Math.max(lo, scrollTop + Math.max(0, viewportHeight) + overscanPx);
  let top = 0;
  let start = -1;
  let end = n;
  let padTop = 0;
  for (let i = 0; i < n; i++) {
    const h = Math.max(0, heights[i]);
    const bottom = top + h;
    if (start < 0 && bottom >= lo) {
      start = i;
      padTop = top;
    }
    if (start >= 0 && top > hi) {
      end = i;
      break;
    }
    top = bottom;
  }
  if (start < 0) {
    // Scroll oltre il fondo (lista accorciata): si mostra l'ultimo blocco.
    start = n - 1;
    padTop = total - Math.max(0, heights[n - 1]);
  }
  end = Math.max(end, start + 1);
  const rendered = heights.slice(start, end).reduce((sum, h) => sum + Math.max(0, h), 0);
  return { start, end, padTop, padBottom: Math.max(0, total - padTop - rendered), total };
}

/** Le altezze dei blocchi: misurata se nota, altrimenti la stima. */
export function blockHeights(keys: readonly string[], measured: ReadonlyMap<string, number>): number[] {
  return keys.map((key) => measured.get(key) ?? ESTIMATED_BLOCK_PX);
}

/** La lista e' in fondo (entro `tolerancePx`): i nuovi messaggi la fanno scorrere. */
export function isAtBottom(scrollTop: number, viewportHeight: number, scrollHeight: number, tolerancePx = 48): boolean {
  return scrollHeight - scrollTop - viewportHeight <= tolerancePx;
}
