import { useEffect } from "react";
import { refreshDueFavicons, refreshFavicon } from "../app/favicons";
import { FAVICON_TICK_MS } from "../lib/favicons";
import { layoutStore, viewWorkspaceId } from "../stores/layout";
import { visibleIdsKey, workspacesStore } from "../stores/workspaces";
import { useStore } from "./useStore";

/**
 * Favicon dei progetti visibili, in `faviconsStore`: all'avvio e quando un
 * progetto entra nell'elenco (anche appena aggiunto), alla selezione di un
 * progetto e, per quelli ancora senza favicon, ogni `FAVICON_RETRY_MS`. Gli
 * archiviati non si cercano; il timer si ferma allo smontaggio.
 */
export function useFaviconSync(): void {
  const idsKey = useStore(workspacesStore, visibleIdsKey);
  const shownId = useStore(layoutStore, viewWorkspaceId);

  useEffect(() => {
    refreshDueFavicons();
    const timer = setInterval(() => refreshDueFavicons(), FAVICON_TICK_MS);
    return () => clearInterval(timer);
  }, [idsKey]);

  useEffect(() => {
    if (shownId !== null) refreshFavicon(shownId);
  }, [shownId]);
}
