// Sistema operativo dell'host. Il target locale dell'app (`kind: "windows"` nei dati e nei
// binding) su Linux è la macchina stessa: stessa chiave, etichette e campi diversi.
// Lo si ricava dallo user agent: su Windows (WebView2) non contiene mai "Linux".

export const IS_LINUX = typeof navigator !== "undefined" && /Linux/i.test(navigator.userAgent);

/** Nome dell'ambiente locale mostrato nell'interfaccia. */
export const LOCAL_ENV_LABEL = IS_LINUX ? "Linux" : "Windows";

/** Sigla dell'ambiente locale nei badge (`WIN` / `LNX`). */
export const LOCAL_ENV_BADGE = IS_LINUX ? "LNX" : "WIN";

/** Nome del file manager del sistema, per le voci "Apri in …". */
export const FILE_MANAGER_LABEL = IS_LINUX ? "File manager" : "Esplora risorse";

/** Il terminale che apre "Apri in": Windows Terminal su Windows, quello di sistema su Linux. */
export const TERMINAL_LABEL = IS_LINUX ? "Terminale" : "Terminale di Windows";

/** L'editor che apre "Apri in" (`open_in_editor`). */
export const EDITOR_LABEL = "Visual Studio Code";

/** Azione che mostra un file nella sua cartella, nel file manager del sistema. */
export const REVEAL_LABEL = `Mostra in ${FILE_MANAGER_LABEL}`;

/** Voce che apre una cartella nel file manager del sistema. */
export const OPEN_IN_FILE_MANAGER = IS_LINUX ? "Apri nel file manager" : "Apri in Esplora risorse";

/**
 * Percorso della cartella di un workspace come lo apre il file manager: quello del workspace per uno
 * locale, `\\wsl.localhost\<distro>\…` per uno WSL (come `wsl_unc_path` nel backend).
 */
export function workspaceFolderPath(ws: { kind: string; distro?: string | null; path: string }): string {
  if (ws.kind !== "wsl" || !ws.distro) return ws.path;
  const rest = ws.path.replace(/^\/+|\/+$/g, "").replace(/\//g, "\\");
  return rest ? `\\\\wsl.localhost\\${ws.distro}\\${rest}` : `\\\\wsl.localhost\\${ws.distro}`;
}
