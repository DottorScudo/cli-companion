import { memo } from "react";
import { ChevronDown, Code2, Copy, Folder, SquareTerminal } from "lucide-react";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "../ui/dropdown-menu";
import { openInEditor, openInTerminal, openWorkspaceFolder } from "../../app/actions/workspaces";
import { useCopyToClipboard } from "../../hooks/useCopyToClipboard";
import { EDITOR_LABEL, FILE_MANAGER_LABEL, TERMINAL_LABEL, workspaceFolderPath } from "../../lib/platform";
import type { Workspace } from "../../lib/tauri";
import { MENU_CONTENT, MENU_ITEM } from "../sidebar/styles";

/**
 * "Apri in": la cartella del workspace nel file manager del sistema, in VS Code o in un terminale,
 * oppure il suo percorso negli appunti. Le etichette seguono il sistema (Esplora risorse o File manager,
 * Terminale di Windows o Terminale).
 */
function OpenInButton({ ws }: { ws: Workspace }) {
  const path = workspaceFolderPath(ws);
  const { copy } = useCopyToClipboard("copia del percorso del workspace");
  return (
    <DropdownMenu modal={false}>
      <DropdownMenuTrigger asChild>
        <button
          type="button"
          title="Apri la cartella del workspace"
          className="flex h-7 items-center gap-1.5 rounded-md border border-border-strong bg-surface px-2.5 text-[12.5px] transition-colors hover:bg-surface-2 focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
        >
          <Folder className="h-3.5 w-3.5" aria-hidden="true" />
          Apri in
          <ChevronDown className="h-3.5 w-3.5 text-faint" aria-hidden="true" />
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className={`${MENU_CONTENT} w-[290px]`}>
        <DropdownMenuLabel
          className="truncate px-2.5 pb-1 pt-1.5 font-mono text-[11px] font-normal text-faint"
          title={path}
        >
          {path}
        </DropdownMenuLabel>
        <DropdownMenuItem onSelect={() => openWorkspaceFolder(ws.id)} className={MENU_ITEM}>
          <Folder className="!size-3.5" aria-hidden="true" />
          {FILE_MANAGER_LABEL}
        </DropdownMenuItem>
        <DropdownMenuItem onSelect={() => openInEditor(ws.id)} className={MENU_ITEM}>
          <Code2 className="!size-3.5" aria-hidden="true" />
          {EDITOR_LABEL}
        </DropdownMenuItem>
        <DropdownMenuItem onSelect={() => openInTerminal(ws.id)} className={MENU_ITEM}>
          <SquareTerminal className="!size-3.5" aria-hidden="true" />
          {TERMINAL_LABEL}
        </DropdownMenuItem>
        <DropdownMenuSeparator className="mx-1.5 bg-border" />
        <DropdownMenuItem onSelect={() => copy(path)} className={MENU_ITEM}>
          <Copy className="!size-3.5" aria-hidden="true" />
          Copia percorso
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

export default memo(OpenInButton);
