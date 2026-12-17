import { useCallback } from "react";

/**
 * Ref che imposta `inert` come solo attributo (niente remount): ciò che è
 * coperto da un'altra vista (Home, In attesa di te, Task, Codice) non resta raggiungibile con Tab.
 */
export function useInertRef(inert: boolean): (el: HTMLElement | null) => void {
  return useCallback(
    (el: HTMLElement | null) => {
      if (!el) return;
      if (inert) el.setAttribute("inert", "");
      else el.removeAttribute("inert");
    },
    [inert],
  );
}
